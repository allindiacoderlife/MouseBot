//! Dive Lens resolver: maps Point/Circle/Box/Arrow gestures to UIA nodes and prompt context.

use mousebot_uia::{Rect, UiNode, UiSnapshot};
use serde::{Deserialize, Serialize};

/// Interaction mode for a Lens gesture (a gesture alone never grants authorization).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LensMode {
    ShowMe,
    AssistMe,
    DoIt,
}

/// Screen gesture drawn by the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LensGesture {
    Point { x: i32, y: i32 },
    Box { rect: Rect },
    Circle { center: (i32, i32), radius: i32 },
    Arrow { from: (i32, i32), to: (i32, i32) },
}

impl LensGesture {
    /// Bounding [`Rect`] enclosing the gesture.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        match *self {
            LensGesture::Point { x, y } => Rect {
                left: x - 16,
                top: y - 16,
                right: x + 16,
                bottom: y + 16,
            },
            LensGesture::Box { rect } => rect,
            LensGesture::Circle {
                center: (cx, cy),
                radius,
            } => Rect {
                left: cx - radius,
                top: cy - radius,
                right: cx + radius,
                bottom: cy + radius,
            },
            LensGesture::Arrow { from, to } => Rect {
                left: from.0.min(to.0),
                top: from.1.min(to.1),
                right: from.0.max(to.0),
                bottom: from.1.max(to.1),
            },
        }
    }
}

/// Resolved UIA nodes and prompt context for a Lens gesture.
#[derive(Debug, Clone)]
pub struct ResolvedLensContext {
    pub mode: LensMode,
    pub bounds: Rect,
    pub matched_nodes: Vec<UiNode>,
    pub prompt_block: String,
}

/// Resolves a [`LensGesture`] against `snap` and formats a prompt block.
#[must_use]
pub fn resolve_lens_context(
    snap: &UiSnapshot,
    gesture: &LensGesture,
    mode: LensMode,
) -> ResolvedLensContext {
    let bounds = gesture.bounds();
    let matched_nodes: Vec<UiNode> = snap
        .nodes
        .iter()
        .filter(|n| !n.is_protected && n.rect.intersects(&bounds))
        .take(12)
        .cloned()
        .collect();

    let mut prompt_block = format!(
        "LENS_MODE: {:?}\nLENS_BOUNDS: ({},{})..({},{})\nMATCHED_CONTROLS ({}):\n",
        mode,
        bounds.left,
        bounds.top,
        bounds.right,
        bounds.bottom,
        matched_nodes.len()
    );
    for n in &matched_nodes {
        prompt_block.push_str(&format!("- [{}] {} \"{}\"\n", n.id, n.role, n.name));
    }

    ResolvedLensContext {
        mode,
        bounds,
        matched_nodes,
        prompt_block,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_nodes_intersecting_lens_box() {
        let snap = UiSnapshot {
            nodes: vec![UiNode {
                id: "btn1".into(),
                role: "btn".into(),
                name: "Apply".into(),
                rect: Rect {
                    left: 50,
                    top: 50,
                    right: 120,
                    bottom: 80,
                },
                ..UiNode::default()
            }],
            ..UiSnapshot::default()
        };
        let gesture = LensGesture::Point { x: 60, y: 60 };
        let ctx = resolve_lens_context(&snap, &gesture, LensMode::DoIt);
        assert_eq!(ctx.matched_nodes.len(), 1);
        assert!(ctx.prompt_block.contains("Apply"));
    }
}
