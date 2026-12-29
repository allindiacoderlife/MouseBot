//! Deterministic local shortcuts for unambiguous requests and multi-clause prefixes.

use crate::action::Action;

/// A locally resolved shortcut action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalShortcut {
    pub action: Action,
    /// True when the goal has additional instructions after the first clause.
    pub has_trailing_clause: bool,
}

/// Strips conversational filler prefixes (`"uh"`, `"please"`, `"can you"`, etc.).
#[must_use]
pub fn normalize_command(goal: &str) -> String {
    let lower = goal
        .trim()
        .trim_end_matches(['.', '!', '?'])
        .to_ascii_lowercase();
    let mut rest = lower.as_str().trim();
    loop {
        let before = rest;
        for prefix in [
            "uh",
            "um",
            "hey",
            "ok",
            "okay",
            "please",
            "can you",
            "could you",
        ] {
            if let Some(after) = rest.strip_prefix(prefix)
                && after.starts_with([' ', ','])
            {
                rest = after.trim_start_matches([' ', ',']);
            }
        }
        if rest == before {
            break;
        }
    }
    rest.to_string()
}

/// Attempts to parse a deterministic [`LocalShortcut`] without invoking an LLM.
#[must_use]
pub fn resolve_local_shortcut(goal: &str) -> Option<LocalShortcut> {
    let norm = normalize_command(goal);
    if norm.is_empty() {
        return None;
    }

    if let Some(rest) = norm.strip_prefix("open ") {
        let (target, has_trailing) = split_trailing_clause(rest);
        if target.is_empty() {
            return None;
        }
        return Some(LocalShortcut {
            action: Action::Open {
                target: target.to_string(),
            },
            has_trailing_clause: has_trailing,
        });
    }

    if let Some(rest) = norm.strip_prefix("type ") {
        if rest.trim().is_empty() {
            return None;
        }
        return Some(LocalShortcut {
            action: Action::Type {
                text: rest.trim().to_string(),
            },
            has_trailing_clause: false,
        });
    }

    if let Some(rest) = norm.strip_prefix("press ") {
        let (combo, has_trailing) = split_trailing_clause(rest);
        if combo.is_empty() {
            return None;
        }
        return Some(LocalShortcut {
            action: Action::Key {
                combo: combo.to_string(),
            },
            has_trailing_clause: has_trailing,
        });
    }

    None
}

fn split_trailing_clause(s: &str) -> (&str, bool) {
    for sep in [" and then ", " and ", " then ", ", "] {
        if let Some((head, tail)) = s.split_once(sep)
            && !tail.trim().is_empty()
        {
            return (head.trim(), true);
        }
    }
    (s.trim(), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_open_with_trailing_clause() {
        let sc = resolve_local_shortcut("Hey, please open notepad and type hello").unwrap();
        assert_eq!(
            sc.action,
            Action::Open {
                target: "notepad".into()
            }
        );
        assert!(sc.has_trailing_clause);
    }

    #[test]
    fn resolves_press_key() {
        let sc = resolve_local_shortcut("can you press ctrl+s?").unwrap();
        assert_eq!(
            sc.action,
            Action::Key {
                combo: "ctrl+s".into()
            }
        );
        assert!(!sc.has_trailing_clause);
    }
}
