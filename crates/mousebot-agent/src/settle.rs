//! Adaptive change-driven settle detector.
//!
//! Replaces static post-action sleeps with meaningful UIA delta checks that ignore
//! periodic ticking clocks and playback timestamps.

use mousebot_uia::{UiNode, UiSnapshot};

/// Returns `true` when `s` is purely a ticking clock or media timestamp
/// (e.g. `12:34`, `12:34:56`, `1:05 PM`, `04:19 / 12:00`).
#[must_use]
pub fn is_clock_like_text(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() || t.len() > 24 {
        return false;
    }
    let stripped = t
        .to_ascii_lowercase()
        .replace("am", "")
        .replace("pm", "")
        .replace(['/', '-'], " ");
    let parts: Vec<&str> = stripped.split_whitespace().collect();
    if parts.is_empty() {
        return false;
    }
    let mut saw_colon = false;
    for part in parts {
        if !part.contains(':') {
            return false;
        }
        saw_colon = true;
        let segs: Vec<&str> = part.split(':').collect();
        if !(2..=3).contains(&segs.len()) {
            return false;
        }
        if segs
            .iter()
            .any(|seg| seg.is_empty() || seg.len() > 2 || !seg.chars().all(|c| c.is_ascii_digit()))
        {
            return false;
        }
    }
    saw_colon
}

fn node_signature(n: &UiNode) -> Option<String> {
    let val = if n.is_protected {
        "[P]"
    } else {
        n.value.as_deref().unwrap_or("")
    };
    if !n.is_interactive()
        && is_clock_like_text(&n.name)
        && (val.is_empty() || is_clock_like_text(val))
    {
        return None;
    }
    let filtered_val = if is_clock_like_text(val) { "" } else { val };
    Some(format!(
        "{}|{}|{}|{}|{}",
        n.role,
        n.name.trim(),
        filtered_val.trim(),
        n.state.as_deref().unwrap_or(""),
        n.has_focus as u8
    ))
}

/// Returns `true` when `curr` differs meaningfully from `prev` (ignoring pure ticking clocks).
#[must_use]
pub fn has_meaningful_ui_change(prev: &UiSnapshot, curr: &UiSnapshot) -> bool {
    if prev.window.hwnd != curr.window.hwnd || prev.window.title != curr.window.title {
        return true;
    }
    let prev_sigs: Vec<String> = prev.nodes.iter().filter_map(node_signature).collect();
    let curr_sigs: Vec<String> = curr.nodes.iter().filter_map(node_signature).collect();
    prev_sigs != curr_sigs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_like_text_matches_timestamps() {
        assert!(is_clock_like_text("12:34"));
        assert!(is_clock_like_text("1:05 PM"));
        assert!(is_clock_like_text("04:19 / 12:00"));
        assert!(!is_clock_like_text("Submit"));
        assert!(!is_clock_like_text("12:34 messages"));
    }

    #[test]
    fn ignores_ticking_clock_changes() {
        let mut prev = UiSnapshot::default();
        prev.nodes.push(UiNode {
            role: "text".into(),
            name: "12:34:01".into(),
            ..UiNode::default()
        });
        let mut curr = prev.clone();
        curr.nodes[0].name = "12:34:02".into();
        assert!(!has_meaningful_ui_change(&prev, &curr));

        curr.nodes.push(UiNode {
            role: "btn".into(),
            name: "Submit".into(),
            ..UiNode::default()
        });
        assert!(has_meaningful_ui_change(&prev, &curr));
    }
}
