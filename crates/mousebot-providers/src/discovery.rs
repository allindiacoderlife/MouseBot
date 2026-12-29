//! Provider CLI discovery, PATH resolution, and sanitized environment setup.

use crate::types::{ByokConfig, ProviderStatus, capabilities_for};
use mousebot_core::ProviderKind;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Returns all supported [`ProviderKind`] variants in display order.
#[must_use]
pub fn all_providers() -> &'static [ProviderKind] {
    &[
        ProviderKind::Antigravity,
        ProviderKind::Codex,
        ProviderKind::Claude,
        ProviderKind::Cursor,
        ProviderKind::OpenCode,
        ProviderKind::Grok,
        ProviderKind::Kiro,
        ProviderKind::Pi,
        ProviderKind::OpenAiCompatible,
        ProviderKind::Anthropic,
        ProviderKind::Gemini,
    ]
}

/// Returns the CLI executable name (or `"http"` for BYOK HTTP providers).
#[must_use]
pub fn command_for_provider(kind: ProviderKind) -> &'static str {
    match kind {
        ProviderKind::Antigravity => "agy",
        ProviderKind::Codex => "codex",
        ProviderKind::Claude => "claude",
        ProviderKind::Cursor => "cursor-agent",
        ProviderKind::OpenCode => "opencode",
        ProviderKind::Grok => "grok",
        ProviderKind::Kiro => "kiro-cli",
        ProviderKind::Pi => "pi",
        ProviderKind::OpenAiCompatible | ProviderKind::Anthropic | ProviderKind::Gemini => "http",
    }
}

/// Returns a clean environment map for spawning provider CLIs without leaking
/// parent session/SSH/Electron variables.
#[must_use]
pub fn clean_provider_env() -> HashMap<String, String> {
    let mut env: HashMap<String, String> = std::env::vars()
        .filter(|(k, _)| {
            let u = k.to_ascii_uppercase();
            !(u == "GEMINI_HOME"
                || u.starts_with("AGY_ACP_")
                || u.starts_with("AGY_CLI_FORCE")
                || u.starts_with("ANTIGRAVITY_")
                || u == "SSH_CONNECTION"
                || u == "BROWSER"
                || u == "ELECTRON_RUN_AS_NODE")
        })
        .collect();
    env.insert("NO_COLOR".into(), "1".into());
    env.insert("AGY_CLI_DISABLE_AUTO_UPDATE".into(), "true".into());
    env.remove("OPENCODE_CONFIG_CONTENT");
    env
}

/// Resolves an executable name on `PATH` (handling Windows `.exe`/`.cmd`/`.bat` extensions).
#[must_use]
pub fn resolve_executable(cmd: &str) -> Option<PathBuf> {
    let p = Path::new(cmd);
    if p.is_absolute() && p.is_file() {
        return Some(p.to_path_buf());
    }
    let path_var = std::env::var_os("PATH")?;
    let exts: &[&str] = if cfg!(windows) {
        &["", ".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };

    for dir in std::env::split_paths(&path_var) {
        for ext in exts {
            let candidate = dir.join(format!("{cmd}{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Probes a single provider for local CLI presence or BYOK API key configuration.
#[must_use]
pub fn discover_provider(kind: ProviderKind, byok: &ByokConfig) -> ProviderStatus {
    let capabilities = capabilities_for(kind);
    let label = kind.label().to_string();

    match kind {
        ProviderKind::OpenAiCompatible => {
            let configured = !byok.openai_api_key.trim().is_empty();
            ProviderStatus {
                kind,
                label,
                available: configured,
                executable: None,
                detail: if configured {
                    format!("BYOK configured ({})", byok.openai_base_url)
                } else {
                    "OPENAI_API_KEY not set".to_string()
                },
                capabilities,
            }
        }
        ProviderKind::Anthropic => {
            let configured = !byok.anthropic_api_key.trim().is_empty();
            ProviderStatus {
                kind,
                label,
                available: configured,
                executable: None,
                detail: if configured {
                    format!("BYOK configured ({})", byok.anthropic_base_url)
                } else {
                    "ANTHROPIC_API_KEY not set".to_string()
                },
                capabilities,
            }
        }
        ProviderKind::Gemini => {
            let configured = !byok.gemini_api_key.trim().is_empty();
            ProviderStatus {
                kind,
                label,
                available: configured,
                executable: None,
                detail: if configured {
                    format!("BYOK configured ({})", byok.gemini_base_url)
                } else {
                    "GEMINI_API_KEY not set".to_string()
                },
                capabilities,
            }
        }
        _ => {
            let cmd = command_for_provider(kind);
            if let Some(path) = resolve_executable(cmd) {
                ProviderStatus {
                    kind,
                    label,
                    available: true,
                    executable: Some(path.display().to_string()),
                    detail: format!("found `{cmd}`"),
                    capabilities,
                }
            } else {
                ProviderStatus {
                    kind,
                    label,
                    available: false,
                    executable: None,
                    detail: format!("`{cmd}` not found on PATH"),
                    capabilities,
                }
            }
        }
    }
}

/// Probes all supported providers and returns their status.
#[must_use]
pub fn probe_all_providers(byok: &ByokConfig) -> Vec<ProviderStatus> {
    all_providers()
        .iter()
        .map(|&kind| discover_provider(kind, byok))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_names_are_non_empty() {
        for &kind in all_providers() {
            assert!(!command_for_provider(kind).is_empty());
        }
    }

    #[test]
    fn clean_env_strips_antigravity_and_ssh_vars() {
        let env = clean_provider_env();
        assert_eq!(env.get("NO_COLOR").map(String::as_str), Some("1"));
        assert!(!env.contains_key("SSH_CONNECTION"));
        assert!(!env.contains_key("OPENCODE_CONFIG_CONTENT"));
    }

    #[test]
    fn probe_all_returns_all_eleven_providers() {
        let statuses = probe_all_providers(&ByokConfig::default());
        assert_eq!(statuses.len(), 11);
    }
}
