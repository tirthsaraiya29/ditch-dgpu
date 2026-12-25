use anyhow::{bail, Context, Result};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

const MAX_READ_BYTES: u64 = 1_048_576;
const MAX_DIRECTORY_ENTRIES: usize = 500;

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

    pub fn root(&self) -> &Path { &self.root }

    pub fn execute(&self, action: ToolAction, approval: Approval) -> Result<ToolOutput> {
        match action {
            ToolAction::ListDirectory { path } => self.list_directory(&path),
            ToolAction::ReadFile { path } => self.read_file(&path),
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
            anyhow::ensure!(matches!(component, Component::Normal(_)), "path traversal and non-normal path components are not allowed");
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
        let directory = if raw.is_empty() { self.root.clone() } else { self.resolve_existing(raw)? };
        anyhow::ensure!(directory.is_dir(), "requested path is not a directory");
        let mut entries = Vec::new();
        for entry in fs::read_dir(&directory)? {
            if entries.len() >= MAX_DIRECTORY_ENTRIES { bail!("directory listing exceeds {MAX_DIRECTORY_ENTRIES} entries"); }
            let entry = entry?;
            let kind = if entry.file_type()?.is_dir() { "dir" } else { "file" };
            entries.push(format!("{kind}\t{}", entry.file_name().to_string_lossy()));
        }
        entries.sort();
        Ok(ToolOutput { summary: format!("Listed {} entries", entries.len()), content: entries.join("\n") })
    }

    fn read_file(&self, raw: &str) -> Result<ToolOutput> {
        let path = self.resolve_existing(raw)?;
        anyhow::ensure!(path.is_file(), "requested path is not a regular file");
        let metadata = fs::metadata(&path)?;
        anyhow::ensure!(metadata.len() <= MAX_READ_BYTES, "file exceeds the 1 MiB tool read limit");
        let mut file = fs::File::open(&path)?;
        let mut content = String::new();
        file.read_to_string(&mut content).context("file is not valid UTF-8 text")?;
        Ok(ToolOutput { summary: format!("Read {} bytes", content.len()), content })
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
        let mut file = OpenOptions::new().write(true).create_new(true).open(&destination)
            .context("creating new file; existing files are never overwritten by this tool")?;
        if let Err(error) = file.write_all(content.as_bytes()).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(&destination);
            return Err(error).context("writing approved project file");
        }
        Ok(ToolOutput { summary: format!("Created {}", relative.display()), content: String::new() })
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
        assert!(tools.execute(ToolAction::ReadFile { path: "../outside".into() }, Approval::NotRequired).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reads_only_files_inside_project() {
        let root = project();
        fs::write(root.join("note.txt"), "safe").unwrap();
        let tools = ToolExecutor::new(&root).unwrap();
        let output = tools.execute(ToolAction::ReadFile { path: "note.txt".into() }, Approval::NotRequired).unwrap();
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
}
