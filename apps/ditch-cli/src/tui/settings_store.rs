use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PersistedTuiSettings {
    #[serde(default)]
    pub values: BTreeMap<String, String>,
    #[serde(default)]
    pub last_seen_version: String,
}

pub fn settings_path() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA")
            .map(|p| PathBuf::from(p).join("Ditch").join("tui-settings.json"))
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME")
            .map(|p| PathBuf::from(p).join("Library/Application Support/Ditch/tui-settings.json"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|p| p.join("ditch/tui-settings.json"))
    }
}

pub fn load() -> PersistedTuiSettings {
    let Some(path) = settings_path() else {
        return PersistedTuiSettings::default();
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return PersistedTuiSettings::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save(data: &PersistedTuiSettings) {
    let Some(path) = settings_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let Ok(json) = serde_json::to_vec_pretty(data) else {
        return;
    };
    let tmp = path.with_extension(format!("{}.tmp", Uuid::new_v4()));
    if fs::write(&tmp, json).is_ok() {
        if fs::rename(&tmp, &path).is_err() {
            let _ = fs::remove_file(&tmp);
        }
    } else {
        let _ = fs::remove_file(&tmp);
    }
}
