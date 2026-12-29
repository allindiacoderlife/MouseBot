//! Deterministic decision controller and finite-choice UIA candidate ranker.
//!
//! Evaluates finite candidate sets with an explicit `NoneOfThese` option before
//! spending a cloud LLM turn. Consequential actions always require authorization.

use crate::action::Action;
use mousebot_providers::is_consequential_kind;
use mousebot_uia::{UiNode, UiSnapshot};
use serde::{Deserialize, Serialize};

/// A scored UIA candidate control (or the explicit `NoneOfThese` option).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoredCandidate {
    pub id: String,
    pub label: String,
    pub role: String,
    pub score: f32,
    pub is_none_of_these: bool,
}

/// Deterministic decision produced by [`decide_local`].
#[derive(Debug, Clone, PartialEq)]
pub enum ControllerDecision {
    Stop,
    ExecuteLocal {
        action: Action,
        confidence: f32,
        candidates: Vec<ScoredCandidate>,
    },
    RequireAuthorization {
        action: Action,
        reason: String,
    },
    ConsultPlanner {
        reason: String,
        candidates: Vec<ScoredCandidate>,
    },
}

/// Ranks interactive UIA nodes in `snap` against `query`, always including a `NoneOfThese` option.
#[must_use]
pub fn rank_candidates(snap: &UiSnapshot, query: &str) -> Vec<ScoredCandidate> {
    let q = query.trim().to_ascii_lowercase();
    let mut scored: Vec<ScoredCandidate> = snap
        .nodes
        .iter()
        .filter(|n| !n.is_protected && !n.rect.is_empty() && n.is_interactive())
        .map(|n| ScoredCandidate {
            id: n.id.clone(),
            label: n.name.clone(),
            role: n.role.clone(),
            score: score_node(n, &q),
            is_none_of_these: false,
        })
        .collect();

    scored.sort_by(|a, b| b.score.total_cmp(&a.score));
    scored.truncate(5);

    let top_score = scored.first().map(|c| c.score).unwrap_or(0.0);
    let none_score = (1.0 - top_score).max(0.15);
    scored.push(ScoredCandidate {
        id: "__none__".into(),
        label: "None of these".into(),
        role: "none".into(),
        score: none_score,
        is_none_of_these: true,
    });
    scored.sort_by(|a, b| b.score.total_cmp(&a.score));
    scored
}

fn score_node(node: &UiNode, q_lower: &str) -> f32 {
    if q_lower.is_empty() {
        return 0.0;
    }
    let name_lower = node.name.trim().to_ascii_lowercase();
    if name_lower == q_lower {
        return 0.96;
    }
    if name_lower.starts_with(q_lower) {
        return 0.85;
    }
    if name_lower.contains(q_lower) {
        return 0.72;
    }
    0.10
}

/// Attempts to resolve an unambiguous user command locally without calling an LLM.
#[must_use]
pub fn decide_local(command: &str, snap: &UiSnapshot) -> ControllerDecision {
    let trimmed = command.trim();
    let lower = trimmed.to_ascii_lowercase();

    if matches!(lower.as_str(), "stop" | "cancel" | "abort" | "halt") {
        return ControllerDecision::Stop;
    }

    if let Some(rest) = lower.strip_prefix("scroll up") {
        let amount = -(rest.trim().parse::<i32>().unwrap_or(3).abs());
        return ControllerDecision::ExecuteLocal {
            action: Action::Scroll { amount },
            confidence: 0.95,
            candidates: Vec::new(),
        };
    }

    if let Some(rest) = lower
        .strip_prefix("scroll down")
        .or_else(|| lower.strip_prefix("scroll"))
    {
        let amount = rest.trim().parse::<i32>().unwrap_or(3).abs();
        return ControllerDecision::ExecuteLocal {
            action: Action::Scroll { amount },
            confidence: 0.95,
            candidates: Vec::new(),
        };
    }

    if let Some(target) = strip_prefix_ci(trimmed, "open ") {
        let action = Action::Open {
            target: target.trim().to_string(),
        };
        return ControllerDecision::RequireAuthorization {
            action,
            reason: "opening external apps/URLs requires authorization".to_string(),
        };
    }

    if let Some(target) = strip_prefix_ci(trimmed, "click ") {
        let candidates = rank_candidates(snap, target);
        if let Some(best) = candidates.first()
            && !best.is_none_of_these
            && best.score >= 0.85
        {
            if is_consequential_kind(&best.label) {
                return ControllerDecision::RequireAuthorization {
                    action: Action::Click {
                        target: best.id.clone(),
                    },
                    reason: format!("consequential button '{}'", best.label),
                };
            }
            return ControllerDecision::ExecuteLocal {
                action: Action::Click {
                    target: best.id.clone(),
                },
                confidence: best.score,
                candidates,
            };
        }
        return ControllerDecision::ConsultPlanner {
            reason: format!("no unambiguous UIA match for '{target}'"),
            candidates,
        };
    }

    ControllerDecision::ConsultPlanner {
        reason: "requires planner reasoning".to_string(),
        candidates: Vec::new(),
    }
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mousebot_uia::{Rect, UiAction};

    #[test]
    fn decides_local_stop_and_scroll() {
        let snap = UiSnapshot::default();
        assert_eq!(decide_local("stop", &snap), ControllerDecision::Stop);
        assert!(matches!(
            decide_local("scroll up 5", &snap),
            ControllerDecision::ExecuteLocal {
                action: Action::Scroll { amount: -5 },
                ..
            }
        ));
    }

    #[test]
    fn ranks_exact_uia_match_above_none_of_these() {
        let snap = UiSnapshot {
            nodes: vec![UiNode {
                id: "b1".into(),
                role: "btn".into(),
                name: "Submit".into(),
                rect: Rect {
                    left: 10,
                    top: 10,
                    right: 90,
                    bottom: 40,
                },
                actions: vec![UiAction::Invoke],
                ..UiNode::default()
            }],
            ..UiSnapshot::default()
        };
        let dec = decide_local("click Submit", &snap);
        assert!(matches!(
            dec,
            ControllerDecision::ExecuteLocal {
                action: Action::Click { ref target },
                ..
            } if target == "b1"
        ));
    }
}
