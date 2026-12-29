//! MouseBot core types and shared plumbing.
//!
//! This crate holds the shared vocabulary of the MouseBot workspace:
//! version metadata, the provider/effort model the agent loop is configured
//! with, a serde-backed `Config`, and the error types used across crates.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Crate version, shared across all MouseBot crates.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Human-readable product name.
pub const PRODUCT_NAME: &str = "MouseBot";

/// Short one-line tagline.
pub const TAGLINE: &str = "Ultra-fast pure-Rust desktop automation agent";

/// Reasoning effort requested from the planner model.
///
/// Kept deliberately small: most desktop control work starts at `Low`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    #[default]
    Low,
    Medium,
    High,
}

impl fmt::Display for Effort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
        };
        f.write_str(label)
    }
}

/// A provider family MouseBot can talk to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKind {
    Codex,
    Claude,
    Antigravity,
    OpenCode,
    Cursor,
    Grok,
    Kiro,
    Pi,
    OpenAiCompatible,
    Anthropic,
    Gemini,
}

impl ProviderKind {
    /// A stable, lowercase label for the provider.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            ProviderKind::Codex => "codex",
            ProviderKind::Claude => "claude",
            ProviderKind::Antigravity => "antigravity",
            ProviderKind::OpenCode => "opencode",
            ProviderKind::Cursor => "cursor",
            ProviderKind::Grok => "grok",
            ProviderKind::Kiro => "kiro",
            ProviderKind::Pi => "pi",
            ProviderKind::OpenAiCompatible => "openai-compatible",
            ProviderKind::Anthropic => "anthropic",
            ProviderKind::Gemini => "gemini",
        }
    }
}

impl fmt::Display for ProviderKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Errors produced while loading, validating, or saving a [`Config`].
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file could not be read.
    #[error("failed to read config file {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    /// The file was readable but did not look like a `Config`.
    #[error("invalid config: {0}")]
    Parse(#[from] serde_json::Error),
    /// The file could not be written.
    #[error("failed to write config file {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    /// The config is structurally valid but semantically unusable.
    #[error("invalid config: {0}")]
    Invalid(String),
}

/// MouseBot configuration.
///
/// Loaded from a JSON file. Missing fields fall back to [`Config::default`]
/// values so older config files keep loading as new fields are added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Which provider family this config targets.
    pub provider: ProviderKind,
    /// Model identifier inside that provider.
    pub model: String,
    /// Reasoning effort passed to the provider.
    pub effort: Effort,
    /// Hard cap on executed steps before the run is refused.
    pub max_steps: u32,
    /// Do not touch a real desktop; talk to the sandbox backend instead.
    pub headless: bool,
    /// Keep the fail-fast safety guard enabled (default).
    pub safety_guard_on: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            provider: ProviderKind::Codex,
            model: String::new(),
            effort: Effort::Low,
            max_steps: 24,
            headless: false,
            safety_guard_on: true,
        }
    }
}

impl Config {
    /// Parse a [`Config`] from a JSON string.
    pub fn parse_str(text: &str) -> Result<Self, ConfigError> {
        serde_json::from_str(text).map_err(ConfigError::Parse)
    }

    /// Pretty-printed JSON form of this config.
    pub fn to_json(&self) -> Result<String, ConfigError> {
        serde_json::to_string_pretty(self).map_err(ConfigError::Parse)
    }

    /// Load a config from a JSON file.
    pub fn from_file(path: &Path) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
            path: path.to_path_buf(),
            source,
        })?;
        Self::parse_str(&text)
    }

    /// Save this config to a JSON file, creating missing parent directories.
    pub fn save_to(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|source| ConfigError::Write {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let text = self.to_json()?;
        std::fs::write(path, text).map_err(|source| ConfigError::Write {
            path: path.to_path_buf(),
            source,
        })
    }

    /// Validate that the config is usable to start a run.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.model.trim().is_empty() {
            return Err(ConfigError::Invalid("model is required".into()));
        }
        if self.max_steps == 0 {
            return Err(ConfigError::Invalid("max_steps must be at least 1".into()));
        }
        Ok(())
    }
}

impl std::str::FromStr for Config {
    type Err = ConfigError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse_str(text)
    }
}

/// Initialize tracing for the whole MouseBot workspace.
/// Safe to call more than once; subsequent calls are ignored.
pub fn init_tracing() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "mousebot=info".into()),
        )
        .try_init();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn version_is_not_empty() {
        assert!(!VERSION.is_empty());
    }

    #[test]
    fn tagline_mentions_rust() {
        assert!(TAGLINE.to_lowercase().contains("rust"));
    }

    #[test]
    fn default_config_has_sensible_values() {
        let cfg = Config::default();
        assert_eq!(cfg.effort, Effort::Low);
        assert_eq!(cfg.max_steps, 24);
        assert!(cfg.safety_guard_on);
        assert!(!cfg.headless);
        assert!(cfg.model.is_empty());
    }

    #[test]
    fn config_round_trips_through_json() {
        let cfg = Config {
            provider: ProviderKind::Antigravity,
            model: "gemini-helium".into(),
            effort: Effort::High,
            max_steps: 30,
            headless: true,
            safety_guard_on: false,
        };
        let text = cfg.to_json().expect("serialize");
        let back = Config::parse_str(&text).expect("deserialize");
        assert_eq!(cfg, back);
    }

    #[test]
    fn config_missing_fields_fall_back_to_defaults() {
        let text = r#"{"model": "gpt-6-luna"}"#;
        let cfg = Config::parse_str(text).expect("parse");
        assert_eq!(cfg.model, "gpt-6-luna");
        assert_eq!(cfg.provider, ProviderKind::Codex);
        assert_eq!(cfg.effort, Effort::Low);
        assert_eq!(cfg.max_steps, 24);
    }

    #[test]
    fn config_rejects_invalid_json() {
        let err = Config::parse_str("{ not json").unwrap_err();
        assert!(err.to_string().contains("invalid config"));
    }

    #[test]
    fn config_save_and_load_round_trip() {
        let unique = std::env::temp_dir().join(format!(
            "mousebot-config-test-{}-{}.json",
            std::process::id(),
            "load"
        ));
        let cfg = Config {
            provider: ProviderKind::OpenCode,
            model: "opencode/deepseek-v4.1-flash-free".into(),
            effort: Effort::Low,
            max_steps: 10,
            headless: true,
            safety_guard_on: true,
        };
        cfg.save_to(&unique).expect("save");
        let back = Config::from_file(&unique).expect("load");
        assert_eq!(cfg, back);
        let _ = std::fs::remove_file(&unique);
    }

    #[test]
    fn config_load_reports_missing_file() {
        let missing = PathBuf::from("definitely-does-not-exist/missing.json");
        let err = Config::from_file(&missing).unwrap_err();
        assert!(err.to_string().contains("failed to read config file"));
    }

    #[test]
    fn config_validate_requires_model() {
        let cfg = Config::default();
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn config_validate_requires_max_steps() {
        let cfg = Config {
            model: "some-model".into(),
            max_steps: 0,
            ..Config::default()
        };
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn provider_labels_are_stable() {
        assert_eq!(ProviderKind::OpenAiCompatible.label(), "openai-compatible");
        assert_eq!(ProviderKind::Gemini.label(), "gemini");
        assert_eq!(ProviderKind::Codex.label(), "codex");
    }
}
