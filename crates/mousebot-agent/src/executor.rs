//! Deterministic plan executor with a fail-fast safety guard.
//!
//! The executor walks a plan and applies it against a [`Backend`]. It is
//! intentionally simple and synchronous: no threads, no async runtime, no
//! model calls. Safety decisions live here so they are unit-testable.

use thiserror::Error;
use tracing::{info, warn};

use crate::action::Action;
use crate::backend::Backend;

/// Errors produced while a plan executes.
#[derive(Debug, Error)]
pub enum ExecutorError {
    /// The plan was refused by the safety guard.
    #[error("safety guard refused action #{index}: {reason}")]
    GuardRefused { index: usize, reason: String },
    /// A single action failed in the backend.
    #[error("action #{index} failed: {action}")]
    ActionFailed { index: usize, action: String },
    /// The run exceeded the configured step limit.
    #[error("plan exceeded step limit of {max_steps}")]
    StepLimitExceeded { max_steps: usize },
    /// A `Verify` step did not hold.
    #[error("verification failed at action #{index}: {expectation}")]
    VerificationFailed { index: usize, expectation: String },
}

/// Outcome of executing a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionReport {
    /// Steps that executed successfully.
    pub executed_steps: usize,
    /// Steps that were stopped by `Done` or the limit.
    pub stopped_early: bool,
    /// Actions that were attempted before anything failed.
    pub attempted: Vec<Action>,
    /// A human-readable final summary.
    pub summary: String,
}

/// Safety policy applied before every action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafetyPolicy {
    /// Refuse consequential actions (e.g. `open`) unless a human confirms.
    ///
    /// MouseBot does not yet have a native Confirm dialog; until then this
    /// flag refuses to execute consequential steps at all.
    pub refuse_consequential: bool,
    /// Hard limit on executed steps. `0` means "use the default".
    pub max_steps: usize,
}

impl Default for SafetyPolicy {
    fn default() -> Self {
        Self {
            refuse_consequential: true,
            max_steps: 24,
        }
    }
}

/// Execute a plan against a backend.
///
/// Fail-fast semantics: the first error — from the guard, a failed action, a
/// failed verification, or the step limit — stops the run and returns.
pub fn execute_plan(
    plan: &[Action],
    backend: &impl Backend,
    policy: &SafetyPolicy,
) -> Result<ExecutionReport, ExecutorError> {
    safety_check_plan(plan, policy)?;

    let max = if policy.max_steps == 0 {
        SafetyPolicy::default().max_steps
    } else {
        policy.max_steps
    };

    let mut report = ExecutionReport {
        executed_steps: 0,
        stopped_early: false,
        attempted: Vec::new(),
        summary: String::new(),
    };

    info!(steps = plan.len(), "executing plan");

    for (index, action) in plan.iter().enumerate() {
        if report.executed_steps >= max {
            return Err(ExecutorError::StepLimitExceeded { max_steps: max });
        }

        if action.is_consequential() && policy.refuse_consequential {
            warn!(index, action = %action, "safety guard refusing consequential action");
            return Err(ExecutorError::GuardRefused {
                index,
                reason: "consequential action refused by safety guard".into(),
            });
        }

        report.attempted.push(action.clone());

        match action {
            Action::Done => {
                report.stopped_early = true;
                report.summary =
                    format!("stopped at explicit done ({} steps)", report.executed_steps);
                info!("plan ended early via Done");
                return Ok(report);
            }
            Action::Verify { expectation } => {
                report.executed_steps += 1;
                match backend.verify(expectation) {
                    Ok(true) => {
                        info!(index, "verification passed");
                    }
                    Ok(false) => {
                        return Err(ExecutorError::VerificationFailed {
                            index,
                            expectation: expectation.clone(),
                        });
                    }
                    Err(err) => {
                        warn!(index, "verification error: {err}");
                        return Err(ExecutorError::ActionFailed {
                            index,
                            action: format!("verify \"{expectation}\""),
                        });
                    }
                }
            }
            other => {
                if let Err(err) = backend.execute(other) {
                    warn!(index, "action failed: {err}");
                    return Err(ExecutorError::ActionFailed {
                        index,
                        action: other.label(),
                    });
                }
                report.executed_steps += 1;
                info!(index, action = %other, "action executed");
            }
        }
    }

    report.summary = format!("completed {} steps", report.executed_steps);
    Ok(report)
}

/// Pre-validate the plan before executing it.
///
/// This catches obviously-bad plans early (too many steps). Per-action guard
/// decisions stay in the loop so partial reports are still useful.
fn safety_check_plan(plan: &[Action], policy: &SafetyPolicy) -> Result<(), ExecutorError> {
    if plan.is_empty() {
        return Err(ExecutorError::ActionFailed {
            index: 0,
            action: "empty plan".into(),
        });
    }
    let max = if policy.max_steps == 0 {
        SafetyPolicy::default().max_steps
    } else {
        policy.max_steps
    };
    if plan.len() > max {
        return Err(ExecutorError::StepLimitExceeded { max_steps: max });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{Backend, BackendError, MockBackend};

    fn policy() -> SafetyPolicy {
        SafetyPolicy::default()
    }

    #[test]
    fn executes_simple_plan() {
        let backend = MockBackend::new();
        let plan = vec![
            Action::Click {
                target: "Submit".into(),
            },
            Action::Key {
                combo: "enter".into(),
            },
            Action::Done,
        ];
        let report = execute_plan(&plan, &backend, &policy()).unwrap();
        assert_eq!(report.executed_steps, 2);
        assert!(report.stopped_early);
        assert_eq!(backend.executed_count(), 2);
    }

    #[test]
    fn guard_refuses_consequential_action() {
        let backend = MockBackend::new();
        let plan = vec![Action::Open {
            target: "notepad".into(),
        }];
        let err = execute_plan(&plan, &backend, &policy()).unwrap_err();
        assert!(matches!(err, ExecutorError::GuardRefused { index: 0, .. }));
        assert_eq!(backend.executed_count(), 0);
    }

    #[test]
    fn guard_allows_consequential_when_disabled() {
        let backend = MockBackend::new();
        let plan = vec![Action::Open {
            target: "notepad".into(),
        }];
        let policy = SafetyPolicy {
            refuse_consequential: false,
            max_steps: 24,
        };
        let report = execute_plan(&plan, &backend, &policy).unwrap();
        assert_eq!(report.executed_steps, 1);
        assert_eq!(backend.executed_count(), 1);
    }

    #[test]
    fn fails_fast_on_first_backend_error() {
        let backend = MockBackend::new().with_execute_error(BackendError::Backend("boom".into()));
        let plan = vec![
            Action::Click { target: "a".into() },
            Action::Click { target: "b".into() },
        ];
        let err = execute_plan(&plan, &backend, &policy()).unwrap_err();
        assert!(matches!(err, ExecutorError::ActionFailed { index: 0, .. }));
    }

    #[test]
    fn refuses_plans_over_step_limit() {
        let backend = MockBackend::new();
        let plan: Vec<Action> = (0..3)
            .map(|i| Action::Click {
                target: format!("el{i}"),
            })
            .collect();
        let policy = SafetyPolicy {
            refuse_consequential: false,
            max_steps: 2,
        };
        let err = execute_plan(&plan, &backend, &policy).unwrap_err();
        assert!(matches!(err, ExecutorError::StepLimitExceeded { .. }));
    }

    #[test]
    fn empty_plan_is_refused() {
        let backend = MockBackend::new();
        let err = execute_plan(&[], &backend, &policy()).unwrap_err();
        assert!(matches!(err, ExecutorError::ActionFailed { .. }));
    }

    #[test]
    fn verify_failure_stops_plan() {
        let backend = MockBackend::new().with_verify_result(false);
        let plan = vec![
            Action::Verify {
                expectation: "Done".into(),
            },
            Action::Click { target: "x".into() },
        ];
        let err = execute_plan(&plan, &backend, &policy()).unwrap_err();
        assert!(matches!(err, ExecutorError::VerificationFailed { .. }));
    }

    #[test]
    fn done_stops_plan_early() {
        let backend = MockBackend::new();
        let plan = vec![
            Action::Click { target: "a".into() },
            Action::Done,
            Action::Click { target: "b".into() },
        ];
        let report = execute_plan(&plan, &backend, &policy()).unwrap();
        assert!(report.stopped_early);
        assert_eq!(backend.executed_count(), 1);
    }

    #[test]
    fn backend_trait_is_object_safe() {
        // Guard against accidental trait changes that remove object safety.
        let backend: Box<dyn Backend> = Box::new(MockBackend::new());
        backend
            .execute(&Action::Click {
                target: "ok".into(),
            })
            .unwrap();
    }
}
