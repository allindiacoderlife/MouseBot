//! User-controlled goal agenda stack and mid-sentence self-reversal handling.

use mousebot_uia::WindowInfo;
use serde::{Deserialize, Serialize};

/// A paused or active goal on the agenda stack.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgendaGoal {
    pub goal: String,
    pub completed_steps: Vec<String>,
    pub bound_window: Option<WindowInfo>,
}

/// Goal stack where only explicit user events push, pause, resume, or pop goals.
#[derive(Debug, Clone, Default)]
pub struct AgendaStack {
    active: Option<AgendaGoal>,
    paused: Vec<AgendaGoal>,
}

impl AgendaStack {
    /// Creates an empty agenda stack.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts a new active goal, pausing any current goal onto the stack.
    pub fn push_goal(&mut self, goal: impl Into<String>, window: Option<WindowInfo>) {
        if let Some(prev) = self.active.take() {
            self.paused.push(prev);
        }
        self.active = Some(AgendaGoal {
            goal: goal.into(),
            completed_steps: Vec::new(),
            bound_window: window,
        });
    }

    /// Returns a reference to the active goal, if any.
    #[must_use]
    pub fn active(&self) -> Option<&AgendaGoal> {
        self.active.as_ref()
    }

    /// Completes the active goal and resumes the most recently paused goal, if any.
    pub fn finish_active(&mut self) -> Option<AgendaGoal> {
        let finished = self.active.take();
        self.active = self.paused.pop();
        finished
    }

    /// Returns the number of paused goals waiting on the stack.
    #[must_use]
    pub fn paused_count(&self) -> usize {
        self.paused.len()
    }
}

/// Extracts the post-reversal tail from utterances like `"open notepad scratch that open calc"`.
#[must_use]
pub fn strip_mid_sentence_reversal(raw_text: &str) -> Option<String> {
    let lower = raw_text.trim().to_ascii_lowercase();
    for marker in [
        " scratch that",
        " never mind",
        " nevermind",
        " forget that",
        " cancel that",
    ] {
        if let Some(pos) = lower.rfind(marker) {
            let tail = raw_text[pos + marker.len()..].trim_start_matches([' ', ',', '.', '?', '!']);
            let tail = tail.strip_prefix("and ").unwrap_or(tail).trim();
            return Some(tail.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stack_pauses_and_resumes_goals() {
        let mut stack = AgendaStack::new();
        stack.push_goal("Goal A", None);
        stack.push_goal("Goal B", None);
        assert_eq!(stack.paused_count(), 1);
        assert_eq!(stack.active().unwrap().goal, "Goal B");

        stack.finish_active();
        assert_eq!(stack.paused_count(), 0);
        assert_eq!(stack.active().unwrap().goal, "Goal A");
    }

    #[test]
    fn strips_mid_sentence_reversal() {
        assert_eq!(
            strip_mid_sentence_reversal("Open notepad, scratch that, open calc").as_deref(),
            Some("open calc")
        );
        assert_eq!(strip_mid_sentence_reversal("Open notepad"), None);
    }
}
