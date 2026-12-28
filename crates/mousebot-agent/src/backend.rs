//! The backend abstraction the agent drives.
//!
//! The agent loop depends only on the [`Backend`] trait. A real Windows UIA
//! implementation lands later; tests use the in-memory [`MockBackend`].

use thiserror::Error;

/// Errors produced while a backend performs an action.
#[derive(Debug, Error)]
pub enum BackendError {
    /// The backend could not reach its target.
    #[error("target not found: {0}")]
    TargetNotFound(String),
    /// The action was refused (e.g. by the safety guard).
    #[error("action refused: {0}")]
    Refused(String),
    /// Something went wrong inside the backend.
    #[error("backend error: {0}")]
    Backend(String),
}

/// Result of a single action against the backend.
pub type ActionOutcome = Result<(), BackendError>;

/// A backend can perform actions for the agent loop.
pub trait Backend: Send + Sync {
    /// Execute a single action. Returns `Ok(())` on success.
    fn execute(&self, action: &crate::action::Action) -> ActionOutcome;

    /// Poll a condition requested by a `Verify` step.
    ///
    /// Returns `Ok(true)` if the expectation holds, `Ok(false)` if not, or an
    /// error if the check itself could not be performed.
    fn verify(&self, expectation: &str) -> Result<bool, BackendError>;
}

/// In-memory backend used by tests and headless runs.
///
/// Records which actions were executed so tests can assert on them, and
/// returns configurable verify results.
#[derive(Debug, Default)]
pub struct MockBackend {
    executed: std::sync::Mutex<Vec<crate::action::Action>>,
    /// If `Some(result)`, every `verify(expectation)` returns that result.
    verify_result: std::sync::Mutex<Option<bool>>,
    /// If set, `execute` returns this error for every action.
    execute_error: std::sync::Mutex<Option<BackendError>>,
}

impl MockBackend {
    /// A fresh, empty backend.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Make the backend refuse every action with the given error.
    pub fn with_execute_error(self, error: BackendError) -> Self {
        *self.execute_error.lock().unwrap() = Some(error);
        self
    }

    /// Make every `verify()` return `result`.
    pub fn with_verify_result(self, result: bool) -> Self {
        *self.verify_result.lock().unwrap() = Some(result);
        self
    }

    /// All actions executed against this backend, in order.
    #[must_use]
    pub fn executed(&self) -> Vec<crate::action::Action> {
        self.executed.lock().unwrap().clone()
    }

    /// Number of recorded actions.
    #[must_use]
    pub fn executed_count(&self) -> usize {
        self.executed.lock().unwrap().len()
    }
}

impl Backend for MockBackend {
    fn execute(&self, action: &crate::action::Action) -> ActionOutcome {
        if let Some(error) = self.execute_error.lock().unwrap().as_ref() {
            return Err(match error {
                BackendError::TargetNotFound(t) => BackendError::TargetNotFound(t.clone()),
                BackendError::Refused(r) => BackendError::Refused(r.clone()),
                BackendError::Backend(b) => BackendError::Backend(b.clone()),
            });
        }
        if matches!(action, crate::action::Action::Verify { .. }) {
            // Verification happens through `verify`, not `execute`.
            return Ok(());
        }
        self.executed.lock().unwrap().push(action.clone());
        Ok(())
    }

    fn verify(&self, _expectation: &str) -> Result<bool, BackendError> {
        Ok(self.verify_result.lock().unwrap().unwrap_or(true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;

    #[test]
    fn mock_records_executed_actions() {
        let backend = MockBackend::new();
        backend
            .execute(&Action::Click {
                target: "Submit".into(),
            })
            .unwrap();
        backend
            .execute(&Action::Key {
                combo: "enter".into(),
            })
            .unwrap();
        assert_eq!(backend.executed_count(), 2);
        assert_eq!(
            backend.executed()[0],
            Action::Click {
                target: "Submit".into()
            }
        );
    }

    #[test]
    fn mock_skips_verify_in_executed() {
        let backend = MockBackend::new();
        backend
            .execute(&Action::Verify {
                expectation: "Done".into(),
            })
            .unwrap();
        assert_eq!(backend.executed_count(), 0);
    }

    #[test]
    fn mock_verify_defaults_to_true() {
        let backend = MockBackend::new();
        assert!(backend.verify("anything").unwrap());
    }

    #[test]
    fn mock_verify_respects_configured_result() {
        let backend = MockBackend::new().with_verify_result(false);
        assert!(!backend.verify("Done").unwrap());
    }

    #[test]
    fn mock_returns_configured_error() {
        let backend = MockBackend::new().with_execute_error(BackendError::Backend("boom".into()));
        let err = backend
            .execute(&Action::Click { target: "x".into() })
            .unwrap_err();
        assert!(matches!(err, BackendError::Backend(_)));
    }
}
