//! MouseBot UIA (UI Automation) crate.
//!
//! This crate provides Windows UI Automation (UIA) extraction for the MouseBot agent.
//! It exposes a thread-safe `UiaEngine` that can capture UI snapshots, query controls,
//! and execute UI actions (invoke, set value, toggle, select, expand, scroll).

pub mod engine;
pub mod types;

pub use engine::UiaEngine;
pub use types::{
    BrowserTab, Rect, TargetVerification, UiAction, UiLayer, UiNode, UiSnapshot, WindowInfo,
    verify_live_target,
};
