//! Mouse and keyboard input functions.

#[cfg(not(windows))]
use anyhow::{Result, anyhow};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

#[cfg(windows)]
#[path = "input/windows.rs"]
mod platform;

#[cfg(windows)]
pub use platform::{
    cursor_pos, emergency_release_all_inputs, hold_key, hover_point, mouse_click, mouse_drag,
    mouse_scroll, relative_move, send_hotkey, type_unicode_text,
};

#[cfg(not(windows))]
pub fn cursor_pos() -> Option<(i32, i32)> {
    None
}

#[cfg(not(windows))]
pub fn emergency_release_all_inputs() -> (usize, usize) {
    (0, 0)
}

#[cfg(not(windows))]
pub fn hold_key(_key: &str, _duration_ms: u64) -> Result<()> {
    Err(anyhow!("hold_key not implemented on this platform"))
}

#[cfg(not(windows))]
pub fn hover_point(_x: i32, _y: i32, _duration_ms: u64) -> Result<()> {
    Err(anyhow!("hover_point not implemented on this platform"))
}

#[cfg(not(windows))]
pub fn mouse_click(_x: i32, _y: i32, _right: bool, _double: bool) -> Result<()> {
    Err(anyhow!("mouse_click not implemented on this platform"))
}

#[cfg(not(windows))]
pub fn mouse_drag(
    _from_x: i32,
    _from_y: i32,
    _to_x: i32,
    _to_y: i32,
    _button: MouseButton,
    _duration_ms: u64,
) -> Result<()> {
    Err(anyhow!("mouse_drag not implemented on this platform"))
}

#[cfg(not(windows))]
pub fn mouse_scroll(_direction: &str, _amount: i32) -> Result<()> {
    Err(anyhow!("mouse_scroll not implemented on this platform"))
}

#[cfg(not(windows))]
pub fn relative_move(_dx: i32, _dy: i32, _duration_ms: u64, _easing: EaseCurve) -> Result<()> {
    Err(anyhow!("relative_move not implemented on this platform"))
}

#[cfg(not(windows))]
pub fn send_hotkey(_keys: &str) -> Result<()> {
    Err(anyhow!("send_hotkey not implemented on this platform"))
}

#[cfg(not(windows))]
pub fn type_unicode_text(_text: &str) -> Result<()> {
    Err(anyhow!(
        "type_unicode_text not implemented on this platform"
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseButton {
    #[default]
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EaseCurve {
    #[default]
    Linear,
    EaseInOut,
}

impl EaseCurve {
    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "ease_in_out" | "ease-in-out" | "smooth" | "cubic" => Self::EaseInOut,
            _ => Self::Linear,
        }
    }

    pub fn eval(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EaseInOut => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
        }
    }
}

#[allow(dead_code)]
static SYNTHETIC_POINTER_ACTIVE: AtomicBool = AtomicBool::new(false);
static HELD_KEYS: Mutex<Vec<u16>> = Mutex::new(Vec::new());
static HELD_BUTTONS: Mutex<Vec<MouseButton>> = Mutex::new(Vec::new());

#[allow(dead_code)]
fn track_key_down(key: u16) {
    let mut g = HELD_KEYS.lock().unwrap();
    if !g.contains(&key) {
        g.push(key);
    }
}

#[allow(dead_code)]
fn untrack_key(key: u16) {
    HELD_KEYS.lock().unwrap().retain(|&k| k != key);
}

#[allow(dead_code)]
fn track_button_down(btn: MouseButton) {
    let mut g = HELD_BUTTONS.lock().unwrap();
    if !g.contains(&btn) {
        g.push(btn);
    }
}

#[allow(dead_code)]
fn untrack_button(btn: MouseButton) {
    HELD_BUTTONS.lock().unwrap().retain(|&b| b != btn);
}

/// Returns `(held_keys, held_mouse_buttons)` currently tracked as pressed.
pub fn held_inputs_count() -> (usize, usize) {
    (
        HELD_KEYS.lock().unwrap().len(),
        HELD_BUTTONS.lock().unwrap().len(),
    )
}

/// Immediately releases EVERY key and mouse button currently held.
pub fn emergency_release_all_inputs_impl() -> (usize, usize) {
    let keys: Vec<u16> = HELD_KEYS.lock().unwrap().drain(..).collect();
    let buttons: Vec<MouseButton> = HELD_BUTTONS.lock().unwrap().drain(..).collect();
    (keys.len(), buttons.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_curve_linear() {
        let curve = EaseCurve::Linear;
        assert_eq!(curve.eval(0.0), 0.0);
        assert_eq!(curve.eval(0.5), 0.5);
        assert_eq!(curve.eval(1.0), 1.0);
    }

    #[test]
    fn ease_curve_ease_in_out() {
        let curve = EaseCurve::EaseInOut;
        assert_eq!(curve.eval(0.0), 0.0);
        assert_eq!(curve.eval(1.0), 1.0);
        assert!(curve.eval(0.5) > 0.0 && curve.eval(0.5) < 1.0);
    }

    #[test]
    fn ease_curve_from_str_loose() {
        assert_eq!(
            EaseCurve::from_str_loose("ease_in_out"),
            EaseCurve::EaseInOut
        );
        assert_eq!(EaseCurve::from_str_loose("smooth"), EaseCurve::EaseInOut);
        assert_eq!(EaseCurve::from_str_loose("linear"), EaseCurve::Linear);
        assert_eq!(EaseCurve::from_str_loose("unknown"), EaseCurve::Linear);
    }

    #[test]
    fn mouse_button_default() {
        assert_eq!(MouseButton::default(), MouseButton::Left);
    }

    #[test]
    fn held_inputs_count_initially_zero() {
        let (keys, buttons) = held_inputs_count();
        assert_eq!(keys, 0);
        assert_eq!(buttons, 0);
    }
}
