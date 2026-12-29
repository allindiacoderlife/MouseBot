//! MouseBot agent crate.
//!
//! This crate is intentionally separate from the (future) desktop-control
//! crates. It owns the model-facing vocabulary — actions, plans, and the
//! deterministic executor — so the planner layer, the validation suite, and
//! the eventual Windows UIA engine can all share one definition of what a
//! run looks like.

pub mod action;
pub mod agenda;
pub mod backend;
pub mod bot;
pub mod controller;
pub mod desktop;
pub mod executor;
pub mod gate;
pub mod harness;
pub mod lens_flow;
pub mod local;
pub mod model_profile;
pub mod numbers;
pub mod plan;
pub mod plan_guard;
pub mod prepare;
pub mod prompt;
pub mod sandbox;
pub mod search;
pub mod settle;
pub mod shapes;
pub mod task_record;
pub mod tictactoe;
pub mod verify;

pub use action::Action;
pub use agenda::{AgendaGoal, AgendaStack, strip_mid_sentence_reversal};
pub use backend::{Backend, BackendError, MockBackend};
pub use bot::{BoardCell, read_board_cells};
pub use controller::{ControllerDecision, ScoredCandidate, decide_local, rank_candidates};
pub use desktop::DesktopBackend;
pub use executor::{ExecutionReport, ExecutorError, SafetyPolicy, execute_plan};
pub use gate::{ActionKey, DispatchCheck, ExecutionGate, GateVerdict, WindowBinding};
pub use harness::{AgentHarness, AgentRunOutcome, HarnessError};
pub use lens_flow::{LensGesture, LensMode, ResolvedLensContext, resolve_lens_context};
pub use local::{LocalShortcut, normalize_command, resolve_local_shortcut};
pub use model_profile::{ModelFamily, ModelPromptProfile};
pub use numbers::{NumberOverlayMap, NumberedItem};
pub use plan::{PlanError, parse_and_count, parse_plan};
pub use plan_guard::{PlanStepVerdict, StepExpectation, check_step_expectation};
pub use prepare::{PreparedSession, prepare_session};
pub use prompt::{BASE_SYSTEM_PROMPT, format_snapshot_for_prompt, system_prompt};
pub use sandbox::{SandboxHandle, SandboxState, run_sandbox_window_process};
pub use search::{GameState, best_bounded_move};
pub use settle::{has_meaningful_ui_change, is_clock_like_text};
pub use shapes::{ShapeKind, classify_stroke};
pub use task_record::TaskRecord;
pub use tictactoe::{Cell, best_move, winner};
pub use verify::verify_expectation;
