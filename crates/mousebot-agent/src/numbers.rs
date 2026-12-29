//! Zero-LLM "Show numbers" / "Click number N" voice & command overlay mapper.

use mousebot_uia::{Rect, UiSnapshot};
use serde::{Deserialize, Serialize};

/// A numbered interactive UI element.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NumberedItem {
    pub number: usize,
    pub node_id: String,
    pub name: String,
    pub role: String,
    pub rect: Rect,
}

/// 1-indexed map of interactive UIA controls for instant number-based selection.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NumberOverlayMap {
    pub items: Vec<NumberedItem>,
}

impl NumberOverlayMap {
    /// Builds a [`NumberOverlayMap`] from interactive, visible, non-protected nodes in `snap`.
    #[must_use]
    pub fn from_snapshot(snap: &UiSnapshot, max_items: usize) -> Self {
        let items = snap
            .nodes
            .iter()
            .filter(|n| !n.is_protected && !n.rect.is_empty() && n.is_interactive())
            .take(max_items)
            .enumerate()
            .map(|(i, n)| NumberedItem {
                number: i + 1,
                node_id: n.id.clone(),
                name: n.name.clone(),
                role: n.role.clone(),
                rect: n.rect,
            })
            .collect();
        Self { items }
    }

    /// Resolves a 1-based badge number to its [`NumberedItem`].
    #[must_use]
    pub fn get(&self, number: usize) -> Option<&NumberedItem> {
        if number == 0 {
            return None;
        }
        self.items.get(number - 1)
    }

    /// Parses voice/text commands like `"click number 3"` or `"7"` into a 1-based badge number.
    #[must_use]
    pub fn parse_number_command(cmd: &str) -> Option<usize> {
        let lower = cmd.trim().to_ascii_lowercase();
        let num_str = lower
            .strip_prefix("click number ")
            .or_else(|| lower.strip_prefix("tap number "))
            .or_else(|| lower.strip_prefix("number "))
            .or_else(|| lower.strip_prefix('#'))
            .unwrap_or(&lower)
            .trim();
        let n = num_str.parse::<usize>().ok()?;
        (n > 0).then_some(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mousebot_uia::{UiAction, UiNode};

    #[test]
    fn maps_and_parses_number_commands() {
        let snap = UiSnapshot {
            nodes: vec![UiNode {
                id: "n1".into(),
                role: "btn".into(),
                name: "OK".into(),
                rect: Rect {
                    left: 0,
                    top: 0,
                    right: 50,
                    bottom: 20,
                },
                actions: vec![UiAction::Invoke],
                ..UiNode::default()
            }],
            ..UiSnapshot::default()
        };
        let map = NumberOverlayMap::from_snapshot(&snap, 50);
        assert_eq!(map.get(1).unwrap().node_id, "n1");
        assert!(map.get(0).is_none());
        assert_eq!(
            NumberOverlayMap::parse_number_command("click number 1"),
            Some(1)
        );
        assert_eq!(NumberOverlayMap::parse_number_command("#4"), Some(4));
        assert_eq!(NumberOverlayMap::parse_number_command("hello"), None);
    }
}
