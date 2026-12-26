use anyhow::{bail, Context, Result};
use ignore::WalkBuilder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use similar::TextDiff;
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::io::AsyncReadExt;
use tokio_util::sync::CancellationToken;

const MAX_READ_BYTES: usize = 1_048_576;
const MAX_DIRECTORY_ENTRIES: usize = 500;
const MAX_SEARCH_ENTRIES: usize = 10_000;
const MAX_SEARCH_RESULTS: usize = 100;
const MAX_SEARCH_DEPTH: usize = 16;
const MAX_COMMAND_BYTES: usize = 65_536;
const COMMAND_TIMEOUT_SECS: u64 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approval {
    NotRequired,
    Approved,
    Denied,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum ToolAction {
    ListDirectory {
        path: String,
    },
    ReadFile {
        path: String,
    },
    SearchFiles {
        path: String,
        query: String,
        max_results: usize,
    },
    CreateFile {
        path: String,
        content: String,
    },
    PatchFile {
        path: String,
        old_text: String,
        new_text: String,
    },
    GitStatus,
    GitDiff {
        path: String,
    },
    RunCommand {
        command: String,
    },
}

impl ToolAction {
    pub fn name(&self) -> &'static str {
        match self {
            Self::ListDirectory { .. } => "list_directory",
            Self::ReadFile { .. } => "read_file",
            Self::SearchFiles { .. } => "search_files",
            Self::CreateFile { .. } => "create_file",
            Self::PatchFile { .. } => "patch_file",
            Self::GitStatus => "git_status",
            Self::GitDiff { .. } => "git_diff",
            Self::RunCommand { .. } => "run_command",
        }
    }

    pub fn requires_approval(&self) -> bool {
        matches!(
            self,
            Self::CreateFile { .. } | Self::PatchFile { .. } | Self::RunCommand { .. }
        )
    }

    pub fn summary(&self) -> String {
        match self {
            Self::ListDirectory { path } => {
                format!("List {}", if path.is_empty() { "." } else { path })
            }
            Self::ReadFile { path } => format!("Read {path}"),
            Self::SearchFiles { query, .. } => format!("Search \"{query}\""),
            Self::CreateFile { path, .. } => format!("Create {path}"),
            Self::PatchFile { path, .. } => format!("Patch {path}"),
            Self::GitStatus => "Git status".into(),
            Self::GitDiff { path } => {
                format!("Git diff {}", if path.is_empty() { "." } else { path })
            }
            Self::RunCommand { command } => {
                let short: String = command.chars().take(80).collect();
                format!("Run `{short}`")
            }
        }
    }

    pub fn parse(name: &str, args_json: &str) -> Result<Self> {
        let v: serde_json::Value =
            serde_json::from_str(args_json).context("tool arguments must be valid JSON")?;
        let req_str = |k: &str| -> Result<String> {
            match v.get(k) {
                Some(serde_json::Value::String(s)) => Ok(s.clone()),
                Some(_) => bail!("tool argument '{k}' must be a string"),
                None => bail!("missing required tool argument '{k}'"),
            }
        };
        let opt_str = |k: &str| -> Result<String> {
            match v.get(k) {
                Some(serde_json::Value::String(s)) => Ok(s.clone()),
                Some(serde_json::Value::Null) | None => Ok(String::new()),
                Some(_) => bail!("tool argument '{k}' must be a string"),
            }
        };
        Ok(match name {
            "list_directory" => Self::ListDirectory {
                path: opt_str("path")?,
            },
            "read_file" => Self::ReadFile {
                path: req_str("path")?,
            },
            "search_files" => Self::SearchFiles {
                path: opt_str("path")?,
                query: req_str("query")?,
                max_results: v.get("max_results").and_then(|x| x.as_u64()).unwrap_or(50) as usize,
            },
            "create_file" => Self::CreateFile {
                path: req_str("path")?,
                content: req_str("content")?,
            },
            "patch_file" => Self::PatchFile {
                path: req_str("path")?,
                old_text: req_str("old_text")?,
                new_text: req_str("new_text")?,
            },
            "git_status" => Self::GitStatus,
            "git_diff" => Self::GitDiff {
                path: opt_str("path")?,
            },
            "run_command" => Self::RunCommand {
                command: req_str("command")?,
            },
            other => bail!("unknown tool: {other}"),
        })
    }

    pub fn args_sha256(&self) -> String {
        let serialized = serde_json::to_string(self).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(serialized.as_bytes());
        hex::encode(hasher.finalize())
    }
}

pub fn tool_schemas(include_mutating: bool) -> Vec<serde_json::Value> {
    let mut tools = vec![
        fn_schema(
            "list_directory",
            "List entries in a directory relative to the project root.",
            serde_json::json!({
                "type": "object",
                "properties": { "path": { "type": "string", "description": "Relative path, or empty for root." } }
            }),
        ),
        fn_schema(
            "read_file",
            "Read a UTF-8 text file inside the project root.",
            serde_json::json!({
                "type": "object",
                "properties": { "path": { "type": "string" } },
                "required": ["path"]
            }),
        ),
        fn_schema(
            "search_files",
            "Case-insensitive text search across project files.",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "query": { "type": "string" },
                    "max_results": { "type": "integer", "minimum": 1, "maximum": 100 }
                },
                "required": ["query"]
            }),
        ),
        fn_schema(
            "git_status",
            "Show short git status for the workspace.",
            serde_json::json!({ "type": "object", "properties": {} }),
        ),
        fn_schema(
            "git_diff",
            "Show unified git diff for the workspace or a single path.",
            serde_json::json!({
                "type": "object",
                "properties": { "path": { "type": "string" } }
            }),
        ),
    ];
    if include_mutating {
        tools.push(fn_schema(
            "create_file",
            "Create a new UTF-8 file (never overwrites existing files). Requires user approval.",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "content": { "type": "string" }
                },
                "required": ["path", "content"]
            }),
        ));
        tools.push(fn_schema(
            "patch_file",
            "Replace one exact unique snippet in an existing file. Requires user approval.",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "old_text": { "type": "string" },
                    "new_text": { "type": "string" }
                },
                "required": ["path", "old_text", "new_text"]
            }),
        ));
        tools.push(fn_schema(
            "run_command",
            "Run a shell command in the project root with timeout and output limit. Requires user approval.",
            serde_json::json!({
                "type": "object",
                "properties": { "command": { "type": "string" } },
                "required": ["command"]
            }),
        ));
    }
    tools
}

fn fn_schema(name: &str, description: &str, parameters: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "type": "function",
        "function": { "name": name, "description": description, "parameters": parameters }
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolOutput {
    pub summary: String,
    pub content: String,
    pub diff: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ToolExecutor {
    root: PathBuf,
}

impl ToolExecutor {
    pub fn new(project_root: impl AsRef<Path>) -> Result<Self> {
        let root = fs::canonicalize(project_root.as_ref()).with_context(|| {
            format!("resolving project root {}", project_root.as_ref().display())
        })?;
        anyhow::ensure!(root.is_dir(), "project root must be a directory");
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn list_project_files(&self, limit: usize) -> Vec<String> {
        let mut files = Vec::new();
        let walker = WalkBuilder::new(&self.root)
            .hidden(false)
            .git_ignore(true)
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();
                !matches!(
                    name.as_ref(),
                    ".git" | "target" | "node_modules" | ".gradle" | "build"
                )
            })
            .build();
        for entry in walker.flatten() {
            if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                if let Ok(rel) = entry.path().strip_prefix(&self.root) {
                    files.push(rel.to_string_lossy().into_owned());
                    if files.len() >= limit {
                        break;
                    }
                }
            }
        }
        files.sort();
        files
    }

    pub fn preview_diff(&self, action: &ToolAction) -> Option<String> {
        match action {
            ToolAction::CreateFile { path, content } => Some(unified_diff(path, "", content)),
            ToolAction::PatchFile {
                path,
                old_text,
                new_text,
            } => {
                let full = self.resolve_existing(path).ok()?;
                let existing = fs::read_to_string(full).ok()?;
                if existing.matches(old_text.as_str()).count() != 1 {
                    return None;
                }
                let updated = existing.replacen(old_text.as_str(), new_text.as_str(), 1);
                Some(unified_diff(path, &existing, &updated))
            }
            _ => None,
        }
    }

    pub fn execute(&self, action: ToolAction, approval: Approval) -> Result<ToolOutput> {
        match action {
            ToolAction::ListDirectory { path } => self.list_directory(&path),
            ToolAction::ReadFile { path } => self.read_file(&path),
            ToolAction::SearchFiles {
                path,
                query,
                max_results,
            } => self.search_files(&path, &query, max_results),
            ToolAction::CreateFile { path, content } => {
                anyhow::ensure!(
                    approval == Approval::Approved,
                    "creating files requires explicit user approval"
                );
                self.create_file(&path, content)
            }
            ToolAction::PatchFile {
                path,
                old_text,
                new_text,
            } => {
                anyhow::ensure!(
                    approval == Approval::Approved,
                    "patching files requires explicit user approval"
                );
                self.patch_file(&path, &old_text, &new_text)
            }
            ToolAction::GitStatus => self.run_git(&["status", "--short"]),
            ToolAction::GitDiff { path } => {
                if path.trim().is_empty() {
                    self.run_git(&["diff"])
                } else {
                    let rel = self.relative_path(&path)?;
                    self.run_git(&["diff", "--", &rel.to_string_lossy()])
                }
            }
            ToolAction::RunCommand { .. } => {
                bail!("run_command must be executed via execute_async")
            }
        }
    }

    pub async fn execute_async(
        &self,
        action: ToolAction,
        approval: Approval,
        cancel: CancellationToken,
    ) -> Result<ToolOutput> {
        match action {
            ToolAction::RunCommand { command } => {
                anyhow::ensure!(
                    approval == Approval::Approved,
                    "running shell commands requires explicit user approval"
                );
                self.run_command(&command, cancel).await
            }
            other => {
                let this = self.clone();
                tokio::task::spawn_blocking(move || this.execute(other, approval))
                    .await
                    .context("tool worker failed")?
            }
        }
    }

    fn relative_path(&self, raw: &str) -> Result<PathBuf> {
        anyhow::ensure!(!raw.trim().is_empty(), "path must not be empty");
        let candidate = Path::new(raw);
        anyhow::ensure!(!candidate.is_absolute(), "absolute paths are not allowed");
        for component in candidate.components() {
            anyhow::ensure!(
                matches!(component, Component::Normal(_)),
                "path traversal and non-normal path components are not allowed"
            );
        }
        Ok(candidate.to_path_buf())
    }

    fn resolve_existing(&self, raw: &str) -> Result<PathBuf> {
        let relative = self.relative_path(raw)?;
        let resolved =
            fs::canonicalize(self.root.join(relative)).context("resolving project path")?;
        anyhow::ensure!(
            resolved.starts_with(&self.root),
            "resolved path escapes the project root"
        );
        Ok(resolved)
    }

    fn list_directory(&self, raw: &str) -> Result<ToolOutput> {
        let directory = if raw.is_empty() {
            self.root.clone()
        } else {
            self.resolve_existing(raw)?
        };
        anyhow::ensure!(directory.is_dir(), "requested path is not a directory");
        let mut entries = Vec::new();
        for entry in fs::read_dir(&directory)? {
            if entries.len() >= MAX_DIRECTORY_ENTRIES {
                bail!("directory listing exceeds {MAX_DIRECTORY_ENTRIES} entries");
            }
            let entry = entry?;
            let kind = if entry.file_type()?.is_dir() {
                "dir"
            } else {
                "file"
            };
            entries.push(format!("{kind}\t{}", entry.file_name().to_string_lossy()));
        }
        entries.sort();
        Ok(ToolOutput {
            summary: format!("Listed {} entries", entries.len()),
            content: entries.join("\n"),
            diff: None,
        })
    }

    fn read_file(&self, raw: &str) -> Result<ToolOutput> {
        let path = self.resolve_existing(raw)?;
        anyhow::ensure!(path.is_file(), "requested path is not a regular file");
        let file = fs::File::open(&path)?;
        let mut limited = file.take(MAX_READ_BYTES as u64 + 1);
        let mut content = String::new();
        limited
            .read_to_string(&mut content)
            .context("file is not valid UTF-8 text")?;
        anyhow::ensure!(
            content.len() <= MAX_READ_BYTES,
            "file exceeds the 1 MiB tool read limit"
        );
        Ok(ToolOutput {
            summary: format!("Read {} bytes", content.len()),
            content,
            diff: None,
        })
    }

    fn search_files(&self, raw_path: &str, query: &str, max_results: usize) -> Result<ToolOutput> {
        let query = query.trim();
        anyhow::ensure!(!query.is_empty(), "search query must not be empty");
        anyhow::ensure!(
            query.chars().count() <= 256,
            "search query exceeds 256 characters"
        );
        anyhow::ensure!(
            (1..=MAX_SEARCH_RESULTS).contains(&max_results),
            "max_results must be between 1 and {MAX_SEARCH_RESULTS}"
        );

        let start = if raw_path.is_empty() {
            self.root.clone()
        } else {
            self.resolve_existing(raw_path)?
        };
        anyhow::ensure!(start.is_dir(), "search path must be a directory");

        let needle = query.to_lowercase();
        let mut pending = vec![(start, 0usize)];
        let mut visited = 0usize;
        let mut matches = Vec::new();

        while let Some((directory, depth)) = pending.pop() {
            for entry in fs::read_dir(&directory)? {
                visited += 1;
                anyhow::ensure!(
                    visited <= MAX_SEARCH_ENTRIES,
                    "search exceeded the {MAX_SEARCH_ENTRIES} entry safety limit"
                );
                let entry = entry?;
                let file_type = entry.file_type()?;
                if file_type.is_symlink() {
                    continue;
                }
                let name = entry.file_name();
                let name_text = name.to_string_lossy();
                if file_type.is_dir() {
                    if depth < MAX_SEARCH_DEPTH
                        && !matches!(
                            name_text.as_ref(),
                            ".git" | "target" | "node_modules" | ".gradle" | ".idea"
                        )
                    {
                        pending.push((entry.path(), depth + 1));
                    }
                    continue;
                }
                if !file_type.is_file() || matches!(name_text.as_ref(), ".DS_Store") {
                    continue;
                }
                let metadata = entry.metadata()?;
                if metadata.len() > MAX_READ_BYTES as u64 {
                    continue;
                }
                let Ok(file) = fs::File::open(entry.path()) else {
                    continue;
                };
                let mut limited = file.take(MAX_READ_BYTES as u64 + 1);
                let mut text = String::new();
                if limited.read_to_string(&mut text).is_err() || text.len() > MAX_READ_BYTES {
                    continue;
                }
                let relative = entry
                    .path()
                    .strip_prefix(&self.root)
                    .unwrap_or(entry.path().as_path())
                    .to_string_lossy()
                    .replace('\\', "/");
                for (line_number, line) in text.lines().enumerate() {
                    if line.to_lowercase().contains(&needle) {
                        let excerpt: String = line.chars().take(240).collect();
                        matches.push(format!("{relative}:{}: {excerpt}", line_number + 1));
                        if matches.len() >= max_results {
                            return Ok(ToolOutput {
                                summary: format!(
                                    "Found {} matches (result limit reached)",
                                    matches.len()
                                ),
                                content: matches.join("\n"),
                                diff: None,
                            });
                        }
                    }
                }
            }
        }
        Ok(ToolOutput {
            summary: format!("Found {} matches", matches.len()),
            content: matches.join("\n"),
            diff: None,
        })
    }

    fn create_file(&self, raw: &str, content: String) -> Result<ToolOutput> {
        anyhow::ensure!(
            content.len() <= MAX_READ_BYTES,
            "file content exceeds the 1 MiB tool write limit"
        );
        let relative = self.relative_path(raw)?;
        let file_name = relative
            .file_name()
            .context("file path must include a filename")?;
        let parent = relative.parent().unwrap_or_else(|| Path::new(""));
        let raw_parent = self.root.join(parent);
        // Create missing nested directories only when every existing ancestor stays inside root.
        let mut ancestor = raw_parent.as_path();
        while !ancestor.exists() {
            ancestor = ancestor
                .parent()
                .context("resolving destination ancestor")?;
        }
        let canon_ancestor =
            fs::canonicalize(ancestor).context("resolving destination ancestor")?;
        anyhow::ensure!(
            canon_ancestor.starts_with(&self.root),
            "destination directory escapes the project root"
        );
        if !raw_parent.exists() {
            fs::create_dir_all(&raw_parent).context("creating destination directories")?;
        }
        let parent_path =
            fs::canonicalize(&raw_parent).context("resolving destination directory")?;
        anyhow::ensure!(
            parent_path.starts_with(&self.root),
            "destination directory escapes the project root"
        );
        anyhow::ensure!(
            parent_path.is_dir(),
            "destination parent is not a directory"
        );
        let destination = parent_path.join(file_name);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&destination)
            .context("creating new file; existing files are never overwritten by this tool")?;
        if let Err(error) = file
            .write_all(content.as_bytes())
            .and_then(|_| file.sync_all())
        {
            drop(file);
            let _ = fs::remove_file(&destination);
            return Err(error).context("writing approved project file");
        }
        let diff = unified_diff(raw, "", &content);
        Ok(ToolOutput {
            summary: format!("Created {}", relative.display()),
            content: format!("Created {}", relative.display()),
            diff: Some(diff),
        })
    }

    fn patch_file(&self, raw: &str, old_text: &str, new_text: &str) -> Result<ToolOutput> {
        anyhow::ensure!(!old_text.is_empty(), "old_text must not be empty");
        let path = self.resolve_existing(raw)?;
        anyhow::ensure!(path.is_file(), "requested path is not a regular file");
        let existing = fs::read_to_string(&path).context("reading file for patch")?;
        let count = existing.matches(old_text).count();
        anyhow::ensure!(
            count == 1,
            "expected exactly 1 match for old_text, found {count}"
        );
        let updated = existing.replacen(old_text, new_text, 1);
        anyhow::ensure!(
            updated.len() <= MAX_READ_BYTES,
            "patched file exceeds 1 MiB limit"
        );
        let diff = unified_diff(raw, &existing, &updated);
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".into());
        let tmp = path.with_file_name(format!(".{name}.{}.ditch-tmp", uuid::Uuid::new_v4()));
        if let Err(err) = fs::write(&tmp, updated.as_bytes()) {
            let _ = fs::remove_file(&tmp);
            return Err(err).context("writing temporary patch file");
        }
        if let Err(err) = fs::rename(&tmp, &path) {
            let _ = fs::remove_file(&tmp);
            return Err(err).context("replacing patched file");
        }
        Ok(ToolOutput {
            summary: format!("Patched {raw}"),
            content: diff.clone(),
            diff: Some(diff),
        })
    }

    fn run_git(&self, args: &[&str]) -> Result<ToolOutput> {
        let output = std::process::Command::new("git")
            .args(args)
            .current_dir(&self.root)
            .output()
            .context("running git command")?;
        let mut combined = String::from_utf8_lossy(&output.stdout).into_owned();
        if !output.stderr.is_empty() {
            if !combined.is_empty() {
                combined.push('\n');
            }
            combined.push_str(&String::from_utf8_lossy(&output.stderr));
        }
        let truncated = combined.chars().take(MAX_COMMAND_BYTES).collect::<String>();
        let is_diff = args.first() == Some(&"diff") && !truncated.is_empty();
        Ok(ToolOutput {
            summary: format!(
                "git {} (exit {})",
                args.join(" "),
                output.status.code().unwrap_or(-1)
            ),
            content: truncated.clone(),
            diff: if is_diff { Some(truncated) } else { None },
        })
    }

    async fn run_command(&self, command: &str, cancel: CancellationToken) -> Result<ToolOutput> {
        anyhow::ensure!(!command.trim().is_empty(), "command must not be empty");
        let mut cmd = if cfg!(windows) {
            let mut c = tokio::process::Command::new("cmd");
            c.arg("/C").arg(command);
            c
        } else {
            let mut c = tokio::process::Command::new("sh");
            c.arg("-c").arg(command);
            c
        };
        cmd.current_dir(&self.root)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = cmd.spawn().context("spawning command")?;
        let mut stdout = child.stdout.take();
        let mut stderr = child.stderr.take();

        // Cap buffered bytes to avoid OOM while draining remaining output to prevent pipe deadlocks.
        let out_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            if let Some(mut s) = stdout.take() {
                let cap = (MAX_COMMAND_BYTES + 1) as u64;
                let _ = (&mut s).take(cap).read_to_end(&mut buf).await;
                let _ = tokio::io::copy(&mut s, &mut tokio::io::sink()).await;
            }
            buf
        });
        let err_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            if let Some(mut s) = stderr.take() {
                let cap = (MAX_COMMAND_BYTES + 1) as u64;
                let _ = (&mut s).take(cap).read_to_end(&mut buf).await;
                let _ = tokio::io::copy(&mut s, &mut tokio::io::sink()).await;
            }
            buf
        });

        let status = tokio::select! {
            _ = cancel.cancelled() => {
                let _ = child.kill().await;
                bail!("command cancelled");
            }
            _ = tokio::time::sleep(Duration::from_secs(COMMAND_TIMEOUT_SECS)) => {
                let _ = child.kill().await;
                bail!("command timed out after {COMMAND_TIMEOUT_SECS}s");
            }
            res = child.wait() => res.context("waiting for command")?,
        };

        let out_buf = out_task.await.unwrap_or_default();
        let err_buf = err_task.await.unwrap_or_default();

        let mut combined = String::from_utf8_lossy(&out_buf).into_owned();
        if !err_buf.is_empty() {
            if !combined.is_empty() {
                combined.push('\n');
            }
            combined.push_str(&String::from_utf8_lossy(&err_buf));
        }
        if combined.len() > MAX_COMMAND_BYTES {
            let mut cut = MAX_COMMAND_BYTES;
            while cut > 0 && !combined.is_char_boundary(cut) {
                cut -= 1;
            }
            combined.truncate(cut);
            combined.push_str("\n...[output truncated]");
        }
        Ok(ToolOutput {
            summary: format!("exit {}", status.code().unwrap_or(-1)),
            content: combined,
            diff: None,
        })
    }
}

pub fn unified_diff(path: &str, before: &str, after: &str) -> String {
    TextDiff::from_lines(before, after)
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{path}"), &format!("b/{path}"))
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn project() -> PathBuf {
        let path = std::env::temp_dir().join(format!("ditch-tools-{}", Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn rejects_parent_traversal() {
        let root = project();
        let tools = ToolExecutor::new(&root).unwrap();
        assert!(tools
            .execute(
                ToolAction::ReadFile {
                    path: "../outside".into()
                },
                Approval::NotRequired
            )
            .is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reads_only_files_inside_project() {
        let root = project();
        fs::write(root.join("note.txt"), "safe").unwrap();
        let tools = ToolExecutor::new(&root).unwrap();
        let output = tools
            .execute(
                ToolAction::ReadFile {
                    path: "note.txt".into(),
                },
                Approval::NotRequired,
            )
            .unwrap();
        assert_eq!(output.content, "safe");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn file_creation_requires_approval_and_never_overwrites() {
        let root = project();
        let tools = ToolExecutor::new(&root).unwrap();
        let action = ToolAction::CreateFile {
            path: "new.txt".into(),
            content: "approved".into(),
        };
        assert!(tools
            .execute(action.clone(), Approval::NotRequired)
            .is_err());
        tools.execute(action.clone(), Approval::Approved).unwrap();
        assert!(tools.execute(action, Approval::Approved).is_err());
        assert_eq!(
            fs::read_to_string(root.join("new.txt")).unwrap(),
            "approved"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn patch_file_requires_approval_and_returns_unified_diff() {
        let root = project();
        fs::write(root.join("app.rs"), "fn main() { println!(\"old\"); }\n").unwrap();
        let tools = ToolExecutor::new(&root).unwrap();
        let action = ToolAction::PatchFile {
            path: "app.rs".into(),
            old_text: "old".into(),
            new_text: "new".into(),
        };
        assert!(tools.execute(action.clone(), Approval::Denied).is_err());
        let out = tools.execute(action, Approval::Approved).unwrap();
        let diff = out.diff.unwrap();
        assert!(diff.contains("-fn main() { println!(\"old\"); }"));
        assert!(diff.contains("+fn main() { println!(\"new\"); }"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn searches_text_files_with_line_numbers_and_skips_build_directories() {
        let root = project();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("target")).unwrap();
        fs::write(
            root.join("src/lib.rs"),
            "pub fn hello() {}\n// SearchMarker\n",
        )
        .unwrap();
        fs::write(
            root.join("target/generated.rs"),
            "// SearchMarker should be skipped",
        )
        .unwrap();
        let tools = ToolExecutor::new(&root).unwrap();
        let output = tools
            .execute(
                ToolAction::SearchFiles {
                    path: String::new(),
                    query: "searchmarker".into(),
                    max_results: 10,
                },
                Approval::NotRequired,
            )
            .unwrap();
        assert!(output.content.contains("src/lib.rs:2:"));
        assert!(!output.content.contains("target/generated.rs"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_empty_or_excessive_search_requests() {
        let root = project();
        let tools = ToolExecutor::new(&root).unwrap();
        assert!(tools
            .execute(
                ToolAction::SearchFiles {
                    path: String::new(),
                    query: " ".into(),
                    max_results: 10
                },
                Approval::NotRequired
            )
            .is_err());
        assert!(tools
            .execute(
                ToolAction::SearchFiles {
                    path: String::new(),
                    query: "x".into(),
                    max_results: 101
                },
                Approval::NotRequired
            )
            .is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
