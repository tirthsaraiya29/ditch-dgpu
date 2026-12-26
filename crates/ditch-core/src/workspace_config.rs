use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpServerConfig {
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub timeout: Option<u64>,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProviderEntry {
    pub id: String,
    pub name: String,
    pub api_base: String,
    #[serde(default)]
    pub api_key_env: Option<String>,
    #[serde(default)]
    pub has_api_key: bool,
    #[serde(default)]
    pub kind: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub default_model: Option<String>,
    #[serde(default)]
    pub context_limit: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkspaceConfig {
    #[serde(default)]
    pub mcp_servers: BTreeMap<String, McpServerConfig>,
    #[serde(default)]
    pub lsp_servers: BTreeMap<String, McpServerConfig>,
    #[serde(default)]
    pub plugins: Vec<String>,
    #[serde(default)]
    pub providers: Vec<ProviderEntry>,
    #[serde(default)]
    pub context_limit: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SkillInfo {
    pub name: String,
    pub description: String,
    pub path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpServerStatus {
    pub name: String,
    pub transport: String,
    pub target: String,
    pub enabled: bool,
    pub status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkspaceStatus {
    pub project_root: String,
    pub config_path: Option<String>,
    pub agents_md_present: bool,
    pub mcp_servers: Vec<McpServerStatus>,
    pub lsp_servers: Vec<McpServerStatus>,
    pub plugins: Vec<String>,
    pub skills: Vec<SkillInfo>,
    pub loaded_at_unix_ms: u128,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitChange {
    pub status: String,
    pub path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitInfo {
    pub is_repo: bool,
    pub branch: Option<String>,
    pub changes: Vec<GitChange>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectEntry {
    pub name: String,
    pub path: String,
    pub is_git: bool,
    pub branch: Option<String>,
}

pub fn load_workspace_config(root: &Path) -> (Option<PathBuf>, WorkspaceConfig) {
    let candidates = [root.join("ditch.json"), root.join(".ditch/config.json")];
    for path in candidates {
        if path.is_file() {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(cfg) = serde_json::from_str::<WorkspaceConfig>(&raw) {
                    return (Some(path), cfg);
                }
            }
            return (Some(path), WorkspaceConfig::default());
        }
    }
    (None, WorkspaceConfig::default())
}

pub fn load_agents_md(root: &Path) -> Option<String> {
    let path = root.join("AGENTS.md");
    if path.is_file() {
        fs::read_to_string(path)
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
    } else {
        None
    }
}

pub fn write_agents_md(root: &Path) -> Result<(PathBuf, String)> {
    let path = root.join("AGENTS.md");
    let project_name = root
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "project".into());
    let git = git_info(root);
    let mut top_entries = Vec::new();
    if let Ok(rd) = fs::read_dir(root) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.')
                || matches!(name.as_str(), "target" | "node_modules" | "dist" | "build")
            {
                continue;
            }
            let kind = if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                "/"
            } else {
                ""
            };
            top_entries.push(format!("- `{name}{kind}`"));
        }
    }
    top_entries.sort();
    top_entries.truncate(24);

    let has_cargo = root.join("Cargo.toml").is_file();
    let has_pkg = root.join("package.json").is_file();
    let build_hint = if has_cargo && has_pkg {
        "- Rust: `cargo check && cargo test`\n- Node/UI: `npm run typecheck && npm run build`"
    } else if has_cargo {
        "- Rust: `cargo check && cargo test`"
    } else if has_pkg {
        "- Node: `npm run build`"
    } else {
        "- Inspect repository manifests before running build or test commands."
    };

    let content = format!(
        "# AGENTS.md - {project_name}\n\n\
         ## Project Context\n\
         - Root: `{}`\n\
         - Git: {}\n\n\
         ## Top-Level Layout\n{}\n\n\
         ## Build & Verification\n{}\n\n\
         ## Working Conventions\n\
         - Keep edits minimal and scoped to the request.\n\
         - Verify changes with tests or builds before finishing.\n\
         - Respect approval boundaries for file writes and shell commands.\n",
        root.display(),
        git.branch
            .as_deref()
            .unwrap_or(if git.is_repo { "detached" } else { "No Git" }),
        if top_entries.is_empty() {
            "- (empty)".into()
        } else {
            top_entries.join("\n")
        },
        build_hint,
    );
    fs::write(&path, &content).with_context(|| format!("writing {}", path.display()))?;
    Ok((path, content))
}

pub fn discover_skills(root: &Path) -> Vec<SkillInfo> {
    let skills_dir = root.join(".agents/skills");
    if !skills_dir.is_dir() {
        return Vec::new();
    }
    let mut skills = Vec::new();
    if let Ok(rd) = fs::read_dir(&skills_dir) {
        for entry in rd.flatten() {
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let dir_name = entry.file_name().to_string_lossy().into_owned();
            let skill_file = entry.path().join("SKILL.md");
            if !skill_file.is_file() {
                continue;
            }
            let raw = fs::read_to_string(&skill_file).unwrap_or_default();
            let (name, description) = parse_skill_frontmatter(&raw, &dir_name);
            let rel = skill_file
                .strip_prefix(root)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| skill_file.display().to_string());
            skills.push(SkillInfo {
                name,
                description,
                path: rel,
            });
        }
    }
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    skills
}

fn parse_skill_frontmatter(raw: &str, fallback_name: &str) -> (String, String) {
    let mut name = fallback_name.to_owned();
    let mut description = String::new();
    if let Some(rest) = raw.strip_prefix("---") {
        if let Some(end) = rest.find("\n---") {
            let fm = &rest[..end];
            for line in fm.lines() {
                let t = line.trim();
                if let Some(v) = t.strip_prefix("name:") {
                    let v = v.trim().trim_matches('"').trim_matches('\'');
                    if !v.is_empty() {
                        name = v.to_owned();
                    }
                } else if let Some(v) = t.strip_prefix("description:") {
                    description = v.trim().trim_matches('"').trim_matches('\'').to_owned();
                }
            }
        }
    }
    (name, description)
}

fn command_exists(cmd: &str) -> bool {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return false;
    }
    let path = Path::new(trimmed);
    if path.components().count() > 1 {
        return path.is_file();
    }
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    for dir in std::env::split_paths(&paths) {
        if dir.join(trimmed).is_file() {
            return true;
        }
        #[cfg(windows)]
        {
            if dir.join(format!("{trimmed}.exe")).is_file() {
                return true;
            }
        }
    }
    false
}

pub fn workspace_status(root: &Path) -> WorkspaceStatus {
    let (config_path, cfg) = load_workspace_config(root);
    let agents_md_present = root.join("AGENTS.md").is_file();
    let mcp_servers = cfg
        .mcp_servers
        .into_iter()
        .map(|(name, server)| {
            let (transport, target) = if let Some(url) = server.url {
                (server.kind.unwrap_or_else(|| "remote".into()), url)
            } else {
                let cmd = server.command.unwrap_or_default();
                let target = if server.args.is_empty() {
                    cmd
                } else {
                    format!("{cmd} {}", server.args.join(" "))
                };
                ("stdio".into(), target)
            };
            McpServerStatus {
                name,
                transport,
                target,
                enabled: server.enabled,
                status: if server.enabled {
                    "configured".into()
                } else {
                    "disabled".into()
                },
            }
        })
        .collect();

    let lsp_servers = cfg
        .lsp_servers
        .into_iter()
        .map(|(name, server)| {
            let (transport, target, available) = if let Some(url) = server.url {
                let ok = !url.trim().is_empty();
                (server.kind.unwrap_or_else(|| "remote".into()), url, ok)
            } else {
                let cmd = server.command.unwrap_or_default();
                let ok = command_exists(&cmd);
                let target = if server.args.is_empty() {
                    cmd
                } else {
                    format!("{cmd} {}", server.args.join(" "))
                };
                ("stdio".into(), target, ok)
            };
            let status = if !server.enabled {
                "disabled"
            } else if available {
                "available"
            } else {
                "missing"
            };
            McpServerStatus {
                name,
                transport,
                target,
                enabled: server.enabled,
                status: status.into(),
            }
        })
        .collect();

    let skills = discover_skills(root);
    let now = crate::session::now_ms();
    WorkspaceStatus {
        project_root: root.display().to_string(),
        config_path: config_path.map(|p| p.display().to_string()),
        agents_md_present,
        mcp_servers,
        lsp_servers,
        plugins: cfg.plugins,
        skills,
        loaded_at_unix_ms: now,
    }
}

pub fn git_info(root: &Path) -> GitInfo {
    let probe = Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(root)
        .output();
    let is_repo = matches!(probe, Ok(ref out) if out.status.success());
    if !is_repo {
        return GitInfo {
            is_repo: false,
            branch: None,
            changes: Vec::new(),
        };
    }

    let branch = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(root)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .filter(|s| !s.is_empty());

    let status_out = Command::new("git")
        .args(["status", "--porcelain=v1"])
        .current_dir(root)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    let mut changes = Vec::new();
    for line in status_out.lines() {
        if line.len() < 4 {
            continue;
        }
        let xy = &line[..2];
        let raw_path = line[3..].trim();
        let path = raw_path
            .split(" -> ")
            .last()
            .unwrap_or(raw_path)
            .trim_matches('"')
            .to_owned();
        let status = if xy.contains('D') {
            "D"
        } else if xy.contains('A') || xy == "??" {
            "A"
        } else {
            "M"
        };
        changes.push(GitChange {
            status: status.into(),
            path,
        });
    }

    GitInfo {
        is_repo: true,
        branch,
        changes,
    }
}

pub fn git_init(root: &Path) -> Result<String> {
    let out = Command::new("git")
        .arg("init")
        .current_dir(root)
        .output()
        .context("running git init")?;
    let msg = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    anyhow::ensure!(out.status.success(), "git init failed: {}", msg.trim());
    Ok(msg.trim().to_owned())
}

pub fn git_diff_path(root: &Path, path: Option<&str>) -> Result<String> {
    let mut cmd = Command::new("git");
    cmd.arg("diff").current_dir(root);
    if let Some(p) = path.filter(|s| !s.trim().is_empty()) {
        cmd.args(["--", p]);
    }
    let out = cmd.output().context("running git diff")?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    if text.trim().is_empty() {
        if let Some(rel) = path.filter(|s| !s.trim().is_empty()) {
            // Canonicalize and confine untracked fallback strictly inside root.
            let candidate = Path::new(rel);
            if !candidate.is_absolute()
                && candidate
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_)))
            {
                if let (Ok(canon_root), Ok(canon_file)) = (
                    fs::canonicalize(root),
                    fs::canonicalize(root.join(candidate)),
                ) {
                    if canon_file.starts_with(&canon_root) && canon_file.is_file() {
                        if let Ok(content) = fs::read_to_string(&canon_file) {
                            text = crate::unified_diff(rel, "", &content);
                        }
                    }
                }
            }
        }
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn parses_skill_frontmatter_and_agents_md() {
        let dir = std::env::temp_dir().join(format!("ditch-ws-{}", Uuid::new_v4()));
        fs::create_dir_all(dir.join(".agents/skills/demo")).unwrap();
        fs::write(
            dir.join(".agents/skills/demo/SKILL.md"),
            "---\nname: demo-skill\ndescription: A test skill\n---\n# Demo\n",
        )
        .unwrap();
        let skills = discover_skills(&dir);
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "demo-skill");
        assert_eq!(skills[0].description, "A test skill");

        let (agents_path, content) = write_agents_md(&dir).unwrap();
        assert!(agents_path.is_file());
        assert!(content.contains("## Build & Verification"));
        let loaded = load_agents_md(&dir).unwrap();
        assert!(loaded.contains("Project Context"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn loads_ditch_json_mcp_config() {
        let dir = std::env::temp_dir().join(format!("ditch-cfg-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("ditch.json"),
            r#"{"mcp_servers":{"fs":{"command":"npx","args":["-y","server-fs"],"enabled":true}},"plugins":["audit"]}"#,
        )
        .unwrap();
        let status = workspace_status(&dir);
        assert_eq!(status.mcp_servers.len(), 1);
        assert_eq!(status.mcp_servers[0].name, "fs");
        assert_eq!(status.mcp_servers[0].transport, "stdio");
        assert_eq!(status.plugins, vec!["audit"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn git_diff_path_blocks_traversal() {
        let dir = std::env::temp_dir().join(format!("ditch-diff-root-{}", Uuid::new_v4()));
        let outside =
            std::env::temp_dir().join(format!("ditch-diff-secret-{}.txt", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(&outside, "TOP_SECRET_VALUE").unwrap();
        let rel = format!("../{}", outside.file_name().unwrap().to_string_lossy());
        let diff = git_diff_path(&dir, Some(&rel)).unwrap();
        assert!(!diff.contains("TOP_SECRET_VALUE"));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_file(&outside);
    }
}
