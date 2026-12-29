//! Shared types for AI provider discovery, readiness, and inference turns.

use mousebot_core::{Effort, ProviderKind};
use serde::{Deserialize, Serialize};

/// Transport/protocol family used by a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderTransport {
    /// Agent Client Protocol (`agy acp`, `opencode acp`, etc.).
    Acp,
    /// Claude Code `stream-json` subprocess.
    ClaudeStream,
    /// Codex `app-server` JSON-RPC subprocess.
    CodexApp,
    /// Generic CLI subprocess runner.
    Cli,
    /// Direct HTTP BYOK API.
    ByokHttp,
}

/// Capabilities supported by a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderCapabilities {
    pub transport: ProviderTransport,
    pub supports_images: bool,
    pub supports_streaming: bool,
    pub supports_effort: bool,
}

/// Returns static capabilities for a [`ProviderKind`].
#[must_use]
pub fn capabilities_for(kind: ProviderKind) -> ProviderCapabilities {
    match kind {
        ProviderKind::Antigravity | ProviderKind::OpenCode | ProviderKind::Kiro => {
            ProviderCapabilities {
                transport: ProviderTransport::Acp,
                supports_images: true,
                supports_streaming: true,
                supports_effort: true,
            }
        }
        ProviderKind::Claude => ProviderCapabilities {
            transport: ProviderTransport::ClaudeStream,
            supports_images: true,
            supports_streaming: true,
            supports_effort: true,
        },
        ProviderKind::Codex => ProviderCapabilities {
            transport: ProviderTransport::CodexApp,
            supports_images: true,
            supports_streaming: true,
            supports_effort: true,
        },
        ProviderKind::Cursor | ProviderKind::Grok | ProviderKind::Pi => ProviderCapabilities {
            transport: ProviderTransport::Cli,
            supports_images: false,
            supports_streaming: true,
            supports_effort: false,
        },
        ProviderKind::OpenAiCompatible | ProviderKind::Anthropic | ProviderKind::Gemini => {
            ProviderCapabilities {
                transport: ProviderTransport::ByokHttp,
                supports_images: true,
                supports_streaming: false,
                supports_effort: true,
            }
        }
    }
}

/// Model metadata returned by provider discovery.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
}

/// Live availability status for a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderStatus {
    pub kind: ProviderKind,
    pub label: String,
    pub available: bool,
    pub executable: Option<String>,
    pub detail: String,
    pub capabilities: ProviderCapabilities,
}

/// Base64-encoded image attachment for multimodal turns.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatImage {
    pub mime_type: String,
    pub base64_data: String,
}

/// Input to a single planner turn.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnRequest {
    pub model: String,
    pub effort: Effort,
    pub system_prompt: String,
    pub user_prompt: String,
    pub images: Vec<ChatImage>,
}

/// Output from a single planner turn.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnResponse {
    pub text: String,
    pub model: String,
    pub latency_ms: u64,
}

/// Configuration for direct BYOK HTTP providers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ByokConfig {
    pub openai_base_url: String,
    pub openai_api_key: String,
    pub anthropic_base_url: String,
    pub anthropic_api_key: String,
    pub gemini_base_url: String,
    pub gemini_api_key: String,
}

impl Default for ByokConfig {
    fn default() -> Self {
        Self {
            openai_base_url: std::env::var("OPENAI_BASE_URL")
                .unwrap_or_else(|_| "https://api.openai.com/v1".to_string()),
            openai_api_key: std::env::var("OPENAI_API_KEY").unwrap_or_default(),
            anthropic_base_url: std::env::var("ANTHROPIC_BASE_URL")
                .unwrap_or_else(|_| "https://api.anthropic.com".to_string()),
            anthropic_api_key: std::env::var("ANTHROPIC_API_KEY").unwrap_or_default(),
            gemini_base_url: std::env::var("GEMINI_BASE_URL")
                .unwrap_or_else(|_| "https://generativelanguage.googleapis.com/v1beta".to_string()),
            gemini_api_key: std::env::var("GEMINI_API_KEY")
                .or_else(|_| std::env::var("GOOGLE_API_KEY"))
                .unwrap_or_default(),
        }
    }
}
