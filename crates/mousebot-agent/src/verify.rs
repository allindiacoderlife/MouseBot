//! Workflow & UIA verification predicates.

use mousebot_uia::UiSnapshot;

/// Evaluates whether `expectation` is satisfied in `snap` (checking window title and
/// non-protected node names/values, case-insensitively).
#[must_use]
pub fn verify_expectation(snap: &UiSnapshot, expectation: &str) -> bool {
    let needle = expectation.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return true;
    }
    if snap.window.title.to_ascii_lowercase().contains(&needle) {
        return true;
    }
    snap.nodes.iter().any(|n| {
        !n.is_protected
            && (n.name.to_ascii_lowercase().contains(&needle)
                || n.value
                    .as_deref()
                    .is_some_and(|v| v.to_ascii_lowercase().contains(&needle)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mousebot_uia::{UiNode, WindowInfo};

    #[test]
    fn matches_window_title_and_ignores_protected() {
        let snap = UiSnapshot {
            window: WindowInfo {
                title: "MouseBot Sandbox Target".into(),
                ..WindowInfo::default()
            },
            nodes: vec![UiNode {
                name: "secret".into(),
                is_protected: true,
                ..UiNode::default()
            }],
            ..UiSnapshot::default()
        };
        assert!(verify_expectation(&snap, "sandbox"));
        assert!(!verify_expectation(&snap, "secret"));
    }
}
