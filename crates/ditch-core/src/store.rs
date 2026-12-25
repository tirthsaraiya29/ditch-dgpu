use crate::Session;
use anyhow::{Context, Result};
use std::{fs, path::{Path, PathBuf}};
use uuid::Uuid;

#[derive(Clone, Debug)]
pub struct SessionStore { root: PathBuf }

impl SessionStore {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root).with_context(|| format!("creating session directory {}", root.display()))?;
        Ok(Self { root })
    }
    pub fn default_location() -> Result<Self> {
        let root = if cfg!(target_os = "windows") {
            PathBuf::from(std::env::var_os("APPDATA").context("APPDATA is not set")?).join("Ditch").join("sessions")
        } else if cfg!(target_os = "macos") {
            PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?).join("Library/Application Support/Ditch/sessions")
        } else {
            std::env::var_os("XDG_DATA_HOME").map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"))
                .join("ditch/sessions")
        };
        Self::new(root)
    }
    pub fn root(&self) -> &Path { &self.root }
    pub fn create(&self) -> Result<Session> {
        let session = Session::new("New session");
        self.save(&session)?;
        Ok(session)
    }
    pub fn save(&self, session: &Session) -> Result<()> {
        let destination = self.root.join(format!("{}.json", session.id));
        let temporary = self.root.join(format!(".{}.tmp", session.id));
        fs::write(&temporary, serde_json::to_vec_pretty(session)?)?;
        fs::rename(&temporary, &destination).with_context(|| format!("replacing {}", destination.display()))?;
        Ok(())
    }
    pub fn load(&self, id: Uuid) -> Result<Session> {
        let path = self.root.join(format!("{id}.json"));
        let session: Session = serde_json::from_slice(&fs::read(&path)?)?;
        anyhow::ensure!(session.id == id, "session identifier does not match filename");
        Ok(session)
    }
    pub fn list(&self) -> Result<Vec<Session>> {
        let mut sessions = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let path = entry?.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") { continue; }
            let session: Session = serde_json::from_slice(&fs::read(&path)?)
                .with_context(|| format!("parsing session {}", path.display()))?;
            sessions.push(session);
        }
        sessions.sort_by_key(|s| std::cmp::Reverse(s.updated_at_unix_ms));
        Ok(sessions)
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
}
