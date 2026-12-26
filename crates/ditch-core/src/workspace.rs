use crate::{AgentPlan, ApprovalRequest, AuditEvent, Project, Task, VerificationReport};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use uuid::Uuid;

/// Append-only durable workspace journal. Each record is a complete entity
/// snapshot, so recovery never depends on partially-written in-place updates.
#[derive(Clone)]
pub struct WorkspaceStore {
    path: PathBuf,
    journal: Arc<Mutex<File>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "entity", rename_all = "snake_case")]
enum WorkspaceRecord {
    Task(Task),
    Plan(AgentPlan),
    Approval(ApprovalRequest),
    Verification(VerificationReport),
    Project(Project),
    Audit(AuditEvent),
    DeleteTask(Uuid),
    DeletePlan(Uuid),
    DeleteApproval(Uuid),
    DeleteVerification(Uuid),
    DeleteProject(Uuid),
}

#[derive(Default)]
struct WorkspaceSnapshot {
    tasks: HashMap<Uuid, Task>,
    plans: HashMap<Uuid, AgentPlan>,
    approvals: HashMap<Uuid, ApprovalRequest>,
    verifications: HashMap<Uuid, VerificationReport>,
    projects: HashMap<Uuid, Project>,
    audit_events: Vec<AuditEvent>,
}

impl WorkspaceStore {
    /// Opens (or creates) a journal file. Clones share an append/read lock;
    /// callers should keep one open store per journal in a process.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("creating workspace data directory {}", parent.display())
            })?;
        }
        let journal = OpenOptions::new()
            .create(true)
            .append(true)
            .read(true)
            .open(&path)
            .with_context(|| format!("opening workspace journal {}", path.display()))?;
        let store = Self {
            path,
            journal: Arc::new(Mutex::new(journal)),
        };
        store.snapshot()?;
        Ok(store)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn append(&self, record: &WorkspaceRecord) -> Result<()> {
        let mut journal = self
            .journal
            .lock()
            .map_err(|_| anyhow::anyhow!("workspace journal lock is poisoned"))?;
        let mut bytes = serde_json::to_vec(record).context("serializing workspace record")?;
        anyhow::ensure!(
            bytes.len() <= 4 * 1024 * 1024,
            "workspace record exceeds 4 MiB"
        );
        bytes.push(b'\n');
        journal
            .write_all(&bytes)
            .context("appending workspace journal record")?;
        journal
            .sync_data()
            .context("flushing workspace journal record")
    }

    fn snapshot(&self) -> Result<WorkspaceSnapshot> {
        let _guard = self
            .journal
            .lock()
            .map_err(|_| anyhow::anyhow!("workspace journal lock is poisoned"))?;
        let file = File::open(&self.path)
            .with_context(|| format!("reading workspace journal {}", self.path.display()))?;
        let reader = BufReader::new(file);
        let mut snapshot = WorkspaceSnapshot::default();
        for (index, line) in reader.lines().enumerate() {
            let line =
                line.with_context(|| format!("reading workspace journal line {}", index + 1))?;
            if line.trim().is_empty() {
                continue;
            }
            anyhow::ensure!(
                line.len() <= 4 * 1024 * 1024,
                "workspace journal line {} exceeds 4 MiB",
                index + 1
            );
            let record: WorkspaceRecord = serde_json::from_str(&line).with_context(|| {
                format!("corrupt workspace journal record at line {}", index + 1)
            })?;
            match record {
                WorkspaceRecord::Task(value) => {
                    snapshot.tasks.insert(value.id, value);
                }
                WorkspaceRecord::Plan(value) => {
                    snapshot.plans.insert(value.id, value);
                }
                WorkspaceRecord::Approval(value) => {
                    snapshot.approvals.insert(value.id, value);
                }
                WorkspaceRecord::Verification(value) => {
                    snapshot.verifications.insert(value.id, value);
                }
                WorkspaceRecord::Project(value) => {
                    snapshot.projects.insert(value.id, value);
                }
                WorkspaceRecord::Audit(value) => {
                    snapshot.audit_events.push(value);
                }
                WorkspaceRecord::DeleteTask(id) => {
                    snapshot.tasks.remove(&id);
                }
                WorkspaceRecord::DeletePlan(id) => {
                    snapshot.plans.remove(&id);
                }
                WorkspaceRecord::DeleteApproval(id) => {
                    snapshot.approvals.remove(&id);
                }
                WorkspaceRecord::DeleteVerification(id) => {
                    snapshot.verifications.remove(&id);
                }
                WorkspaceRecord::DeleteProject(id) => {
                    snapshot.projects.remove(&id);
                }
            }
        }
        Ok(snapshot)
    }

    pub fn save_task(&self, value: &Task) -> Result<()> {
        value.validate()?;
        self.append(&WorkspaceRecord::Task(value.clone()))
    }
    pub fn task(&self, id: Uuid) -> Result<Option<Task>> {
        let mut snapshot = self.snapshot()?;
        Ok(snapshot.tasks.remove(&id))
    }
    pub fn tasks(&self) -> Result<Vec<Task>> {
        let mut values: Vec<_> = self.snapshot()?.tasks.into_values().collect();
        values.sort_by_key(|value| std::cmp::Reverse(value.updated_at_unix_ms));
        Ok(values)
    }
    pub fn delete_task(&self, id: Uuid) -> Result<()> {
        self.append(&WorkspaceRecord::DeleteTask(id))
    }

    pub fn save_plan(&self, value: &AgentPlan) -> Result<()> {
        value.validate()?;
        self.append(&WorkspaceRecord::Plan(value.clone()))
    }
    pub fn plan(&self, id: Uuid) -> Result<Option<AgentPlan>> {
        let mut snapshot = self.snapshot()?;
        Ok(snapshot.plans.remove(&id))
    }
    pub fn plans(&self) -> Result<Vec<AgentPlan>> {
        Ok(self.snapshot()?.plans.into_values().collect())
    }
    pub fn delete_plan(&self, id: Uuid) -> Result<()> {
        self.append(&WorkspaceRecord::DeletePlan(id))
    }

    pub fn save_approval(&self, value: &ApprovalRequest) -> Result<()> {
        anyhow::ensure!(
            !value.tool_name.trim().is_empty(),
            "approval tool name must not be empty"
        );
        anyhow::ensure!(
            !value.summary.trim().is_empty(),
            "approval summary must not be empty"
        );
        match value.decision {
            crate::ApprovalDecision::Pending => {
                anyhow::ensure!(
                    value.decided_at_unix_ms.is_none() && value.decided_by.is_none(),
                    "pending approval cannot contain decision metadata"
                );
            }
            crate::ApprovalDecision::Approved
            | crate::ApprovalDecision::Denied
            | crate::ApprovalDecision::Expired
            | crate::ApprovalDecision::Revoked => {
                anyhow::ensure!(
                    value.decided_at_unix_ms.is_some(),
                    "resolved approval requires a decision timestamp"
                );
                anyhow::ensure!(
                    value
                        .decided_by
                        .as_deref()
                        .is_some_and(|actor| !actor.trim().is_empty()),
                    "resolved approval requires a decision actor"
                );
            }
        }
        self.append(&WorkspaceRecord::Approval(value.clone()))
    }
    pub fn approval(&self, id: Uuid) -> Result<Option<ApprovalRequest>> {
        let mut snapshot = self.snapshot()?;
        Ok(snapshot.approvals.remove(&id))
    }
    pub fn approvals(&self) -> Result<Vec<ApprovalRequest>> {
        let mut values: Vec<_> = self.snapshot()?.approvals.into_values().collect();
        values.sort_by_key(|value| std::cmp::Reverse(value.requested_at_unix_ms));
        Ok(values)
    }
    pub fn delete_approval(&self, id: Uuid) -> Result<()> {
        self.append(&WorkspaceRecord::DeleteApproval(id))
    }

    pub fn save_verification(&self, value: &VerificationReport) -> Result<()> {
        value.validate()?;
        self.append(&WorkspaceRecord::Verification(value.clone()))
    }
    pub fn verification(&self, id: Uuid) -> Result<Option<VerificationReport>> {
        let mut snapshot = self.snapshot()?;
        Ok(snapshot.verifications.remove(&id))
    }
    pub fn verifications(&self) -> Result<Vec<VerificationReport>> {
        let mut values: Vec<_> = self.snapshot()?.verifications.into_values().collect();
        values.sort_by_key(|value| std::cmp::Reverse(value.created_at_unix_ms));
        Ok(values)
    }
    pub fn delete_verification(&self, id: Uuid) -> Result<()> {
        self.append(&WorkspaceRecord::DeleteVerification(id))
    }
    pub fn save_project(&self, value: &Project) -> Result<()> {
        anyhow::ensure!(
            !value.name.trim().is_empty(),
            "project name must not be empty"
        );
        anyhow::ensure!(value.name.len() <= 120, "project name exceeds 120 bytes");
        let path = Path::new(&value.root_path);
        anyhow::ensure!(path.is_absolute(), "project root must be an absolute path");
        anyhow::ensure!(path.is_dir(), "project root must exist and be a directory");
        let canonical = std::fs::canonicalize(path).context("canonicalizing project root")?;
        let mut project = value.clone();
        project.root_path = canonical.to_string_lossy().into_owned();
        project.updated_at_unix_ms = now_ms();
        self.append(&WorkspaceRecord::Project(project))
    }
    pub fn projects(&self) -> Result<Vec<Project>> {
        let mut values: Vec<_> = self.snapshot()?.projects.into_values().collect();
        values.sort_by_key(|a| a.name.to_lowercase());
        Ok(values)
    }
    pub fn delete_project(&self, id: Uuid) -> Result<()> {
        self.append(&WorkspaceRecord::DeleteProject(id))
    }
    pub fn record_event(&self, event: &AuditEvent) -> Result<()> {
        event.validate()?;
        self.append(&WorkspaceRecord::Audit(event.clone()))
    }
    pub fn audit_events(&self, limit: usize) -> Result<Vec<AuditEvent>> {
        let mut events = self.snapshot()?.audit_events;
        events.sort_by_key(|event| std::cmp::Reverse(event.timestamp_unix_ms));
        events.truncate(limit.min(1000));
        Ok(events)
    }
}

fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CheckResult, EvidenceKind, StepStatus, VerificationCheck, VerificationEvidence};
    use std::fs;

    fn journal() -> PathBuf {
        std::env::temp_dir().join(format!("ditch-workspace-{}.jsonl", Uuid::new_v4()))
    }

    #[test]
    fn workspace_entities_survive_reopen_and_updates() {
        let path = journal();
        let store = WorkspaceStore::open(&path).unwrap();
        let mut task = Task::new(Uuid::new_v4(), "Build project", "Build and verify");
        store.save_task(&task).unwrap();
        task.transition(crate::TaskStatus::Planning).unwrap();
        store.save_task(&task).unwrap();
        assert_eq!(store.task(task.id).unwrap(), Some(task.clone()));
        let reopened = WorkspaceStore::open(&path).unwrap();
        assert_eq!(reopened.task(task.id).unwrap(), Some(task));
        assert_eq!(reopened.tasks().unwrap().len(), 1);
        drop(reopened);
        drop(store);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn journal_persists_plans_approvals_and_verification_evidence() {
        let path = journal();
        let store = WorkspaceStore::open(&path).unwrap();
        let task_id = Uuid::new_v4();
        let plan = AgentPlan {
            id: Uuid::new_v4(),
            task_id,
            objective: "Verify".into(),
            steps: vec![crate::PlanStep {
                id: Uuid::new_v4(),
                title: "Run tests".into(),
                action: "cargo test".into(),
                expected_outcome: "All tests pass".into(),
                depends_on: vec![],
                risk: crate::StepRisk::ReadOnly,
            }],
        };
        store.save_plan(&plan).unwrap();
        let approval = ApprovalRequest::new(task_id, "filesystem.write", "Create generated file");
        store.save_approval(&approval).unwrap();
        let report = VerificationReport::new(
            task_id,
            vec![VerificationCheck {
                id: Uuid::new_v4(),
                name: "Unit tests".into(),
                result: CheckResult::Passed,
                evidence: vec![VerificationEvidence {
                    kind: EvidenceKind::TestResult,
                    description: "Test suite passed".into(),
                    locator: Some("local run".into()),
                    content_digest: None,
                }],
            }],
        );
        store.save_verification(&report).unwrap();

        let reopened = WorkspaceStore::open(&path).unwrap();
        assert_eq!(reopened.plan(plan.id).unwrap(), Some(plan));
        assert_eq!(reopened.approval(approval.id).unwrap(), Some(approval));
        assert_eq!(reopened.verification(report.id).unwrap(), Some(report));
        drop(reopened);
        drop(store);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn deletes_are_durable_and_corruption_is_not_silently_ignored() {
        let path = journal();
        let store = WorkspaceStore::open(&path).unwrap();
        let task = Task::new(Uuid::new_v4(), "Delete me", "test");
        store.save_task(&task).unwrap();
        store.delete_task(task.id).unwrap();
        assert!(store.task(task.id).unwrap().is_none());
        drop(store);
        OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(b"{invalid-json}\n")
            .unwrap();
        assert!(WorkspaceStore::open(&path).is_err());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn projects_and_audit_events_survive_reopen_and_deletion() {
        let path = journal();
        let store = WorkspaceStore::open(&path).unwrap();
        let project = Project::new("Temporary project", std::env::temp_dir().to_string_lossy());
        store.save_project(&project).unwrap();
        assert_eq!(store.projects().unwrap().len(), 1);
        let event = AuditEvent::new(
            "local-user",
            "project.registered",
            "project",
            Some(project.id),
            "registered temporary project",
        );
        store.record_event(&event).unwrap();
        let reopened = WorkspaceStore::open(&path).unwrap();
        assert_eq!(reopened.audit_events(10).unwrap(), vec![event]);
        reopened.delete_project(project.id).unwrap();
        assert!(reopened.projects().unwrap().is_empty());
        drop(reopened);
        drop(store);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn resolved_approval_requires_decision_metadata() {
        let path = journal();
        let store = WorkspaceStore::open(&path).unwrap();
        let mut approval =
            ApprovalRequest::new(Uuid::new_v4(), "filesystem.write", "Create a file");
        approval.decision = crate::ApprovalDecision::Approved;
        assert!(store.save_approval(&approval).is_err());
        approval.decided_at_unix_ms = Some(1);
        approval.decided_by = Some("local-user".into());
        assert!(store.save_approval(&approval).is_ok());
        drop(store);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn invalid_entities_are_rejected_before_persistence() {
        let path = journal();
        let store = WorkspaceStore::open(&path).unwrap();
        let task = Task::new(Uuid::new_v4(), " ", "description");
        assert!(store.save_task(&task).is_err());
        let mut task = Task::new(Uuid::new_v4(), "valid", "description");
        let step = task.add_step("not passed", vec![]);
        task.record_step_result(step, StepStatus::Failed, vec![])
            .unwrap();
        assert!(task.transition(crate::TaskStatus::Completed).is_err());
        drop(store);
        fs::remove_file(path).unwrap();
    }
}
