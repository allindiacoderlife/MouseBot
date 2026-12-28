//! UIA types: Rect, WindowInfo, UiNode, UiSnapshot, UiAction, UiLayer, BrowserTab.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    pub fn is_empty(&self) -> bool {
        self.width() <= 0 || self.height() <= 0
    }

    pub fn center(&self) -> (i32, i32) {
        ((self.left + self.right) / 2, (self.top + self.bottom) / 2)
    }

    pub fn area(&self) -> i64 {
        (self.width() as i64) * (self.height() as i64)
    }

    pub fn contains_point(&self, x: i32, y: i32) -> bool {
        !self.is_empty() && x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        !self.is_empty()
            && !other.is_empty()
            && self.left <= other.right
            && self.right >= other.left
            && self.top <= other.bottom
            && self.bottom >= other.top
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub title: String,
    pub process_name: String,
    pub class_name: String,
    pub rect: Rect,
    pub is_minimized: bool,
    pub is_maximized: bool,
    pub is_foreground: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiAction {
    Invoke,
    Value,
    Toggle,
    Select,
    Expand,
    Scroll,
}

impl UiAction {
    pub fn short_tag(&self) -> &'static str {
        match self {
            UiAction::Invoke => "inv",
            UiAction::Value => "val",
            UiAction::Toggle => "tog",
            UiAction::Select => "sel",
            UiAction::Expand => "exp",
            UiAction::Scroll => "scr",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiLayer {
    Menu,
    Popover,
    Sheet,
    Dialog,
}

impl UiLayer {
    pub fn tag(&self) -> &'static str {
        match self {
            UiLayer::Menu => "menu",
            UiLayer::Popover => "popover",
            UiLayer::Sheet => "sheet",
            UiLayer::Dialog => "dialog",
        }
    }
}

/// Result of re-verifying a UIA target right before clicking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetVerification {
    Matched { center: (i32, i32) },
    StaleTarget { reason: String },
    ProtectedField { name: String },
    NotCached,
}

/// Checks whether a live element still matches the planned click target.
#[allow(clippy::too_many_arguments)]
pub fn verify_live_target(
    expected_role: &str,
    expected_name: &str,
    _expected_rect: Rect,
    live_role: &str,
    live_name: &str,
    live_rect: Rect,
    live_enabled: bool,
    live_offscreen: bool,
    is_protected: bool,
) -> TargetVerification {
    if is_protected {
        return TargetVerification::ProtectedField {
            name: live_name.to_string(),
        };
    }
    if live_offscreen || live_rect.is_empty() {
        return TargetVerification::StaleTarget {
            reason: "target moved offscreen".into(),
        };
    }
    if !live_enabled {
        return TargetVerification::StaleTarget {
            reason: "target became disabled".into(),
        };
    }
    if !expected_role.is_empty() && !live_role.eq_ignore_ascii_case(expected_role) {
        return TargetVerification::StaleTarget {
            reason: format!(
                "target role changed from '{}' to '{}'",
                expected_role, live_role
            ),
        };
    }
    let exp_n = expected_name.trim();
    let live_n = live_name.trim();
    if !exp_n.is_empty() && !live_n.eq_ignore_ascii_case(exp_n) {
        return TargetVerification::StaleTarget {
            reason: format!("target name changed from '{}' to '{}'", exp_n, live_n),
        };
    }
    TargetVerification::Matched {
        center: live_rect.center(),
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UiNode {
    pub id: String,
    pub role: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub automation_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    pub rect: Rect,
    pub actions: Vec<UiAction>,
    #[serde(default)]
    pub has_focus: bool,
    #[serde(default)]
    pub is_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<UiLayer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ancestor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dialog_title: Option<String>,
    #[serde(default)]
    pub is_protected: bool,
    #[serde(skip)]
    pub runtime_id: Vec<i32>,
}

impl UiNode {
    pub fn is_interactive(&self) -> bool {
        !self.actions.is_empty()
            || matches!(
                self.role.as_str(),
                "btn"
                    | "edit"
                    | "link"
                    | "chk"
                    | "rad"
                    | "tab"
                    | "menu"
                    | "item"
                    | "combo"
                    | "slider"
            )
    }

    pub fn center(&self) -> (i32, i32) {
        self.rect.center()
    }

    pub fn fingerprint(&self) -> String {
        format!(
            "{}|{}|{}",
            self.role,
            self.name.trim(),
            self.automation_id.trim()
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserTab {
    pub title: String,
    #[serde(default)]
    pub is_selected: bool,
    #[serde(default)]
    pub hwnd: isize,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub process_name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UiSnapshot {
    pub window: WindowInfo,
    pub open_windows: Vec<WindowInfo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub browser_tabs: Vec<BrowserTab>,
    pub nodes: Vec<UiNode>,
    pub captured_ms: u64,
    pub is_sparse: bool,
    #[serde(default)]
    pub is_excluded_window: bool,
}

impl UiSnapshot {
    pub fn find_node(&self, id: Option<&str>, name: Option<&str>) -> Option<&UiNode> {
        if let Some(id) = id
            && let Some(node) = self.nodes.iter().find(|n| n.id == id)
        {
            return Some(node);
        }
        if let Some(name) = name {
            let name_lower = name.to_ascii_lowercase();
            if let Some(node) = self
                .nodes
                .iter()
                .find(|n| n.name.to_ascii_lowercase() == name_lower)
            {
                return Some(node);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_width_height() {
        let r = Rect {
            left: 10,
            top: 20,
            right: 110,
            bottom: 120,
        };
        assert_eq!(r.width(), 100);
        assert_eq!(r.height(), 100);
        assert!(!r.is_empty());
        assert_eq!(r.center(), (60, 70));
    }

    #[test]
    fn rect_contains_point() {
        let r = Rect {
            left: 0,
            top: 0,
            right: 100,
            bottom: 100,
        };
        assert!(r.contains_point(50, 50));
        assert!(!r.contains_point(150, 50));
    }

    #[test]
    fn rect_intersects() {
        let r1 = Rect {
            left: 0,
            top: 0,
            right: 100,
            bottom: 100,
        };
        let r2 = Rect {
            left: 50,
            top: 50,
            right: 150,
            bottom: 150,
        };
        let r3 = Rect {
            left: 200,
            top: 200,
            right: 300,
            bottom: 300,
        };
        assert!(r1.intersects(&r2));
        assert!(!r1.intersects(&r3));
    }

    #[test]
    fn ui_node_is_interactive() {
        let mut node = UiNode {
            role: "btn".into(),
            ..Default::default()
        };
        assert!(node.is_interactive());
        node.role = "text".into();
        assert!(!node.is_interactive());
        node.actions.push(UiAction::Invoke);
        assert!(node.is_interactive());
    }

    #[test]
    fn verify_live_target_matched() {
        let result = verify_live_target(
            "btn",
            "Submit",
            Rect {
                left: 0,
                top: 0,
                right: 100,
                bottom: 50,
            },
            "btn",
            "Submit",
            Rect {
                left: 0,
                top: 0,
                right: 100,
                bottom: 50,
            },
            true,
            false,
            false,
        );
        assert!(matches!(result, TargetVerification::Matched { .. }));
    }

    #[test]
    fn verify_live_target_stale() {
        let result = verify_live_target(
            "btn",
            "Submit",
            Rect {
                left: 0,
                top: 0,
                right: 100,
                bottom: 50,
            },
            "btn",
            "Cancel",
            Rect {
                left: 0,
                top: 0,
                right: 100,
                bottom: 50,
            },
            true,
            false,
            false,
        );
        assert!(matches!(result, TargetVerification::StaleTarget { .. }));
    }

    #[test]
    fn verify_live_target_protected() {
        let result = verify_live_target(
            "edit",
            "Password",
            Rect {
                left: 0,
                top: 0,
                right: 100,
                bottom: 50,
            },
            "edit",
            "Password",
            Rect {
                left: 0,
                top: 0,
                right: 100,
                bottom: 50,
            },
            true,
            false,
            true,
        );
        assert!(matches!(result, TargetVerification::ProtectedField { .. }));
    }

    #[test]
    fn snapshot_find_node() {
        let snap = UiSnapshot {
            nodes: vec![
                UiNode {
                    id: "e1".into(),
                    name: "Submit".into(),
                    ..Default::default()
                },
                UiNode {
                    id: "e2".into(),
                    name: "Cancel".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        assert!(snap.find_node(Some("e1"), None).is_some());
        assert!(snap.find_node(None, Some("Submit")).is_some());
        assert!(snap.find_node(None, Some("submit")).is_some());
        assert!(snap.find_node(None, Some("Missing")).is_none());
    }
}
