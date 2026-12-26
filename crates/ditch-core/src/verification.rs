use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct VerificationReport {
    pub id: Uuid,
    pub task_id: Uuid,
    pub created_at_unix_ms: u128,
    pub checks: Vec<VerificationCheck>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct VerificationCheck {
    pub id: Uuid,
    pub name: String,
    pub result: CheckResult,
    pub evidence: Vec<VerificationEvidence>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CheckResult {
    Passed,
    Failed,
    Skipped,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct VerificationEvidence {
    pub kind: EvidenceKind,
    pub description: String,
    pub locator: Option<String>,
    pub content_digest: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
    TestResult,
    BuildResult,
    StaticAnalysis,
    DiffReview,
    RuntimeAssertion,
    VisualAssertion,
    ManualReview,
}

impl VerificationReport {
    pub fn new(task_id: Uuid, checks: Vec<VerificationCheck>) -> Self {
        Self {
            id: Uuid::new_v4(),
            task_id,
            created_at_unix_ms: now_ms(),
            checks,
        }
    }

    /// A report passes only when it contains checks, every check passed,
    /// and every passing check has traceable evidence.
    pub fn is_successful(&self) -> bool {
        !self.checks.is_empty()
            && self
                .checks
                .iter()
                .all(|check| check.result == CheckResult::Passed && !check.evidence.is_empty())
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.checks.is_empty(),
            "verification report must contain checks"
        );
        for check in &self.checks {
            anyhow::ensure!(
                !check.name.trim().is_empty(),
                "verification check name must not be empty"
            );
            if check.result == CheckResult::Passed {
                anyhow::ensure!(
                    !check.evidence.is_empty(),
                    "passing checks require evidence"
                );
            }
            for evidence in &check.evidence {
                anyhow::ensure!(
                    !evidence.description.trim().is_empty(),
                    "evidence description must not be empty"
                );
                if let Some(digest) = &evidence.content_digest {
                    anyhow::ensure!(
                        !digest.trim().is_empty(),
                        "evidence digest must not be empty"
                    );
                }
            }
        }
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
    fn successful_report_requires_evidence_for_every_check() {
        let task_id = Uuid::new_v4();
        let report = VerificationReport::new(
            task_id,
            vec![VerificationCheck {
                id: Uuid::new_v4(),
                name: "Unit tests".into(),
                result: CheckResult::Passed,
                evidence: vec![VerificationEvidence {
                    kind: EvidenceKind::TestResult,
                    description: "cargo test completed successfully".into(),
                    locator: Some("CI run 123".into()),
                    content_digest: None,
                }],
            }],
        );
        assert!(report.validate().is_ok());
        assert!(report.is_successful());
    }

    #[test]
    fn skipped_failed_or_unsubstantiated_checks_never_pass() {
        for result in [
            CheckResult::Failed,
            CheckResult::Skipped,
            CheckResult::Passed,
        ] {
            let report = VerificationReport::new(
                Uuid::new_v4(),
                vec![VerificationCheck {
                    id: Uuid::new_v4(),
                    name: "Required check".into(),
                    result,
                    evidence: vec![],
                }],
            );
            assert!(!report.is_successful());
            if result == CheckResult::Passed {
                assert!(report.validate().is_err());
            }
        }
    }
}
