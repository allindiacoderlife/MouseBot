//! Concurrent session preparation (UIA snapshot + provider readiness probe).

use anyhow::Result;
use mousebot_core::ProviderKind;
use mousebot_providers::{ByokConfig, ProviderStatus, discover_provider};
use mousebot_uia::{UiSnapshot, UiaEngine};

/// Snapshot and provider status gathered concurrently before a planner turn.
#[derive(Debug, Clone)]
pub struct PreparedSession {
    pub snapshot: UiSnapshot,
    pub provider_status: ProviderStatus,
}

/// Concurrently captures a foreground UIA snapshot and checks local provider availability.
pub async fn prepare_session(
    uia: &UiaEngine,
    provider: ProviderKind,
    byok: &ByokConfig,
    max_nodes: usize,
) -> Result<PreparedSession> {
    let byok_owned = byok.clone();
    let (snap_res, status) = tokio::join!(
        uia.snapshot_foreground(max_nodes),
        tokio::task::spawn_blocking(move || discover_provider(provider, &byok_owned))
    );
    let snapshot = snap_res?;
    let provider_status = status?;
    Ok(PreparedSession {
        snapshot,
        provider_status,
    })
}
