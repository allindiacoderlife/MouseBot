//! Parse a model-emitted plan into a [`Vec<Action>`].
//!
//! Plans are expected as either a single JSON array of action objects, or a
//! single `{"actions": [...]}` envelope. This is deliberately lenient about
//! whitespace and surrounding prose, but strict about the action shape.

use thiserror::Error;

use crate::action::Action;

/// Errors produced while parsing a plan.
#[derive(Debug, Error)]
pub enum PlanError {
    /// The plan was empty or unparseable.
    #[error("empty or invalid plan: {0}")]
    Empty(String),
    /// JSON could not be parsed.
    #[error("invalid JSON plan: {0}")]
    Json(#[from] serde_json::Error),
    /// A single action object could not be interpreted.
    #[error("invalid action: {0}")]
    Action(String),
    /// The plan contained zero actions.
    #[error("plan contains no actions")]
    NoActions,
}

/// Parse a plan from a raw string.
///
/// Accepted shapes (in order):
/// 1. `[{...}, {...}]` — a bare JSON array of actions
/// 2. `{"actions": [{...}, ...]}` — an envelope
/// 3. `{"kind": "...", ...}` — a single action object
///
/// Any non-empty prose surrounding the JSON is ignored by scanning for the
/// first balanced JSON structure that parses.
pub fn parse_plan(text: &str) -> Result<Vec<Action>, PlanError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(PlanError::Empty("plan is empty".into()));
    }

    for candidate in balanced_json_candidates(trimmed) {
        if let Ok(actions) = serde_json::from_str::<Vec<Action>>(candidate) {
            if actions.is_empty() {
                return Err(PlanError::NoActions);
            }
            return Ok(actions);
        }
        if let Ok(envelope) = serde_json::from_str::<ActionsEnvelope>(candidate) {
            if envelope.actions.is_empty() {
                return Err(PlanError::NoActions);
            }
            return Ok(envelope.actions);
        }
        if let Ok(action) = serde_json::from_str::<Action>(candidate) {
            return Ok(vec![action]);
        }
    }

    Err(PlanError::Empty(
        "no JSON array, envelope, or single action found".into(),
    ))
}

/// Find the first balanced `{...}` or `[...]` substring, respecting string
/// literals, and return every candidate up to the nearest closing match.
fn balanced_json_candidates(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut candidates = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let open = bytes[i];
        if open != b'{' && open != b'[' {
            i += 1;
            continue;
        }

        let mut depth = 0usize;
        let mut in_string = false;
        let mut escape = false;
        let mut j = i;

        while j < bytes.len() {
            let ch = bytes[j];
            if escape {
                escape = false;
                j += 1;
                continue;
            }
            if ch == b'\\' && in_string {
                escape = true;
                j += 1;
                continue;
            }
            if ch == b'"' {
                in_string = !in_string;
                j += 1;
                continue;
            }
            if in_string {
                j += 1;
                continue;
            }
            if ch == b'{' || ch == b'[' {
                depth += 1;
            } else if ch == b'}' || ch == b']' {
                depth -= 1;
                if depth == 0 {
                    candidates.push(&text[i..=j]);
                    break;
                }
            }
            j += 1;
        }

        i = j + 1;
    }

    candidates
}

#[derive(serde::Deserialize)]
struct ActionsEnvelope {
    actions: Vec<Action>,
}

/// Parse a plan and count it; useful for tests and logging.
pub fn parse_and_count(text: &str) -> Result<(Vec<Action>, usize), PlanError> {
    let actions = parse_plan(text)?;
    let count = actions.len();
    Ok((actions, count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bare_array() {
        let plan = r#"[{"kind":"click","target":"Submit"},{"kind":"done"}]"#;
        let actions = parse_plan(plan).unwrap();
        assert_eq!(actions.len(), 2);
        assert_eq!(
            actions[0],
            Action::Click {
                target: "Submit".into()
            }
        );
        assert_eq!(actions[1], Action::Done);
    }

    #[test]
    fn parses_envelope() {
        let plan = r#"{"actions": [{"kind":"key","combo":"enter"},{"kind":"done"}]}"#;
        let actions = parse_plan(plan).unwrap();
        assert_eq!(actions.len(), 2);
        assert_eq!(actions[1], Action::Done);
    }

    #[test]
    fn parses_single_action() {
        let plan = r#"{"kind":"open","target":"calculator"}"#;
        let actions = parse_plan(plan).unwrap();
        assert_eq!(
            actions,
            vec![Action::Open {
                target: "calculator".into()
            }]
        );
    }

    #[test]
    fn parses_with_surrounding_prose() {
        let plan = "Here is the plan:\n[{\"kind\":\"click\",\"target\":\"Save\"}]\nDone.";
        let actions = parse_plan(plan).unwrap();
        assert_eq!(
            actions,
            vec![Action::Click {
                target: "Save".into()
            }]
        );
    }

    #[test]
    fn rejects_empty_plan() {
        assert!(parse_plan("").is_err());
        assert!(parse_plan("   ").is_err());
    }

    #[test]
    fn rejects_plan_with_no_actions() {
        let err = parse_plan("[]").unwrap_err();
        assert!(matches!(err, PlanError::NoActions));
    }

    #[test]
    fn rejects_unstructured_text() {
        let err = parse_plan("click the submit button please").unwrap_err();
        assert!(matches!(err, PlanError::Empty(_)));
    }
}
