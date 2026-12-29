//! Out-of-process native sandbox window for deterministic desktop testing.

use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(windows)]
#[path = "sandbox/windows.rs"]
mod platform;

#[cfg(windows)]
pub use platform::run_sandbox_window_process;

#[cfg(not(windows))]
pub fn run_sandbox_window_process(_state_file: &std::path::Path) -> Result<()> {
    Err(anyhow!("sandbox-window is only implemented on Windows"))
}

/// Persisted state of the out-of-process sandbox window.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxState {
    #[serde(default)]
    pub hwnd: isize,
    pub query_text: String,
    pub submitted_text: String,
    pub turbo_enabled: bool,
    pub counter: i32,
    pub status_label: String,
}

impl SandboxState {
    /// Formats the status label shown inside the sandbox window.
    #[must_use]
    pub fn describe(&self) -> String {
        format!(
            "Status: {} | Count: {} | Turbo: {}",
            if self.submitted_text.is_empty() {
                "Ready".to_string()
            } else {
                format!("Submitted {}", self.submitted_text)
            },
            self.counter,
            if self.turbo_enabled { "ON" } else { "OFF" }
        )
    }
}

/// Cross-process handle to the native sandbox target window (`mousebot sandbox-window`).
pub struct SandboxHandle {
    pub hwnd: isize,
    child: Child,
    state_file: PathBuf,
}

impl SandboxHandle {
    /// Spawns `mousebot sandbox-window` in a child process and waits for its HWND.
    pub fn spawn() -> Result<Self> {
        let exe = std::env::current_exe()?;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let state_file = std::env::temp_dir().join(format!(
            "mousebot-sandbox-{}-{stamp}.json",
            std::process::id()
        ));

        let mut child = Command::new(exe)
            .arg("sandbox-window")
            .arg("--state-file")
            .arg(&state_file)
            .spawn()?;

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut hwnd_found = 0isize;
        while Instant::now() < deadline {
            if let Ok(raw) = std::fs::read_to_string(&state_file)
                && let Ok(st) = serde_json::from_str::<SandboxState>(&raw)
                && st.hwnd != 0
            {
                hwnd_found = st.hwnd;
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }

        if hwnd_found == 0 {
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow!("sandbox-window did not appear within 5s"));
        }

        Ok(Self {
            hwnd: hwnd_found,
            child,
            state_file,
        })
    }

    /// Reads the latest [`SandboxState`] written by the child window.
    #[must_use]
    pub fn state(&self) -> SandboxState {
        std::fs::read_to_string(&self.state_file)
            .ok()
            .and_then(|raw| serde_json::from_str::<SandboxState>(&raw).ok())
            .unwrap_or_default()
    }

    /// Terminates the sandbox window and removes its state file.
    pub fn close(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.state_file);
    }
}

impl Drop for SandboxHandle {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.state_file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_state_describe_formats_fields() {
        let mut st = SandboxState::default();
        assert_eq!(st.describe(), "Status: Ready | Count: 0 | Turbo: OFF");
        st.submitted_text = "hello".into();
        st.counter = 2;
        st.turbo_enabled = true;
        assert_eq!(
            st.describe(),
            "Status: Submitted hello | Count: 2 | Turbo: ON"
        );
    }
}
