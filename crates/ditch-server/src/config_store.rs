use crate::state::RuntimeConfig;
use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub fn config_path(store_root: &Path) -> PathBuf {
    store_root
        .parent()
        .unwrap_or(store_root)
        .join("config.json")
}

#[cfg(test)]
pub fn load_config(path: &Path) -> Option<RuntimeConfig> {
    load_config_with_warning(path).0
}

pub fn load_config_with_warning(path: &Path) -> (Option<RuntimeConfig>, Option<String>) {
    if !path.exists() {
        return (None, None);
    }
    let raw = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(err) => {
            let msg = format!("failed reading {}: {err}", path.display());
            eprintln!("ditchd: {msg}");
            return (None, Some(msg));
        }
    };
    match serde_json::from_str::<RuntimeConfig>(&raw) {
        Ok(cfg) => (Some(cfg), None),
        Err(err) => {
            let bak = path.with_extension("json.bak");
            let bak_note = match fs::copy(path, &bak) {
                Ok(_) => format!(" (backed up to {})", bak.display()),
                Err(copy_err) => format!(" (backup failed: {copy_err})"),
            };
            let msg = format!(
                "invalid config {}; using defaults{bak_note}: {err}",
                path.display()
            );
            eprintln!("ditchd: {msg}");
            (None, Some(msg))
        }
    }
}

pub fn save_config(path: &Path, cfg: &RuntimeConfig) -> Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let json = serde_json::to_string_pretty(cfg)?;
    let tmp = parent.join(format!(".config.json.tmp.{}", Uuid::new_v4()));
    if let Err(err) = write_private_file(&tmp, json.as_bytes()) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err.into());
    }
    Ok(())
}

fn write_private_file(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Restrict permissions before rename so api_key is never world-readable.
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_save_and_reload_round_trip() {
        let dir = std::env::temp_dir().join(format!("ditch-cfg-store-{}", Uuid::new_v4()));
        let path = dir.join("config.json");
        let mut cfg = RuntimeConfig::from_env();
        cfg.engine_backend = "vulkan".into();
        cfg.power_mode = "quiet".into();
        cfg.dory_loops = 3;
        cfg.memory_reserve_mb = 1024;
        cfg.ssd_offload = true;
        cfg.models_dir = Some("/tmp/models".into());
        cfg.selected_model_path = Some("/tmp/models/a.gguf".into());
        cfg.kv_quant = "q8_0".into();

        save_config(&path, &cfg).unwrap();
        let loaded = load_config(&path).unwrap();
        assert_eq!(loaded.engine_backend, "vulkan");
        assert_eq!(loaded.power_mode, "quiet");
        assert_eq!(loaded.dory_loops, 3);
        assert_eq!(loaded.memory_reserve_mb, 1024);
        assert!(loaded.ssd_offload);
        assert_eq!(loaded.models_dir.as_deref(), Some("/tmp/models"));
        assert_eq!(
            loaded.selected_model_path.as_deref(),
            Some("/tmp/models/a.gguf")
        );
        assert_eq!(loaded.kv_quant, "q8_0");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let _ = fs::remove_dir_all(dir);
    }
}
