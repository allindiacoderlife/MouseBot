//! MouseBot provider discovery, readiness caching, streaming parser, and turn runners.

pub mod byok;
pub mod cli;
pub mod discovery;
pub mod readiness;
pub mod stream_parser;
pub mod types;

use anyhow::Result;
use mousebot_core::ProviderKind;

pub use byok::{run_byok_turn, test_byok_connection};
pub use cli::run_cli_turn;
pub use discovery::{
    all_providers, clean_provider_env, command_for_provider, discover_provider,
    probe_all_providers, resolve_executable,
};
pub use readiness::{ReadinessCache, ReadinessKey};
pub use stream_parser::{
    MAX_STREAM_RECORD_BYTES, StreamParseEvent, StreamedAction, StreamingActionParser,
    is_consequential_kind, is_navigation_kind,
};
pub use types::{
    ByokConfig, ChatImage, ModelInfo, ProviderCapabilities, ProviderStatus, ProviderTransport,
    TurnRequest, TurnResponse, capabilities_for,
};

/// Dispatches a planner turn to either a BYOK HTTP endpoint or a local CLI provider.
pub async fn run_turn(
    kind: ProviderKind,
    byok: &ByokConfig,
    req: &TurnRequest,
) -> Result<TurnResponse> {
    match capabilities_for(kind).transport {
        ProviderTransport::ByokHttp => run_byok_turn(kind, byok, req).await,
        _ => run_cli_turn(kind, req).await,
    }
}
