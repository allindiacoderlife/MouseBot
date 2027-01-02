#[cfg(target_os = "macos")]
pub mod ax;
#[cfg(windows)]
pub mod chromium;
pub mod engine;
pub mod helper;
pub mod types;
pub mod watcher;

pub use engine::{
    UiaActionResult, UiaEngine, is_browser_process, is_self_process, is_self_window,
    score_browser_tab_match,
};
#[cfg(target_os = "macos")]
pub use engine::{foreground_window, window_at, window_element, window_info, window_pid};
pub use helper::{
    HelperRequest, HelperResponse, KillOnCloseJob, SupervisedUiaHelper, UIA_HELPER_TIMEOUT,
    run_uia_helper_stdio,
};
pub use types::{
    BrowserTab, Rect, TargetVerification, UiAction, UiLayer, UiNode, UiSnapshot, WindowInfo,
    verify_live_target,
};
pub use watcher::{UiaChangeSignal, UiaEventWatcher};
