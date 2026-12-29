//! Agent run harness orchestrating controller, gate, planner, executor, and task record.

use crate::backend::Backend;
use crate::controller::{ControllerDecision, decide_local};
use crate::executor::{ExecutionReport, ExecutorError, SafetyPolicy, execute_plan};
use crate::gate::{ActionKey, DispatchCheck, ExecutionGate, GateVerdict};
use crate::model_profile::ModelPromptProfile;
use crate::plan::parse_plan;
use crate::prompt::{format_snapshot_for_prompt, system_prompt};
use crate::task_record::TaskRecord;
use mousebot_core::Config;
use mousebot_providers::{ByokConfig, TurnRequest, run_turn};
use mousebot_uia::UiSnapshot;
use thiserror::Error;

/// Errors returned by [`AgentHarness::run_goal`].
#[derive(Debug, Error)]
pub enum HarnessError {
    #[error("execution error: {0}")]
    Executor(#[from] ExecutorError),
    #[error("provider error: {0}")]
    Provider(String),
    #[error("plan parse error: {0}")]
    Plan(String),
    #[error("action requires user authorization: {0}")]
    AuthorizationRequired(String),
    #[error("gate blocked action: {0}")]
    GateBlocked(String),
}

/// Outcome of an [`AgentHarness`] run.
#[derive(Debug, Clone)]
pub struct AgentRunOutcome {
    pub used_local_shortcut: bool,
    pub report: ExecutionReport,
    pub task_record: TaskRecord,
}

/// Orchestrates a goal from local controller -> optional planner turn -> gated execution.
pub struct AgentHarness {
    config: Config,
    byok: ByokConfig,
    gate: ExecutionGate,
}

impl AgentHarness {
    /// Creates a new [`AgentHarness`] from `config` and `byok`.
    #[must_use]
    pub fn new(config: Config, byok: ByokConfig) -> Self {
        Self {
            config,
            byok,
            gate: ExecutionGate::new(),
        }
    }

    /// Runs `goal` against `backend` using `snapshot` as the current UI context.
    pub async fn run_goal(
        &mut self,
        run_id: &str,
        goal: &str,
        snapshot: &UiSnapshot,
        backend: &impl Backend,
    ) -> Result<AgentRunOutcome, HarnessError> {
        let mut record = TaskRecord::new(run_id, goal);
        let policy = SafetyPolicy {
            max_steps: self.config.max_steps as usize,
            refuse_consequential: self.config.safety_guard_on,
        };

        match decide_local(goal, snapshot) {
            ControllerDecision::Stop => {
                record.finished = true;
                return Ok(AgentRunOutcome {
                    used_local_shortcut: true,
                    report: ExecutionReport {
                        executed_steps: 0,
                        stopped_early: true,
                        attempted: Vec::new(),
                        summary: "stopped".to_string(),
                    },
                    task_record: record,
                });
            }
            ControllerDecision::RequireAuthorization { action, reason } => {
                if self.config.safety_guard_on {
                    record.failed_reason = Some(reason.clone());
                    return Err(HarnessError::AuthorizationRequired(format!(
                        "{}: {}",
                        action.label(),
                        reason
                    )));
                }
            }
            ControllerDecision::ExecuteLocal { action, .. } => {
                let dom_gen = self.gate.dom_generation();
                let verdict = self.gate.check(&DispatchCheck {
                    key: ActionKey {
                        run_id: run_id.to_string(),
                        plan_revision: 1,
                        seq: 1,
                    },
                    action_cancel_generation: 1,
                    current_cancel_generation: 1,
                    action_dom_generation: dom_gen,
                    provider_ready: true,
                    kind: &action.label(),
                    bound_window: None,
                    current_window: None,
                    consequential_authorized: !self.config.safety_guard_on,
                });
                if verdict != GateVerdict::Allow {
                    return Err(HarnessError::GateBlocked(format!("{verdict:?}")));
                }
                let plan = vec![action];
                let report = execute_plan(&plan, backend, &policy)?;
                for a in &report.attempted {
                    record.record_step(a.label());
                }
                record.finished = true;
                return Ok(AgentRunOutcome {
                    used_local_shortcut: true,
                    report,
                    task_record: record,
                });
            }
            ControllerDecision::ConsultPlanner { .. } => {}
        }

        let profile = ModelPromptProfile::for_model(
            self.config.provider,
            &self.config.model,
            self.config.effort,
        );
        let req = TurnRequest {
            model: self.config.model.clone(),
            effort: self.config.effort,
            system_prompt: system_prompt(&profile),
            user_prompt: format!(
                "GOAL: {goal}\n\n{}",
                format_snapshot_for_prompt(snapshot, 64)
            ),
            images: Vec::new(),
        };

        let resp = run_turn(self.config.provider, &self.byok, &req)
            .await
            .map_err(|e| HarnessError::Provider(e.to_string()))?;
        let plan = parse_plan(&resp.text).map_err(|e| HarnessError::Plan(e.to_string()))?;
        let report = execute_plan(&plan, backend, &policy)?;
        for a in &report.attempted {
            record.record_step(a.label());
        }
        record.finished = true;
        Ok(AgentRunOutcome {
            used_local_shortcut: false,
            report,
            task_record: record,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::MockBackend;

    #[tokio::test]
    async fn harness_executes_local_scroll_without_provider_call() {
        let mut harness = AgentHarness::new(Config::default(), ByokConfig::default());
        let backend = MockBackend::new();
        let outcome = harness
            .run_goal("r1", "scroll down 2", &UiSnapshot::default(), &backend)
            .await
            .unwrap();
        assert!(outcome.used_local_shortcut);
        assert_eq!(backend.executed_count(), 1);
        assert!(outcome.task_record.finished);
    }
}
