//! Win32 `SendInput` and window management.

use super::*;
use anyhow::{Result, anyhow};
use std::time::Duration;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN,
    VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_LWIN, VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT,
    VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

pub fn cursor_pos() -> Option<(i32, i32)> {
    let mut saved = POINT::default();
    unsafe { GetCursorPos(&mut saved).ok().map(|()| (saved.x, saved.y)) }
}

pub(super) fn set_cursor_pos(x: i32, y: i32) {
    unsafe {
        let _ = SetCursorPos(x, y);
    }
}

fn send_inputs_raw(inputs: &[INPUT]) -> Result<()> {
    if inputs.is_empty() {
        return Ok(());
    }
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent == 0 {
        return Err(anyhow!(
            "SendInput returned 0 (input may be blocked by UIPI/elevated window)"
        ));
    }
    Ok(())
}

fn send_inputs(inputs: &[INPUT]) -> Result<()> {
    send_inputs_raw(inputs)
}

pub fn mouse_click(x: i32, y: i32, right: bool, double: bool) -> Result<()> {
    set_cursor_pos(x, y);
    std::thread::sleep(Duration::from_millis(10));

    let (down, up) = if right {
        (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
    } else {
        (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
    };

    let clicks = if double { 2 } else { 1 };
    for _ in 0..clicks {
        let inputs = [
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: 0,
                        dwFlags: down,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: 0,
                        dwFlags: up,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
        ];
        send_inputs(&inputs)?;
        if clicks > 1 {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    Ok(())
}

pub fn mouse_drag(
    from_x: i32,
    from_y: i32,
    to_x: i32,
    to_y: i32,
    button: MouseButton,
    duration_ms: u64,
) -> Result<()> {
    set_cursor_pos(from_x, from_y);
    std::thread::sleep(Duration::from_millis(10));

    let (down, up) = match button {
        MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
    };

    let inputs = [INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: down,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }];
    send_inputs(&inputs)?;

    let steps = (duration_ms / 16).max(1) as usize;
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let x = from_x + ((to_x - from_x) as f64 * t) as i32;
        let y = from_y + ((to_y - from_y) as f64 * t) as i32;
        set_cursor_pos(x, y);
        std::thread::sleep(Duration::from_millis(16));
    }

    let inputs = [INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: up,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }];
    send_inputs(&inputs)?;
    Ok(())
}

pub fn mouse_scroll(direction: &str, amount: i32) -> Result<()> {
    let (dw_flags, mouse_data) = match direction {
        "up" => (MOUSEEVENTF_WHEEL, (amount * 120) as u32),
        "down" => (MOUSEEVENTF_WHEEL, (-(amount * 120)) as u32),
        "left" => (MOUSEEVENTF_HWHEEL, (-(amount * 120)) as u32),
        "right" => (MOUSEEVENTF_HWHEEL, (amount * 120) as u32),
        _ => return Err(anyhow!("invalid scroll direction: {}", direction)),
    };

    let inputs = [INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: mouse_data,
                dwFlags: dw_flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }];
    send_inputs(&inputs)?;
    Ok(())
}

pub fn relative_move(dx: i32, dy: i32, duration_ms: u64, easing: EaseCurve) -> Result<()> {
    let (start_x, start_y) =
        cursor_pos().ok_or_else(|| anyhow!("could not get cursor position"))?;
    let steps = (duration_ms / 16).max(1) as usize;

    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let eased = easing.eval(t);
        let x = start_x + ((dx as f64 * eased) as i32);
        let y = start_y + ((dy as f64 * eased) as i32);
        set_cursor_pos(x, y);
        std::thread::sleep(Duration::from_millis(16));
    }
    Ok(())
}

pub fn send_hotkey(keys: &str) -> Result<()> {
    let parts: Vec<&str> = keys.split('+').map(|s| s.trim()).collect();
    let mut inputs = Vec::new();

    for part in &parts {
        let vk = match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => VK_CONTROL,
            "shift" => VK_SHIFT,
            "alt" => VK_MENU,
            "win" | "windows" | "meta" => VK_LWIN,
            "enter" | "return" => VK_RETURN,
            "esc" | "escape" => VK_ESCAPE,
            "tab" => VK_TAB,
            "space" => VK_SPACE,
            "backspace" => VK_BACK,
            "delete" | "del" => VK_DELETE,
            "up" => VK_UP,
            "down" => VK_DOWN,
            "left" => VK_LEFT,
            "right" => VK_RIGHT,
            "home" => VK_HOME,
            "end" => VK_END,
            "pageup" | "page_up" => VK_PRIOR,
            "pagedown" | "page_down" => VK_NEXT,
            _ => return Err(anyhow!("unknown key: {}", part)),
        };

        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: KEYBD_EVENT_FLAGS(0),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }

    send_inputs(&inputs)?;

    // Release keys in reverse order
    for input in inputs.iter().rev() {
        let mut release = *input;
        if release.r#type == INPUT_KEYBOARD {
            unsafe {
                let ki = &mut (*(&mut release.Anonymous as *mut INPUT_0 as *mut KEYBDINPUT));
                ki.dwFlags |= KEYEVENTF_KEYUP;
            }
        }
        send_inputs(&[release])?;
    }

    Ok(())
}

pub fn type_unicode_text(text: &str) -> Result<()> {
    let mut inputs = Vec::new();
    for ch in text.chars() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: ch as u16,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }
    send_inputs(&inputs)?;
    Ok(())
}

pub fn hold_key(key: &str, duration_ms: u64) -> Result<()> {
    let vk = match key.to_ascii_lowercase().as_str() {
        "shift" => VK_SHIFT,
        "ctrl" | "control" => VK_CONTROL,
        "alt" => VK_MENU,
        "win" | "windows" | "meta" => VK_LWIN,
        _ => return Err(anyhow!("unknown key to hold: {}", key)),
    };

    let inputs = [INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: KEYBD_EVENT_FLAGS(0),
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }];
    send_inputs(&inputs)?;

    std::thread::sleep(Duration::from_millis(duration_ms));

    let inputs = [INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: KEYEVENTF_KEYUP,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }];
    send_inputs(&inputs)?;
    Ok(())
}

pub fn hover_point(x: i32, y: i32, duration_ms: u64) -> Result<()> {
    set_cursor_pos(x, y);
    std::thread::sleep(Duration::from_millis(duration_ms));
    Ok(())
}

pub fn emergency_release_all_inputs() -> (usize, usize) {
    super::emergency_release_all_inputs_impl()
}
