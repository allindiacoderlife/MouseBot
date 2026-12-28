//! Actions the MouseBot agent loop can perform.

use serde::{Deserialize, Serialize};

/// A single step the agent may attempt against the backend.
///
/// Serialized as `{"kind": "...", ...}` so plans can travel as ordinary JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Click/tap a control by its visible label or element id.
    Click { target: String },
    /// Type literal text into the focused control.
    Type { text: String },
    /// Press a key combination, e.g. `"enter"` or `"ctrl+a"`.
    Key { combo: String },
    /// Scroll the foreground window by `amount` ticks (positive = down).
    Scroll { amount: i32 },
    /// Open an app, URL, or document.
    Open { target: String },
    /// Confirm a condition that must hold (e.g. `"Save"` visible, `"form submitted"`).
    Verify { expectation: String },
    /// Stop the plan early; the run is considered complete.
    Done,
}

impl Action {
    /// Short single-line label used in traces and logs.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Action::Click { target } => format!("click {target}"),
            Action::Type { text } => format!("type \"{text}\""),
            Action::Key { combo } => format!("key {combo}"),
            Action::Scroll { amount } => format!("scroll {amount:+}"),
            Action::Open { target } => format!("open {target}"),
            Action::Verify { expectation } => format!("verify \"{expectation}\""),
            Action::Done => "done".to_string(),
        }
    }

    /// Consequential actions change state in a way that cannot be undone.
    ///
    /// The safety guard refuses these by default. Typing into a focused
    /// control is deliberately not treated as consequential: the planner is
    /// the component that decides whether a typing step is safe.
    #[must_use]
    pub fn is_consequential(&self) -> bool {
        matches!(self, Action::Open { .. })
    }
}

impl std::fmt::Display for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_serializes_with_kind_tag() {
        let action = Action::Click {
            target: "Submit".into(),
        };
        let json = serde_json::to_string(&action).unwrap();
        assert_eq!(json, r#"{"kind":"click","target":"Submit"}"#);
    }

    #[test]
    fn action_round_trips() {
        let cases = [
            Action::Click {
                target: "Save".into(),
            },
            Action::Type {
                text: "hello".into(),
            },
            Action::Key {
                combo: "ctrl+s".into(),
            },
            Action::Scroll { amount: -3 },
            Action::Open {
                target: "notepad".into(),
            },
            Action::Verify {
                expectation: "Done".into(),
            },
            Action::Done,
        ];
        for action in cases {
            let json = serde_json::to_string(&action).unwrap();
            let back: Action = serde_json::from_str(&json).unwrap();
            assert_eq!(action, back);
        }
    }

    #[test]
    fn only_open_is_consequential() {
        assert!(Action::Open { target: "x".into() }.is_consequential());
        assert!(!Action::Click { target: "x".into() }.is_consequential());
        assert!(!Action::Type { text: "x".into() }.is_consequential());
        assert!(
            !Action::Key {
                combo: "enter".into()
            }
            .is_consequential()
        );
        assert!(!Action::Scroll { amount: 1 }.is_consequential());
        assert!(
            !Action::Verify {
                expectation: "x".into()
            }
            .is_consequential()
        );
        assert!(!Action::Done.is_consequential());
    }
}
