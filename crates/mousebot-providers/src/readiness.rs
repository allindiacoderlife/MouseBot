//! Scoped readiness cache bound to provider, endpoint/credentials fingerprint,
//! model, reasoning effort, and connection generation.

use crate::types::ByokConfig;
use mousebot_core::{Effort, ProviderKind};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Scoped readiness identity.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReadinessKey {
    pub provider: ProviderKind,
    pub endpoint_fingerprint: u64,
    pub model: String,
    pub effort: Effort,
    pub connection_generation: u64,
}

impl ReadinessKey {
    /// Builds a [`ReadinessKey`] using a non-reversible fingerprint of credentials/URLs.
    #[must_use]
    pub fn build(
        provider: ProviderKind,
        byok: &ByokConfig,
        model: &str,
        effort: Effort,
        connection_generation: u64,
    ) -> Self {
        Self {
            endpoint_fingerprint: endpoint_fingerprint(provider, byok),
            provider,
            model: model.trim().to_string(),
            effort,
            connection_generation,
        }
    }
}

fn endpoint_fingerprint(kind: ProviderKind, byok: &ByokConfig) -> u64 {
    let mut h = DefaultHasher::new();
    kind.label().hash(&mut h);
    match kind {
        ProviderKind::OpenAiCompatible => {
            byok.openai_base_url.trim().hash(&mut h);
            byok.openai_api_key.trim().hash(&mut h);
        }
        ProviderKind::Anthropic => {
            byok.anthropic_base_url.trim().hash(&mut h);
            byok.anthropic_api_key.trim().hash(&mut h);
        }
        ProviderKind::Gemini => {
            byok.gemini_base_url.trim().hash(&mut h);
            byok.gemini_api_key.trim().hash(&mut h);
        }
        _ => {}
    }
    h.finish()
}

#[derive(Debug, Clone)]
struct ReadyEntry {
    verified_at: Instant,
    latency_ms: u64,
}

/// Short-TTL readiness cache for verified provider+model connections.
pub struct ReadinessCache {
    ttl: Duration,
    entries: Mutex<HashMap<ReadinessKey, ReadyEntry>>,
}

impl Default for ReadinessCache {
    fn default() -> Self {
        Self::new(Duration::from_secs(45))
    }
}

impl ReadinessCache {
    /// Creates a cache with the given entry TTL.
    #[must_use]
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            entries: Mutex::new(HashMap::new()),
        }
    }

    /// Returns cached latency in milliseconds if the key is still within TTL.
    #[must_use]
    pub fn get_fresh(&self, key: &ReadinessKey) -> Option<u64> {
        let mut map = self.entries.lock().unwrap();
        if let Some(entry) = map.get(key) {
            if entry.verified_at.elapsed() <= self.ttl {
                return Some(entry.latency_ms);
            }
            map.remove(key);
        }
        None
    }

    /// Marks `key` as ready with the observed probe latency.
    pub fn mark_ready(&self, key: ReadinessKey, latency_ms: u64) {
        self.entries.lock().unwrap().insert(
            key,
            ReadyEntry {
                verified_at: Instant::now(),
                latency_ms,
            },
        );
    }

    /// Invalidates a single key immediately (e.g. on auth/quota failure).
    pub fn invalidate(&self, key: &ReadinessKey) {
        self.entries.lock().unwrap().remove(key);
    }

    /// Clears all cached readiness entries.
    pub fn clear(&self) {
        self.entries.lock().unwrap().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_changes_when_api_key_changes() {
        let mut byok = ByokConfig::default();
        byok.openai_api_key = "sk-one".into();
        let k1 = ReadinessKey::build(
            ProviderKind::OpenAiCompatible,
            &byok,
            "gpt-4o-mini",
            Effort::Low,
            1,
        );
        byok.openai_api_key = "sk-two".into();
        let k2 = ReadinessKey::build(
            ProviderKind::OpenAiCompatible,
            &byok,
            "gpt-4o-mini",
            Effort::Low,
            1,
        );
        assert_ne!(k1, k2);
    }

    #[test]
    fn cache_returns_fresh_entry_until_invalidated() {
        let cache = ReadinessCache::new(Duration::from_secs(10));
        let key = ReadinessKey::build(
            ProviderKind::Codex,
            &ByokConfig::default(),
            "codex",
            Effort::Low,
            1,
        );
        assert_eq!(cache.get_fresh(&key), None);
        cache.mark_ready(key.clone(), 42);
        assert_eq!(cache.get_fresh(&key), Some(42));
        cache.invalidate(&key);
        assert_eq!(cache.get_fresh(&key), None);
    }
}
