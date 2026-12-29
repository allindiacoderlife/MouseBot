//! Live desktop backend backed by `mousebot-uia` and `mousebot-cursor`.

use crate::action::Action;
use crate::backend::{ActionOutcome, Backend, BackendError};
use mousebot_cursor::{mouse_click, mouse_scroll, send_hotkey, type_unicode_text};
use mousebot_uia::{UiAction, UiNode, UiSnapshot, UiaEngine};
use tokio::runtime::Runtime;

/// Live desktop [`Backend`] driving Windows UI Automation and input injection.
pub struct DesktopBackend {
    uia: UiaEngine,
    rt: Runtime,
}

impl DesktopBackend {
    /// Starts the UIA worker and initializes the desktop backend.
    pub fn new() -> Result<Self, BackendError> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| BackendError::Backend(format!("failed to create runtime: {e}")))?;
        let uia = UiaEngine::start()
            .map_err(|e| BackendError::Backend(format!("failed to start UiaEngine: {e}")))?;
        Ok(Self { uia, rt })
    }

    /// Captures a snapshot of the current foreground window.
    pub fn snapshot_foreground(&self, max_nodes: usize) -> Result<UiSnapshot, BackendError> {
        self.rt
            .block_on(self.uia.snapshot_foreground(max_nodes))
            .map_err(|e| BackendError::Backend(format!("snapshot failed: {e}")))
    }

    /// Returns a reference to the underlying [`UiaEngine`].
    #[must_use]
    pub fn uia(&self) -> &UiaEngine {
        &self.uia
    }

    fn click_target(&self, target: &str) -> ActionOutcome {
        if let Some((x, y)) = parse_coords(target) {
            return mouse_click(x, y, false, false)
                .map_err(|e| BackendError::Backend(format!("mouse_click failed: {e}")));
        }

        let snap = self.snapshot_foreground(256)?;
        let node = find_target_node(&snap, target)
            .ok_or_else(|| BackendError::TargetNotFound(target.to_string()))?;

        if node.is_protected {
            return Err(BackendError::Refused(format!(
                "target '{}' is marked protected",
                node.name
            )));
        }

        if node.actions.contains(&UiAction::Invoke)
            && let Ok(res) = self.rt.block_on(self.uia.invoke(&node.id))
            && res.used_pattern
        {
            return Ok(());
        }

        if node.rect.is_empty() {
            return Err(BackendError::TargetNotFound(format!(
                "target '{target}' has an empty bounding rect"
            )));
        }

        let (cx, cy) = node.rect.center();
        mouse_click(cx, cy, false, false)
            .map_err(|e| BackendError::Backend(format!("mouse_click failed: {e}")))
    }
}

impl Backend for DesktopBackend {
    fn execute(&self, action: &Action) -> ActionOutcome {
        match action {
            Action::Click { target } => self.click_target(target),
            Action::Type { text } => type_unicode_text(text)
                .map_err(|e| BackendError::Backend(format!("type_unicode_text failed: {e}"))),
            Action::Key { combo } => send_hotkey(combo)
                .map_err(|e| BackendError::Backend(format!("send_hotkey failed: {e}"))),
            Action::Scroll { amount } => {
                let dir = if *amount >= 0 { "down" } else { "up" };
                let ticks = amount.unsigned_abs().max(1) as i32;
                mouse_scroll(dir, ticks)
                    .map_err(|e| BackendError::Backend(format!("mouse_scroll failed: {e}")))
            }
            Action::Open { target } => open_target(target),
            Action::Verify { .. } | Action::Done => Ok(()),
        }
    }

    fn verify(&self, expectation: &str) -> Result<bool, BackendError> {
        let needle = expectation.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return Ok(true);
        }
        let snap = self.snapshot_foreground(256)?;
        if snap.window.title.to_ascii_lowercase().contains(&needle) {
            return Ok(true);
        }
        Ok(snap.nodes.iter().any(|n| {
            !n.is_protected
                && (n.name.to_ascii_lowercase().contains(&needle)
                    || n.value
                        .as_deref()
                        .is_some_and(|v| v.to_ascii_lowercase().contains(&needle)))
        }))
    }
}

/// Parses `"x,y"` or `"@x,y"` coordinate targets.
#[must_use]
pub fn parse_coords(target: &str) -> Option<(i32, i32)> {
    let trimmed = target.trim().strip_prefix('@').unwrap_or(target.trim());
    let (xs, ys) = trimmed.split_once(',')?;
    let x = xs.trim().parse::<i32>().ok()?;
    let y = ys.trim().parse::<i32>().ok()?;
    Some((x, y))
}

fn find_target_node<'a>(snap: &'a UiSnapshot, target: &str) -> Option<&'a UiNode> {
    let q = target.trim();
    if q.is_empty() {
        return None;
    }
    let q_lower = q.to_ascii_lowercase();
    snap.nodes
        .iter()
        .find(|n| n.id == q)
        .or_else(|| {
            snap.nodes
                .iter()
                .find(|n| n.name.eq_ignore_ascii_case(q) && !n.rect.is_empty())
        })
        .or_else(|| {
            snap.nodes
                .iter()
                .find(|n| n.name.to_ascii_lowercase().contains(&q_lower) && !n.rect.is_empty())
        })
}

fn open_target(target: &str) -> ActionOutcome {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", target])
            .spawn()
            .map_err(|e| BackendError::Backend(format!("failed to open '{target}': {e}")))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = target;
        Err(BackendError::Backend(
            "open_target not implemented on this platform".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mousebot_uia::Rect;

    #[test]
    fn parse_coords_accepts_plain_and_at_prefix() {
        assert_eq!(parse_coords("100, 250"), Some((100, 250)));
        assert_eq!(parse_coords("@42,99"), Some((42, 99)));
        assert_eq!(parse_coords("-10, 0"), Some((-10, 0)));
        assert_eq!(parse_coords("Submit"), None);
        assert_eq!(parse_coords("100,200,300"), None);
    }

    #[test]
    fn find_target_node_prefers_id_then_exact_then_substring() {
        let snap = UiSnapshot {
            nodes: vec![
                UiNode {
                    id: "n1".into(),
                    role: "button".into(),
                    name: "Save As".into(),
                    rect: Rect {
                        left: 10,
                        top: 10,
                        right: 80,
                        bottom: 40,
                    },
                    actions: vec![UiAction::Invoke],
                    is_enabled: true,
                    ..UiNode::default()
                },
                UiNode {
                    id: "n2".into(),
                    role: "button".into(),
                    name: "Save".into(),
                    rect: Rect {
                        left: 90,
                        top: 10,
                        right: 140,
                        bottom: 40,
                    },
                    actions: vec![UiAction::Invoke],
                    is_enabled: true,
                    ..UiNode::default()
                },
            ],
            ..UiSnapshot::default()
        };

        assert_eq!(find_target_node(&snap, "n1").unwrap().id, "n1");
        assert_eq!(find_target_node(&snap, "save").unwrap().id, "n2");
        assert_eq!(find_target_node(&snap, "as").unwrap().id, "n1");
        assert!(find_target_node(&snap, "missing").is_none());
    }
}
