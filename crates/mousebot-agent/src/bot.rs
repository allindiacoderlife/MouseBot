//! Accessibility-snapshot board reader for game UIs (e.g. chess/checkers/grid boards).

use mousebot_uia::{Rect, UiSnapshot};
use serde::{Deserialize, Serialize};

/// A single board square extracted from a [`UiSnapshot`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardCell {
    pub node_id: String,
    pub label: String,
    pub rect: Rect,
}

/// Extracts board square nodes from `snap` matching algebraic square names (e.g. `a1`..`h8`)
/// or `square`/`cell` labels.
#[must_use]
pub fn read_board_cells(snap: &UiSnapshot) -> Vec<BoardCell> {
    snap.nodes
        .iter()
        .filter(|n| !n.rect.is_empty() && is_board_label(&n.name))
        .map(|n| BoardCell {
            node_id: n.id.clone(),
            label: n.name.clone(),
            rect: n.rect,
        })
        .collect()
}

fn is_board_label(name: &str) -> bool {
    let t = name.trim();
    let bytes = t.as_bytes();
    if bytes.len() == 2
        && (b'a'..=b'h').contains(&bytes[0].to_ascii_lowercase())
        && (b'1'..=b'8').contains(&bytes[1])
    {
        return true;
    }
    let lower = t.to_ascii_lowercase();
    lower.contains("square") || lower.contains("cell")
}

#[cfg(test)]
mod tests {
    use super::*;
    use mousebot_uia::UiNode;

    #[test]
    fn reads_algebraic_board_squares() {
        let snap = UiSnapshot {
            nodes: vec![
                UiNode {
                    id: "sq1".into(),
                    name: "e4".into(),
                    rect: Rect {
                        left: 0,
                        top: 0,
                        right: 40,
                        bottom: 40,
                    },
                    ..UiNode::default()
                },
                UiNode {
                    id: "other".into(),
                    name: "New Game".into(),
                    rect: Rect {
                        left: 0,
                        top: 0,
                        right: 80,
                        bottom: 30,
                    },
                    ..UiNode::default()
                },
            ],
            ..UiSnapshot::default()
        };
        let cells = read_board_cells(&snap);
        assert_eq!(cells.len(), 1);
        assert_eq!(cells[0].label, "e4");
    }
}
