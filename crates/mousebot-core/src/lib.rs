//! MouseBot core types and shared plumbing.
//!
//! This crate is intentionally minimal for now. It is being filled in crate by
//! crate as the MouseBot project is rebuilt from the BUADive reference.

/// Crate version, shared across all MouseBot crates.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Human-readable product name.
pub const PRODUCT_NAME: &str = "MouseBot";

/// Short one-line tagline.
pub const TAGLINE: &str = "Ultra-fast pure-Rust desktop automation agent";

/// Sentinel for modules that are not yet implemented.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stub {
    /// Placeholder payload.
    pub note: &'static str,
}

impl Default for Stub {
    fn default() -> Self {
        Self {
            note: "not implemented yet",
        }
    }
}

/// Build a fresh [`Stub`] for the not-yet-implemented modules.
#[must_use]
pub fn stub() -> Stub {
    Stub::default()
}

/// Crate-level smoke test.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_not_empty() {
        assert!(!VERSION.is_empty());
    }

    #[test]
    fn tagline_mentions_rust() {
        assert!(TAGLINE.to_lowercase().contains("rust"));
    }
}
