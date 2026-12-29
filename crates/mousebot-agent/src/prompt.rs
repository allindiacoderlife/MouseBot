//! System prompt and UIA snapshot formatting for planner models.

use crate::model_profile::ModelPromptProfile;
use mousebot_uia::UiSnapshot;

/// Shared cache-friendly base system prompt for MouseBot planner models.
pub const BASE_SYSTEM_PROMPT: &str = "\
You are MouseBot, an ultra-fast desktop automation agent.
Respond with a JSON array of actions (or {\"actions\": [...]}) using only:
- {\"kind\": \"click\", \"target\": \"<id or label or x,y>\"}
- {\"kind\": \"type\", \"text\": \"<literal text>\"}
- {\"kind\": \"key\", \"combo\": \"<enter|tab|ctrl+s|...>\"}
- {\"kind\": \"scroll\", \"amount\": <int>}
- {\"kind\": \"open\", \"target\": \"<app or url>\"}
- {\"kind\": \"verify\", \"expectation\": \"<visible text>\"}
- {\"kind\": \"done\"}
Never guess credentials or interact with [PROTECTED] fields.";

/// Builds the full system prompt for a given [`ModelPromptProfile`].
#[must_use]
pub fn system_prompt(profile: &ModelPromptProfile) -> String {
    profile.build_system_prompt(BASE_SYSTEM_PROMPT)
}

/// Formats a [`UiSnapshot`] into a compact, token-efficient prompt block.
#[must_use]
pub fn format_snapshot_for_prompt(snap: &UiSnapshot, max_nodes: usize) -> String {
    let mut out = format!(
        "WINDOW: \"{}\" ({}) [{}x{}]\n",
        snap.window.title,
        snap.window.process_name,
        snap.window.rect.width(),
        snap.window.rect.height()
    );
    for node in snap.nodes.iter().take(max_nodes) {
        let (cx, cy) = node.rect.center();
        let name = if node.is_protected {
            "[PROTECTED]".to_string()
        } else {
            node.name.clone()
        };
        let layer_tag = node
            .layer
            .map(|l| format!(" [LAYER:{}]", l.tag()))
            .unwrap_or_default();
        out.push_str(&format!(
            "- [{}] {} \"{}\" @ ({},{}){}\n",
            node.id, node.role, name, cx, cy, layer_tag
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mousebot_uia::{Rect, UiNode, WindowInfo};

    #[test]
    fn masks_protected_nodes_in_prompt() {
        let snap = UiSnapshot {
            window: WindowInfo {
                title: "Login".into(),
                process_name: "app.exe".into(),
                ..WindowInfo::default()
            },
            nodes: vec![UiNode {
                id: "pw1".into(),
                role: "edit".into(),
                name: "super-secret".into(),
                is_protected: true,
                rect: Rect {
                    left: 0,
                    top: 0,
                    right: 100,
                    bottom: 20,
                },
                ..UiNode::default()
            }],
            ..UiSnapshot::default()
        };
        let text = format_snapshot_for_prompt(&snap, 50);
        assert!(text.contains("[PROTECTED]"));
        assert!(!text.contains("super-secret"));
    }
}
