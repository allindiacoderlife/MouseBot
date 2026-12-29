//! Single Desktop Execution Gate.
//!
//! Enforces safety & freshness invariants right before every desktop action:
//! - Cancel-generation fencing (late responses from old generations never act)
//! - `(run_id, plan_revision, seq)` deduplication
//! - Provider readiness gating
//! - Navigation invalidation barrier
//! - Window-binding checks
//! - Consequential-action authorization

use mousebot_providers::{is_consequential_kind, is_navigation_kind};
use std::collections::HashSet;

/// Unique identity of a streamed or planned action.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ActionKey {
    pub run_id: String,
    pub plan_revision: u64,
    pub seq: u64,
}

/// Window identity an action is bound to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowBinding {
    pub hwnd: isize,
    pub process_name: String,
    pub title: String,
}

impl WindowBinding {
    /// Returns `true` if `current` is compatible with this binding.
    #[must_use]
    pub fn matches(&self, current: &WindowBinding) -> bool {
        if self.hwnd != 0 && current.hwnd != 0 && self.hwnd != current.hwnd {
            return false;
        }
        if !self.process_name.is_empty()
            && !current.process_name.is_empty()
            && !self
                .process_name
                .eq_ignore_ascii_case(&current.process_name)
        {
            return false;
        }
        if !self.title.is_empty()
            && !current.title.is_empty()
            && !self.title.eq_ignore_ascii_case(&current.title)
        {
            return false;
        }
        true
    }
}

/// Inputs evaluated by [`ExecutionGate::check`].
#[derive(Debug, Clone)]
pub struct DispatchCheck<'a> {
    pub key: ActionKey,
    pub action_cancel_generation: u64,
    pub current_cancel_generation: u64,
    pub action_dom_generation: u64,
    pub provider_ready: bool,
    pub kind: &'a str,
    pub bound_window: Option<&'a WindowBinding>,
    pub current_window: Option<&'a WindowBinding>,
    pub consequential_authorized: bool,
}

/// Outcome of [`ExecutionGate::check`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateVerdict {
    Allow,
    RejectStaleGeneration { expected: u64, got: u64 },
    RejectDuplicate(ActionKey),
    HoldReadinessUnknown,
    HoldNavigationBarrier { reason: String },
    RejectWindowChanged { expected: String, actual: String },
    RequireAuthorization { kind: String },
}

/// Stateful execution gate enforcing deduplication and navigation barriers.
#[derive(Debug, Default)]
pub struct ExecutionGate {
    dispatched: HashSet<ActionKey>,
    current_dom_generation: u64,
    navigation_pending: bool,
}

impl ExecutionGate {
    /// Creates a fresh execution gate.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Advances the DOM generation (e.g. after a fresh UIA snapshot) and clears any navigation barrier.
    pub fn mark_dom_refreshed(&mut self) -> u64 {
        self.current_dom_generation += 1;
        self.navigation_pending = false;
        self.current_dom_generation
    }

    /// Returns the current DOM generation.
    #[must_use]
    pub fn dom_generation(&self) -> u64 {
        self.current_dom_generation
    }

    /// Evaluates whether the action described in `check` may dispatch now.
    pub fn check(&mut self, check: &DispatchCheck<'_>) -> GateVerdict {
        if check.action_cancel_generation != check.current_cancel_generation {
            return GateVerdict::RejectStaleGeneration {
                expected: check.current_cancel_generation,
                got: check.action_cancel_generation,
            };
        }
        if self.dispatched.contains(&check.key) {
            return GateVerdict::RejectDuplicate(check.key.clone());
        }
        if !check.provider_ready {
            return GateVerdict::HoldReadinessUnknown;
        }
        if self.navigation_pending || check.action_dom_generation != self.current_dom_generation {
            return GateVerdict::HoldNavigationBarrier {
                reason: "DOM snapshot stale after navigation".to_string(),
            };
        }
        if let (Some(bound), Some(curr)) = (check.bound_window, check.current_window)
            && !bound.matches(curr)
        {
            return GateVerdict::RejectWindowChanged {
                expected: bound.title.clone(),
                actual: curr.title.clone(),
            };
        }
        if is_consequential_kind(check.kind) && !check.consequential_authorized {
            return GateVerdict::RequireAuthorization {
                kind: check.kind.to_string(),
            };
        }

        self.dispatched.insert(check.key.clone());
        if is_navigation_kind(check.kind) {
            self.navigation_pending = true;
        }
        GateVerdict::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_check<'a>(kind: &'a str) -> DispatchCheck<'a> {
        DispatchCheck {
            key: ActionKey {
                run_id: "r1".into(),
                plan_revision: 1,
                seq: 1,
            },
            action_cancel_generation: 1,
            current_cancel_generation: 1,
            action_dom_generation: 0,
            provider_ready: true,
            kind,
            bound_window: None,
            current_window: None,
            consequential_authorized: false,
        }
    }

    #[test]
    fn rejects_stale_generation_and_duplicates() {
        let mut gate = ExecutionGate::new();
        let mut stale = base_check("click");
        stale.action_cancel_generation = 0;
        assert!(matches!(
            gate.check(&stale),
            GateVerdict::RejectStaleGeneration { .. }
        ));

        let ok = base_check("click");
        assert_eq!(gate.check(&ok), GateVerdict::Allow);
        assert!(matches!(gate.check(&ok), GateVerdict::RejectDuplicate(_)));
    }

    #[test]
    fn enforces_navigation_barrier_and_consequential_auth() {
        let mut gate = ExecutionGate::new();
        let mut open = base_check("open");
        assert!(matches!(
            gate.check(&open),
            GateVerdict::RequireAuthorization { .. }
        ));
        open.consequential_authorized = true;
        assert_eq!(gate.check(&open), GateVerdict::Allow);

        let mut next = base_check("click");
        next.key.seq = 2;
        assert!(matches!(
            gate.check(&next),
            GateVerdict::HoldNavigationBarrier { .. }
        ));

        let dom_gen = gate.mark_dom_refreshed();
        next.action_dom_generation = dom_gen;
        assert_eq!(gate.check(&next), GateVerdict::Allow);
    }
}
