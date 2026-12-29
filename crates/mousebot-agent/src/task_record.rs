//! Structured task record tracking active goal, bound window, and step history.

use crate::gate::WindowBinding;
use serde::{Deserialize, Serialize};

/// Persistent record of an agent run's goal, progress, and window binding.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TaskRecord {
    pub run_id: String,
    pub goal: String,
    pub bound_window_title: Option<String>,
    pub bound_hwnd: Option<isize>,
    pub completed_steps: Vec<String>,
    pub pending_draft: Option<String>,
    pub finished: bool,
    pub failed_reason: Option<String>,
}

impl TaskRecord {
    /// Creates a new [`TaskRecord`] for `goal`.
    #[must_use]
    pub fn new(run_id: impl Into<String>, goal: impl Into<String>) -> Self {
        Self {
            run_id: run_id.into(),
            goal: goal.into(),
            ..Self::default()
        }
    }

    /// Binds this task to a specific window.
    pub fn bind_window(&mut self, binding: &WindowBinding) {
        self.bound_hwnd = Some(binding.hwnd);
        self.bound_window_title = Some(binding.title.clone());
    }

    /// Records a completed step label.
    pub fn record_step(&mut self, label: impl Into<String>) {
        self.completed_steps.push(label.into());
    }

    /// Returns a concise human-readable status summary.
    #[must_use]
    pub fn status_summary(&self) -> String {
        if let Some(ref err) = self.failed_reason {
            format!(
                "Failed ({err}) after {} step(s)",
                self.completed_steps.len()
            )
        } else if self.finished {
            format!("Completed {} step(s)", self.completed_steps.len())
        } else {
            format!(
                "In progress: {} step(s) done for \"{}\"",
                self.completed_steps.len(),
                self.goal
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_record_tracks_progress() {
        let mut rec = TaskRecord::new("r1", "Save file");
        assert!(rec.status_summary().contains("In progress"));
        rec.record_step("click Save");
        rec.finished = true;
        assert_eq!(rec.status_summary(), "Completed 1 step(s)");
    }
}
