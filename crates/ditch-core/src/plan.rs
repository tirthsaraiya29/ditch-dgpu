use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentPlan {
    pub id: Uuid,
    pub task_id: Uuid,
    pub objective: String,
    pub steps: Vec<PlanStep>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlanStep {
    pub id: Uuid,
    pub title: String,
    pub action: String,
    pub expected_outcome: String,
    pub depends_on: Vec<Uuid>,
    pub risk: StepRisk,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StepRisk {
    ReadOnly,
    Reversible,
    Destructive,
    ExternalSideEffect,
}

impl AgentPlan {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.objective.trim().is_empty(),
            "plan objective must not be empty"
        );
        anyhow::ensure!(
            !self.steps.is_empty(),
            "plan must contain at least one step"
        );
        let mut ids = HashMap::new();
        for (index, step) in self.steps.iter().enumerate() {
            anyhow::ensure!(
                !step.title.trim().is_empty(),
                "step title must not be empty"
            );
            anyhow::ensure!(
                !step.action.trim().is_empty(),
                "step action must not be empty"
            );
            anyhow::ensure!(
                !step.expected_outcome.trim().is_empty(),
                "step outcome must not be empty"
            );
            anyhow::ensure!(
                ids.insert(step.id, index).is_none(),
                "plan contains duplicate step identifiers"
            );
            let mut dependencies = step.depends_on.clone();
            dependencies.sort();
            dependencies.dedup();
            anyhow::ensure!(
                dependencies.len() == step.depends_on.len(),
                "step contains duplicate dependencies"
            );
            anyhow::ensure!(
                !step.depends_on.contains(&step.id),
                "step cannot depend on itself"
            );
        }
        for step in &self.steps {
            for dependency in &step.depends_on {
                anyhow::ensure!(
                    ids.contains_key(dependency),
                    "step references an unknown dependency"
                );
            }
        }
        self.topological_order().map(|_| ())
    }

    /// Returns a stable dependency-respecting order, rejecting cycles.
    pub fn topological_order(&self) -> anyhow::Result<Vec<Uuid>> {
        let indices: HashMap<Uuid, usize> = self
            .steps
            .iter()
            .enumerate()
            .map(|(index, step)| (step.id, index))
            .collect();
        anyhow::ensure!(
            indices.len() == self.steps.len(),
            "plan contains duplicate step identifiers"
        );
        let mut indegree = vec![0usize; self.steps.len()];
        let mut outgoing = vec![Vec::<usize>::new(); self.steps.len()];
        for (index, step) in self.steps.iter().enumerate() {
            for dependency in &step.depends_on {
                let parent = *indices
                    .get(dependency)
                    .ok_or_else(|| anyhow::anyhow!("step references an unknown dependency"))?;
                indegree[index] += 1;
                outgoing[parent].push(index);
            }
        }
        let mut ready = VecDeque::new();
        for (index, degree) in indegree.iter().enumerate() {
            if *degree == 0 {
                ready.push_back(index);
            }
        }
        let mut order = Vec::with_capacity(self.steps.len());
        while let Some(index) = ready.pop_front() {
            order.push(self.steps[index].id);
            for next in &outgoing[index] {
                indegree[*next] -= 1;
                if indegree[*next] == 0 {
                    ready.push_back(*next);
                }
            }
        }
        anyhow::ensure!(
            order.len() == self.steps.len(),
            "plan contains a dependency cycle"
        );
        Ok(order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(id: Uuid, dependencies: Vec<Uuid>) -> PlanStep {
        PlanStep {
            id,
            title: "Step".into(),
            action: "Perform bounded work".into(),
            expected_outcome: "Observable result".into(),
            depends_on: dependencies,
            risk: StepRisk::ReadOnly,
        }
    }

    #[test]
    fn orders_steps_after_their_dependencies() {
        let first = Uuid::new_v4();
        let second = Uuid::new_v4();
        let plan = AgentPlan {
            id: Uuid::new_v4(),
            task_id: Uuid::new_v4(),
            objective: "Complete task".into(),
            steps: vec![step(second, vec![first]), step(first, vec![])],
        };
        plan.validate().unwrap();
        let order = plan.topological_order().unwrap();
        assert!(
            order.iter().position(|id| *id == first).unwrap()
                < order.iter().position(|id| *id == second).unwrap()
        );
    }

    #[test]
    fn rejects_cycles_and_unknown_dependencies() {
        let first = Uuid::new_v4();
        let second = Uuid::new_v4();
        let mut plan = AgentPlan {
            id: Uuid::new_v4(),
            task_id: Uuid::new_v4(),
            objective: "Complete task".into(),
            steps: vec![step(first, vec![second]), step(second, vec![first])],
        };
        assert!(plan.validate().is_err());
        plan.steps[0].depends_on = vec![Uuid::new_v4()];
        assert!(plan.validate().is_err());
    }
}
