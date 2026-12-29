//! MouseBot agent crate.
//!
//! This crate is intentionally separate from the (future) desktop-control
//! crates. It owns the model-facing vocabulary — actions, plans, and the
//! deterministic executor — so the planner layer, the validation suite, and
//! the eventual Windows UIA engine can all share one definition of what a
//! run looks like.

pub mod action;
pub mod backend;
pub mod desktop;
pub mod executor;
pub mod plan;
pub mod sandbox;

pub use action::Action;
pub use backend::{Backend, BackendError, MockBackend};
pub use desktop::DesktopBackend;
pub use executor::{ExecutionReport, ExecutorError, SafetyPolicy, execute_plan};
pub use plan::{PlanError, parse_and_count, parse_plan};
pub use sandbox::{SandboxHandle, SandboxState, run_sandbox_window_process};
