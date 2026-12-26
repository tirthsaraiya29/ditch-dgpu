use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// Durable state of a user-requested unit of work. State changes are validated
/// by the domain layer; a model response alone can never mark a task complete.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Queued,
    Planning,
    Running,
    WaitingForApproval,
    Verifying,
    Completed,
    Failed,
    Cancelled,
}

impl TaskStatus {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        use TaskStatus::*;
        matches!(
            (self, next),
            (Queued, Planning | Cancelled)
                | (Planning, Running | Failed | Cancelled)
                | (Running, WaitingForApproval | Verifying | Failed | Cancelled)
                | (WaitingForApproval, Running | Failed | Cancelled)
                | (Verifying, Running | Completed | Failed | Cancelled)
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Task {
    pub id: Uuid,
    pub session_id: Uuid,
    pub title: String,
    pub description: String,
    pub status: TaskStatus,
    pub created_at_unix_ms: u128,
    pub updated_at_unix_ms: u128,
    pub steps: Vec<TaskStep>,
    pub failure: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskStep {
    pub id: Uuid,
    pub title: String,
    pub status: StepStatus,
    pub depends_on: Vec<Uuid>,
    pub evidence: Vec<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    Running,
    Passed,
    Failed,
    Skipped,
}

impl Task {
    /// Validates deserialized or externally constructed task data. Public
    /// fields are convenient for wire formats, so persistence must not assume
    /// every instance was created through the transition methods.
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.title.trim().is_empty(),
            "task title must not be empty"
        );
        anyhow::ensure!(
            !self.description.trim().is_empty(),
            "task description must not be empty"
        );
        let mut indices = HashMap::new();
        for (index, step) in self.steps.iter().enumerate() {
            anyhow::ensure!(
                !step.title.trim().is_empty(),
                "task step title must not be empty"
            );
            anyhow::ensure!(
                indices.insert(step.id, index).is_none(),
                "task contains duplicate step identifiers"
            );
            let mut unique = HashSet::new();
            for dependency in &step.depends_on {
                anyhow::ensure!(*dependency != step.id, "task step cannot depend on itself");
                anyhow::ensure!(
                    unique.insert(*dependency),
                    "task step contains duplicate dependencies"
                );
            }
            if step.status == StepStatus::Passed {
                anyhow::ensure!(
                    !step.evidence.is_empty()
                        && step.evidence.iter().all(|item| !item.trim().is_empty()),
                    "passed task steps require non-empty evidence"
                );
            }
        }
        let mut indegree = vec![0usize; self.steps.len()];
        let mut outgoing = vec![Vec::<usize>::new(); self.steps.len()];
        for (index, step) in self.steps.iter().enumerate() {
            for dependency in &step.depends_on {
                let parent = *indices
                    .get(dependency)
                    .ok_or_else(|| anyhow::anyhow!("task step references an unknown dependency"))?;
                indegree[index] += 1;
                outgoing[parent].push(index);
                if step.status == StepStatus::Passed {
                    anyhow::ensure!(
                        self.steps[parent].status == StepStatus::Passed,
                        "passed task steps require all dependencies to have passed"
                    );
                }
            }
        }
        let mut ready: Vec<usize> = indegree
            .iter()
            .enumerate()
            .filter_map(|(index, degree)| (*degree == 0).then_some(index))
            .collect();
        let mut visited = 0usize;
        while let Some(index) = ready.pop() {
            visited += 1;
            for next in &outgoing[index] {
                indegree[*next] -= 1;
                if indegree[*next] == 0 {
                    ready.push(*next);
                }
            }
        }
        anyhow::ensure!(
            visited == self.steps.len(),
            "task contains a dependency cycle"
        );
        if self.status == TaskStatus::Completed {
            anyhow::ensure!(
                !self.steps.is_empty()
                    && self
                        .steps
                        .iter()
                        .all(|step| step.status == StepStatus::Passed),
                "completed tasks require every acceptance step to pass"
            );
        }
        Ok(())
    }

    pub fn new(session_id: Uuid, title: impl Into<String>, description: impl Into<String>) -> Self {
        let now = now_ms();
        Self {
            id: Uuid::new_v4(),
            session_id,
            title: title.into(),
            description: description.into(),
            status: TaskStatus::Queued,
            created_at_unix_ms: now,
            updated_at_unix_ms: now,
            steps: Vec::new(),
            failure: None,
        }
    }

    pub fn transition(&mut self, next: TaskStatus) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.status.can_transition_to(next),
            "invalid task transition: {:?} -> {:?}",
            self.status,
            next
        );
        if next == TaskStatus::Completed {
            anyhow::ensure!(
                !self.steps.is_empty()
                    && self
                        .steps
                        .iter()
                        .all(|step| step.status == StepStatus::Passed),
                "a task can only complete when every acceptance step has passed"
            );
        }
        self.status = next;
        self.updated_at_unix_ms = now_ms();
        Ok(())
    }

    pub fn add_step(&mut self, title: impl Into<String>, depends_on: Vec<Uuid>) -> Uuid {
        let id = Uuid::new_v4();
        self.steps.push(TaskStep {
            id,
            title: title.into(),
            status: StepStatus::Pending,
            depends_on,
            evidence: Vec::new(),
        });
        self.updated_at_unix_ms = now_ms();
        id
    }

    pub fn record_step_result(
        &mut self,
        step_id: Uuid,
        status: StepStatus,
        evidence: Vec<String>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            matches!(
                status,
                StepStatus::Passed | StepStatus::Failed | StepStatus::Skipped
            ),
            "step result must be terminal"
        );
        let step_index = self
            .steps
            .iter()
            .position(|step| step.id == step_id)
            .ok_or_else(|| anyhow::anyhow!("task step not found"))?;
        let dependencies = self.steps[step_index].depends_on.clone();
        if status == StepStatus::Passed {
            for dependency in dependencies {
                let dependency_step = self
                    .steps
                    .iter()
                    .find(|candidate| candidate.id == dependency)
                    .ok_or_else(|| anyhow::anyhow!("step dependency not found"))?;
                anyhow::ensure!(
                    dependency_step.status == StepStatus::Passed,
                    "step dependencies must pass before this step can pass"
                );
            }
        }
        self.steps[step_index].status = status;
        self.steps[step_index].evidence = evidence;
        self.updated_at_unix_ms = now_ms();
        Ok(())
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

    #[test]
    fn task_cannot_complete_without_passed_acceptance_steps() {
        let mut task = Task::new(Uuid::new_v4(), "Verify change", "Run required checks");
        task.transition(TaskStatus::Planning).unwrap();
        task.transition(TaskStatus::Running).unwrap();
        task.transition(TaskStatus::Verifying).unwrap();
        assert!(task.transition(TaskStatus::Completed).is_err());
        let step = task.add_step("Unit tests", vec![]);
        task.record_step_result(step, StepStatus::Passed, vec!["cargo test passed".into()])
            .unwrap();
        task.transition(TaskStatus::Completed).unwrap();
    }

    #[test]
    fn invalid_transitions_are_rejected() {
        let mut task = Task::new(Uuid::new_v4(), "Task", "Description");
        assert!(task.transition(TaskStatus::Completed).is_err());
        assert!(task.transition(TaskStatus::Running).is_err());
    }

    #[test]
    fn dependencies_must_pass_before_acceptance_step() {
        let mut task = Task::new(Uuid::new_v4(), "Task", "Description");
        let first = task.add_step("Build", vec![]);
        let second = task.add_step("Integration tests", vec![first]);
        assert!(task
            .record_step_result(second, StepStatus::Passed, vec![])
            .is_err());
        task.record_step_result(first, StepStatus::Passed, vec!["build ok".into()])
            .unwrap();
        task.record_step_result(second, StepStatus::Passed, vec!["tests ok".into()])
            .unwrap();
    }
}
