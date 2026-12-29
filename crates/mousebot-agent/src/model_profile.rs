//! Cache-safe per-model prompt profiles.
//!
//! Keeps the shared system prompt prefix byte-for-byte identical across turns so
//! provider prompt caches stay hot, while appending a concise family addendum.

use mousebot_core::{Effort, ProviderKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelFamily {
    GptLunaLow,
    GeminiHeliumLow,
    ClaudeHaiku,
    LocalVlm,
    Standard,
}

/// Prompt profile tailored to a model family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelPromptProfile {
    pub family: ModelFamily,
    pub label: &'static str,
    pub prefer_set_of_mark: bool,
    pub addendum: &'static str,
}

impl ModelPromptProfile {
    /// Selects a prompt profile for the configured provider, model, and effort.
    #[must_use]
    pub fn for_model(provider: ProviderKind, model: &str, effort: Effort) -> Self {
        let m = model.trim().to_ascii_lowercase();
        let is_low = effort == Effort::Low;

        if m.contains("luna")
            || (matches!(
                provider,
                ProviderKind::Codex | ProviderKind::OpenAiCompatible
            ) && is_low
                && (m.contains("mini") || m.contains("nano") || m.contains("gpt-6")))
        {
            return Self {
                family: ModelFamily::GptLunaLow,
                label: "GPT Luna Low",
                prefer_set_of_mark: true,
                addendum: "\n[PROFILE: GPT LUNA LOW]\n- Emit compact JSON action arrays.\n- Prefer exact UIA IDs or coordinates over guessing.",
            };
        }

        if m.contains("helium")
            || (matches!(provider, ProviderKind::Antigravity | ProviderKind::Gemini)
                && is_low
                && m.contains("flash"))
        {
            return Self {
                family: ModelFamily::GeminiHeliumLow,
                label: "Gemini Helium Low",
                prefer_set_of_mark: true,
                addendum: "\n[PROFILE: GEMINI HELIUM LOW]\n- Output strictly valid JSON actions without commentary.\n- Inspect dialog/menu layers before underlying controls.",
            };
        }

        if m.contains("haiku")
            || (matches!(provider, ProviderKind::Claude | ProviderKind::Anthropic) && is_low)
        {
            return Self {
                family: ModelFamily::ClaudeHaiku,
                label: "Claude Haiku / Low",
                prefer_set_of_mark: true,
                addendum: "\n[PROFILE: CLAUDE HAIKU]\n- Keep plans crisp and rely on live UIA IDs.\n- Stop and report if a control is missing or protected.",
            };
        }

        if m.contains("qwen") || m.contains("llava") || m.contains("ollama") || m.contains("local")
        {
            return Self {
                family: ModelFamily::LocalVlm,
                label: "Local VLM",
                prefer_set_of_mark: true,
                addendum: "\n[PROFILE: LOCAL VLM]\n- Emit one short JSON action object only.",
            };
        }

        Self {
            family: ModelFamily::Standard,
            label: "Standard",
            prefer_set_of_mark: false,
            addendum: "",
        }
    }

    /// Appends the model-specific addendum after `base_prompt` to preserve prefix caches.
    #[must_use]
    pub fn build_system_prompt(&self, base_prompt: &str) -> String {
        if self.addendum.is_empty() {
            base_prompt.to_string()
        } else {
            format!("{base_prompt}{}", self.addendum)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_expected_profiles() {
        let p1 = ModelPromptProfile::for_model(
            ProviderKind::Antigravity,
            "gemini-helium-low",
            Effort::Low,
        );
        assert_eq!(p1.family, ModelFamily::GeminiHeliumLow);
        assert!(p1.build_system_prompt("BASE").starts_with("BASE"));

        let p2 = ModelPromptProfile::for_model(ProviderKind::Claude, "claude-haiku", Effort::Low);
        assert_eq!(p2.family, ModelFamily::ClaudeHaiku);
    }
}
