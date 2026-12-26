use crate::Session;
use anyhow::{Context, Result};
use std::{
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Clone, Debug)]
pub struct SessionStore {
    root: PathBuf,
}

impl SessionStore {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root)
            .with_context(|| format!("creating session directory {}", root.display()))?;
        Ok(Self { root })
    }
    pub fn default_location() -> Result<Self> {
        let root = if cfg!(target_os = "windows") {
            PathBuf::from(std::env::var_os("APPDATA").context("APPDATA is not set")?)
                .join("Ditch")
                .join("sessions")
        } else if cfg!(target_os = "macos") {
            PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?)
                .join("Library/Application Support/Ditch/sessions")
        } else {
            std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
                })
                .join("ditch/sessions")
        };
        Self::new(root)
    }
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn session_path(&self, id: Uuid) -> Result<PathBuf> {
        let file_name = format!("{}.json", id.hyphenated());
        let candidate = self.root.join(&file_name);
        anyhow::ensure!(
            candidate.parent() == Some(self.root.as_path()),
            "session path escapes store root"
        );
        if candidate.exists() {
            let canon_root = fs::canonicalize(&self.root)?;
            let canon_candidate = fs::canonicalize(&candidate)?;
            anyhow::ensure!(
                canon_candidate.starts_with(&canon_root),
                "session path resolves outside store root"
            );
            return Ok(canon_candidate);
        }
        Ok(candidate)
    }

    pub fn create(&self) -> Result<Session> {
        let session = Session::new("New session");
        self.save(&session)?;
        Ok(session)
    }
    pub fn save(&self, session: &Session) -> Result<()> {
        let destination = self.session_path(session.id)?;
        let temporary = self.root.join(format!(
            ".{}.{}.tmp",
            session.id.hyphenated(),
            Uuid::new_v4()
        ));
        let bytes = serde_json::to_vec_pretty(session)?;
        if let Err(err) = fs::write(&temporary, &bytes) {
            let _ = fs::remove_file(&temporary);
            return Err(err.into());
        }
        if let Err(err) = fs::rename(&temporary, &destination) {
            let _ = fs::remove_file(&temporary);
            return Err(err).with_context(|| format!("replacing {}", destination.display()));
        }
        Ok(())
    }
    pub fn load(&self, id: Uuid) -> Result<Session> {
        let path = self.session_path(id)?;
        let session: Session = serde_json::from_slice(&fs::read(&path)?)?;
        anyhow::ensure!(
            session.id == id,
            "session identifier does not match filename"
        );
        Ok(session)
    }
    pub fn list(&self) -> Result<Vec<Session>> {
        let mut sessions = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let path = entry?.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let raw = match fs::read(&path) {
                Ok(b) => b,
                Err(err) => {
                    eprintln!(
                        "warning: skipping unreadable session {}: {err}",
                        path.display()
                    );
                    continue;
                }
            };
            let session: Session = match serde_json::from_slice(&raw) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!(
                        "warning: skipping corrupt session {}: {err}",
                        path.display()
                    );
                    continue;
                }
            };
            sessions.push(session);
        }
        sessions.sort_by_key(|s| std::cmp::Reverse(s.updated_at_unix_ms));
        Ok(sessions)
    }

    pub fn rename(&self, id: Uuid, title: impl Into<String>) -> Result<Session> {
        let mut session = self.load(id)?;
        session.rename(title)?;
        self.save(&session)?;
        Ok(session)
    }

    pub fn delete(&self, id: Uuid) -> Result<()> {
        let path = self.session_path(id)?;
        fs::remove_file(&path).with_context(|| format!("deleting session {id}"))?;
        Ok(())
    }

    pub fn search(&self, query: &str) -> Result<Vec<Session>> {
        let query = query.trim().to_lowercase();
        let sessions = self.list()?;
        if query.is_empty() {
            return Ok(sessions);
        }
        Ok(sessions
            .into_iter()
            .filter(|session| {
                session.title.to_lowercase().contains(&query)
                    || session
                        .messages
                        .iter()
                        .any(|message| message.content.to_lowercase().contains(&query))
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Message, MessageRole};
    #[test]
    fn sessions_persist_and_reload() {
        let root = std::env::temp_dir().join(format!("ditch-store-{}", Uuid::new_v4()));
        let store = SessionStore::new(&root).unwrap();
        let mut session = store.create().unwrap();
        session.push(Message::new(MessageRole::User, "persist me"));
        store.save(&session).unwrap();
        assert_eq!(store.load(session.id).unwrap(), session);
        assert_eq!(store.list().unwrap().len(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn sessions_can_be_renamed_searched_and_deleted() {
        let root = std::env::temp_dir().join(format!("ditch-store-{}", Uuid::new_v4()));
        let store = SessionStore::new(&root).unwrap();
        let mut session = store.create().unwrap();
        session.push(Message::new(
            MessageRole::User,
            "Investigate Vulkan adapter",
        ));
        store.save(&session).unwrap();

        let renamed = store.rename(session.id, "GPU investigation").unwrap();
        assert_eq!(renamed.title, "GPU investigation");
        assert_eq!(store.search("gpu").unwrap().len(), 1);
        assert_eq!(store.search("vulkan").unwrap().len(), 1);
        assert!(store.search("missing").unwrap().is_empty());

        store.delete(session.id).unwrap();
        assert!(store.load(session.id).is_err());
        assert!(store.delete(session.id).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rename_rejects_empty_titles() {
        let root = std::env::temp_dir().join(format!("ditch-store-{}", Uuid::new_v4()));
        let store = SessionStore::new(&root).unwrap();
        let session = store.create().unwrap();
        assert!(store.rename(session.id, "   ").is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
