//! MouseBot cursor/input crate.
//!
//! This crate provides mouse, keyboard, and screenshot functionality for the MouseBot agent.
//! It exposes functions for clicking, dragging, scrolling, typing, and capturing screenshots.

pub mod input;
pub mod screenshot;

pub use input::{
    EaseCurve, MouseButton, cursor_pos, emergency_release_all_inputs, hold_key, hover_point,
    mouse_click, mouse_drag, mouse_scroll, relative_move, send_hotkey, type_unicode_text,
};
pub use screenshot::{
    RawBgraFrame, ScreenResolution, ScreenshotResult, ScreenshotScope, SnippetResult,
    capture_raw_bgra_frame, capture_screenshot, capture_snippet,
};
