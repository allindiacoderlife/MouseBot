//! Execution guards for cheap/low-reasoning models.
//!
//! Validates lightweight per-step assertions (`expect_text`, `expect_focus`,
//! `expect_window`, `expect_dialog_gone`) right after a step so multi-step
//! plans halt immediately on unexpected UI state.

use crate::verify::verify_expectation;
use mousebot_uia::{UiLayer, UiSnapshot};
use serde::{Deserialize, Serialize};

/// Lightweight per-step post-condition assertions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepExpectation {
    pub expect_text: Option<String>,
    pub expect_focus: Option<String>,
    pub expect_window: Option<String>,
    pub expect_dialog_gone: bool,
}

impl StepExpectation {
    /// Returns `true` when no assertions are configured.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.expect_text.is_none()
            && self.expect_focus.is_none()
            && self.expect_window.is_none()
            && !self.expect_dialog_gone
    }
}

/// Result of checking a [`StepExpectation`] against a post-step [`UiSnapshot`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanStepVerdict {
    Continue,
    Halt { reason: String },
}

/// Evaluates `expectation` against `snap`.
#[must_use]
pub fn check_step_expectation(expectation: &StepExpectation, snap: &UiSnapshot) -> PlanStepVerdict {
    if let Some(ref win) = expectation.expect_window {
        let w_lower = win.trim().to_ascii_lowercase();
        if !w_lower.is_empty() && !snap.window.title.to_ascii_lowercase().contains(&w_lower) {
            return PlanStepVerdict::Halt {
                reason: format!(
                    "expected window containing '{win}', got '{}'",
                    snap.window.title
                ),
            };
        }
    }

    if let Some(ref text) = expectation.expect_text
        && !verify_expectation(snap, text)
    {
        return PlanStepVerdict::Halt {
            reason: format!("expected text '{text}' not found in UI"),
        };
    }

    if let Some(ref focus) = expectation.expect_focus {
        let f_lower = focus.trim().to_ascii_lowercase();
        let matched = snap.nodes.iter().any(|n| {
            n.has_focus && !n.is_protected && n.name.to_ascii_lowercase().contains(&f_lower)
        });
        if !matched {
            return PlanStepVerdict::Halt {
                reason: format!("expected focused control '{focus}'"),
            };
        }
    }

    if expectation.expect_dialog_gone
        && snap
            .nodes
            .iter()
            .any(|n| matches!(n.layer, Some(UiLayer::Dialog | UiLayer::Sheet)))
    {
        return PlanStepVerdict::Halt {
            reason: "expected dialog/sheet to close, but it is still open".to_string(),
        };
    }

    PlanStepVerdict::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use mousebot_uia::{UiNode, WindowInfo};

    #[test]
    fn halts_when_window_or_dialog_expectation_fails() {
        let snap = UiSnapshot {
            window: WindowInfo {
                title: "Notepad".into(),
                ..WindowInfo::default()
            },
            nodes: vec![UiNode {
                layer: Some(UiLayer::Dialog),
                ..UiNode::default()
            }],
            ..UiSnapshot::default()
        };

        let exp = StepExpectation {
            expect_window: Some("Calculator".into()),
            ..StepExpectation::default()
        };
        assert!(matches!(
            check_step_expectation(&exp, &snap),
            PlanStepVerdict::Halt { .. }
        ));

        let exp2 = StepExpectation {
            expect_dialog_gone: true,
            ..StepExpectation::default()
        };
        assert!(matches!(
            check_step_expectation(&exp2, &snap),
            PlanStepVerdict::Halt { .. }
        ));
    }
}
