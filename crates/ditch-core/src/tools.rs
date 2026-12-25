use anyhow::{bail, Context, Result};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

const MAX_READ_BYTES: usize = 1_048_576;
const MAX_DIRECTORY_ENTRIES: usize = 500;
const MAX_SEARCH_ENTRIES: usize = 10_000;
const MAX_SEARCH_RESULTS: usize = 100;
const MAX_SEARCH_DEPTH: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approval {
    NotRequired,
    Approved,
    Denied,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolAction {
    ListDirectory { path: String },
    ReadFile { path: String },
    SearchFiles { path: String, query: String, max_results: usize },
    CreateFile { path: String, content: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolOutput {
    pub summary: String,
    pub content: String,
}

#[derive(Clone, Debug)]
pub struct ToolExecutor {
    root: PathBuf,
}

impl ToolExecutor {
    pub fn new(project_root: impl AsRef<Path>) -> Result<Self> {
        let root = fs::canonicalize(project_root.as_ref())
            .with_context(|| format!("resolving project root {}", project_root.as_ref().display()))?;
        anyhow::ensure!(root.is_dir(), "project root must be a directory");
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn execute(&self, action: ToolAction, approval: Approval) -> Result<ToolOutput> {
        match action {
            ToolAction::ListDirectory { path } => self.list_directory(&path),
            ToolAction::ReadFile { path } => self.read_file(&path),
            ToolAction::SearchFiles { path, query, max_results } => {
                self.search_files(&path, &query, max_results)
            }
            ToolAction::CreateFile { path, content } => {
                anyhow::ensure!(approval == Approval::Approved, "creating files requires explicit user approval");
                self.create_file(&path, content)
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
        let resolved = fs::canonicalize(self.root.join(relative)).context("resolving project path")?;
        anyhow::ensure!(resolved.starts_with(&self.root), "resolved path escapes the project root");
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
            let kind = if entry.file_type()?.is_dir() { "dir" } else { "file" };
            entries.push(format!("{kind}\t{}", entry.file_name().to_string_lossy()));
        }
        entries.sort();
        Ok(ToolOutput {
            summary: format!("Listed {} entries", entries.len()),
            content: entries.join("\n"),
        })
    }

    fn read_file(&self, raw: &str) -> Result<ToolOutput> {
        let path = self.resolve_existing(raw)?;
        anyhow::ensure!(path.is_file(), "requested path is not a regular file");
        let file = fs::File::open(&path)?;
        let mut limited = file.take(MAX_READ_BYTES as u64 + 1);
        let mut content = String::new();
        limited.read_to_string(&mut content).context("file is not valid UTF-8 text")?;
        anyhow::ensure!(content.len() <= MAX_READ_BYTES, "file exceeds the 1 MiB tool read limit");
        Ok(ToolOutput {
            summary: format!("Read {} bytes", content.len()),
            content,
        })
    }

    fn search_files(&self, raw_path: &str, query: &str, max_results: usize) -> Result<ToolOutput> {
        let query = query.trim();
        anyhow::ensure!(!query.is_empty(), "search query must not be empty");
        anyhow::ensure!(query.chars().count() <= 256, "search query exceeds 256 characters");
        anyhow::ensure!((1..=MAX_SEARCH_RESULTS).contains(&max_results),
            "max_results must be between 1 and {MAX_SEARCH_RESULTS}");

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
                anyhow::ensure!(visited <= MAX_SEARCH_ENTRIES,
                    "search exceeded the {MAX_SEARCH_ENTRIES} entry safety limit");
                let entry = entry?;
                let file_type = entry.file_type()?;
                if file_type.is_symlink() {
                    continue;
                }
                let name = entry.file_name();
                let name_text = name.to_string_lossy();
                if file_type.is_dir() {
                    if depth < MAX_SEARCH_DEPTH
                        && !matches!(name_text.as_ref(), ".git" | "target" | "node_modules" | ".gradle" | ".idea")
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
                let file = match fs::File::open(entry.path()) {
                    Ok(file) => file,
                    Err(_) => continue,
                };
                let mut limited = file.take(MAX_READ_BYTES as u64 + 1);
                let mut text = String::new();
                if limited.read_to_string(&mut text).is_err() || text.len() > MAX_READ_BYTES {
                    continue;
                }
                let relative = entry.path().strip_prefix(&self.root)
                    .unwrap_or(entry.path().as_path()).to_string_lossy().into_owned();
                for (line_number, line) in text.lines().enumerate() {
                    if line.to_lowercase().contains(&needle) {
                        let excerpt: String = line.chars().take(240).collect();
                        matches.push(format!("{relative}:{}: {excerpt}", line_number + 1));
                        if matches.len() >= max_results {
                            return Ok(ToolOutput {
                                summary: format!("Found {} matches (result limit reached)", matches.len()),
                                content: matches.join("\n"),
                            });
                        }
                    }
                }
            }
        }
        Ok(ToolOutput {
            summary: format!("Found {} matches", matches.len()),
            content: matches.join("\n"),
        })
    }

    fn create_file(&self, raw: &str, content: String) -> Result<ToolOutput> {
        anyhow::ensure!(content.len() <= MAX_READ_BYTES, "file content exceeds the 1 MiB tool write limit");
        let relative = self.relative_path(raw)?;
        let file_name = relative.file_name().context("file path must include a filename")?;
        let parent = relative.parent().unwrap_or_else(|| Path::new(""));
        let parent_path = fs::canonicalize(self.root.join(parent)).context("resolving destination directory")?;
        anyhow::ensure!(parent_path.starts_with(&self.root), "destination directory escapes the project root");
        anyhow::ensure!(parent_path.is_dir(), "destination parent is not a directory");
        let destination = parent_path.join(file_name);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&destination)
            .context("creating new file; existing files are never overwritten by this tool")?;
        if let Err(error) = file.write_all(content.as_bytes()).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(&destination);
            return Err(error).context("writing approved project file");
        }
        Ok(ToolOutput {
            summary: format!("Created {}", relative.display()),
            content: String::new(),
        })
    }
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
        assert!(tools.execute(
            ToolAction::ReadFile { path: "../outside".into() },
            Approval::NotRequired
        ).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reads_only_files_inside_project() {
        let root = project();
        fs::write(root.join("note.txt"), "safe").unwrap();
        let tools = ToolExecutor::new(&root).unwrap();
        let output = tools.execute(
            ToolAction::ReadFile { path: "note.txt".into() },
            Approval::NotRequired
        ).unwrap();
        assert_eq!(output.content, "safe");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn file_creation_requires_approval_and_never_overwrites() {
        let root = project();
        let tools = ToolExecutor::new(&root).unwrap();
        let action = ToolAction::CreateFile { path: "new.txt".into(), content: "approved".into() };
        assert!(tools.execute(action.clone(), Approval::NotRequired).is_err());
        tools.execute(action.clone(), Approval::Approved).unwrap();
        assert!(tools.execute(action, Approval::Approved).is_err());
        assert_eq!(fs::read_to_string(root.join("new.txt")).unwrap(), "approved");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn searches_text_files_with_line_numbers_and_skips_build_directories() {
        let root = project();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("target")).unwrap();
        fs::write(root.join("src/lib.rs"), "pub fn hello() {}\n// SearchMarker\n").unwrap();
        fs::write(root.join("target/generated.rs"), "// SearchMarker should be skipped").unwrap();
        let tools = ToolExecutor::new(&root).unwrap();
        let output = tools.execute(
            ToolAction::SearchFiles { path: String::new(), query: "searchmarker".into(), max_results: 10 },
            Approval::NotRequired
        ).unwrap();
        assert!(output.content.contains("src/lib.rs:2:"));
        assert!(!output.content.contains("target/generated.rs"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_empty_or_excessive_search_requests() {
        let root = project();
        let tools = ToolExecutor::new(&root).unwrap();
        assert!(tools.execute(
            ToolAction::SearchFiles { path: String::new(), query: " ".into(), max_results: 10 },
            Approval::NotRequired
        ).is_err());
        assert!(tools.execute(
            ToolAction::SearchFiles { path: String::new(), query: "x".into(), max_results: 101 },
            Approval::NotRequired
        ).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
