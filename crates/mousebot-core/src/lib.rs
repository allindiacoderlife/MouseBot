pub mod app_notes;
pub mod config;
pub mod memory;
pub mod network;
pub mod paths;
pub mod russian;
pub mod steer;
pub mod trace;

pub use app_notes::{sanitize_note_line, AppNoteEntry, AppNotesStore};
pub use config::{
    default_excluded_apps, find_moonshine_medium, is_excluded_app, moonshine_medium_installed,
    AppConfig, ByokConfig, HotkeyConfig, NotchGlassConfig, NotchMode, ProviderKind, ReasoningEffort,
    SpeechModel, VoiceConfig, VoiceFeedbackMode,
};
pub use memory::{MemoryHit, MemoryStore, RecentVisit};
pub use network::{
    detect_quota_or_rate_limit, diagnose_provider_error, diagnose_slow_turn, FailureDiagnosis,
    NetworkMonitor, NetworkSnapshot, NetworkStatus,
};
pub use steer::{ControlPriority, SteerEvent, SteerSignal, SteerSource, SteeringHub};
pub use trace::{
    LatencyStats, RunMetrics, RunTrace, TraceEvent, TraceEventKind, TraceStore, VerificationState,
};

pub use uuid::Uuid;
