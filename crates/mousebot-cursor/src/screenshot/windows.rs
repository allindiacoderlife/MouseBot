//! Windows GDI screen and window capture.

use anyhow::{Result, anyhow};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, COLORONCOLOR, CreateCompatibleBitmap,
    CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, HALFTONE, HDC,
    ReleaseDC, SRCCOPY, SelectObject, SetBrushOrgEx, SetStretchBltMode, StretchBlt,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetSystemMetrics, GetWindowRect, GetWindowTextW, IsIconic,
    IsWindowVisible, SM_CXSCREEN, SM_CYSCREEN,
};

/// `PW_RENDERFULLCONTENT` (Windows 8.1+): captures occluded or DWM-composed windows.
const PW_RENDERFULLCONTENT: u32 = 0x0000_0002;

#[link(name = "user32")]
unsafe extern "system" {
    fn PrintWindow(hwnd: HWND, hdc_blt: HDC, n_flags: u32) -> i32;
}

fn as_hwnd(hwnd: isize) -> HWND {
    HWND(hwnd as *mut core::ffi::c_void)
}

/// Returns the current foreground window handle, if any.
pub(crate) fn foreground_hwnd() -> Option<isize> {
    let fg = unsafe { GetForegroundWindow() };
    (!fg.0.is_null()).then_some(fg.0 as isize)
}

/// Returns `(left, top, width, height)` for a window, or `None` if too small / invalid.
pub(crate) fn window_rect(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(as_hwnd(hwnd), &mut r) }.ok()?;
    let w = r.right - r.left;
    let h = r.bottom - r.top;
    (w > 40 && h > 40).then_some((r.left, r.top, w, h))
}

/// Returns `(0, 0, width, height)` of the primary display.
pub(crate) fn primary_screen() -> (i32, i32, i32, i32) {
    unsafe {
        (
            0,
            0,
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
        )
    }
}

/// Finds the first visible top-level window whose title contains `query` (case-insensitive).
pub(crate) fn find_window_by_title(query: &str) -> Option<isize> {
    struct SearchState {
        query_lower: String,
        found: Option<isize>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = unsafe { &mut *(lparam.0 as *mut SearchState) };
        if unsafe { !IsWindowVisible(hwnd).as_bool() } {
            return BOOL(1);
        }
        let mut buf = [0u16; 256];
        let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            if title.to_ascii_lowercase().contains(&state.query_lower) {
                state.found = Some(hwnd.0 as isize);
                return BOOL(0);
            }
        }
        BOOL(1)
    }

    let mut state = SearchState {
        query_lower: query.trim().to_ascii_lowercase(),
        found: None,
    };
    if state.query_lower.is_empty() {
        return None;
    }
    unsafe {
        let _ = EnumWindows(
            Some(enum_proc),
            LPARAM(&mut state as *mut SearchState as isize),
        );
    }
    state.found
}

/// Captures `(left, top, width, height)` scaled to `out_w x out_h` top-down BGRA bytes.
pub(crate) fn capture_scaled_bgra(
    target_hwnd: Option<isize>,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    out_w: i32,
    out_h: i32,
) -> Result<Vec<u8>> {
    if width <= 0 || height <= 0 || out_w <= 0 || out_h <= 0 {
        return Err(anyhow!(
            "invalid capture dimensions: src={}x{}, dst={}x{}",
            width,
            height,
            out_w,
            out_h
        ));
    }

    let target_hwnd = target_hwnd.map(as_hwnd);
    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err(anyhow!("GetDC(None) failed"));
        }
        let dst_dc = CreateCompatibleDC(screen_dc);
        let dst_bmp = CreateCompatibleBitmap(screen_dc, out_w, out_h);
        if dst_dc.is_invalid() || dst_bmp.is_invalid() {
            if !dst_bmp.is_invalid() {
                let _ = DeleteObject(dst_bmp);
            }
            if !dst_dc.is_invalid() {
                let _ = DeleteDC(dst_dc);
            }
            ReleaseDC(None, screen_dc);
            return Err(anyhow!("failed to allocate GDI target bitmap"));
        }

        let old_dst = SelectObject(dst_dc, dst_bmp);
        if out_h <= 360 {
            SetStretchBltMode(dst_dc, COLORONCOLOR);
        } else {
            SetStretchBltMode(dst_dc, HALFTONE);
            let _ = SetBrushOrgEx(dst_dc, 0, 0, None);
        }

        let mut captured = false;
        let is_minimized = target_hwnd.is_some_and(|h| IsIconic(h).as_bool());

        if !is_minimized {
            captured = StretchBlt(
                dst_dc, 0, 0, out_w, out_h, screen_dc, left, top, width, height, SRCCOPY,
            )
            .as_bool();
        }

        if !captured && let Some(hwnd) = target_hwnd {
            let src_dc = CreateCompatibleDC(screen_dc);
            let src_bmp = CreateCompatibleBitmap(screen_dc, width, height);
            if !src_dc.is_invalid() && !src_bmp.is_invalid() {
                let old_src = SelectObject(src_dc, src_bmp);
                if PrintWindow(hwnd, src_dc, PW_RENDERFULLCONTENT) != 0 {
                    captured = StretchBlt(
                        dst_dc, 0, 0, out_w, out_h, src_dc, 0, 0, width, height, SRCCOPY,
                    )
                    .as_bool();
                }
                let _ = SelectObject(src_dc, old_src);
            }
            if !src_bmp.is_invalid() {
                let _ = DeleteObject(src_bmp);
            }
            if !src_dc.is_invalid() {
                let _ = DeleteDC(src_dc);
            }
        }

        if !captured && out_w == width && out_h == height {
            captured = BitBlt(dst_dc, 0, 0, width, height, screen_dc, left, top, SRCCOPY).is_ok();
        }

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: out_w,
                biHeight: -out_h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut pixels = vec![0u8; (out_w * out_h * 4) as usize];
        let lines = if captured {
            GetDIBits(
                dst_dc,
                dst_bmp,
                0,
                out_h as u32,
                Some(pixels.as_mut_ptr() as *mut core::ffi::c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        let _ = SelectObject(dst_dc, old_dst);
        let _ = DeleteObject(dst_bmp);
        let _ = DeleteDC(dst_dc);
        ReleaseDC(None, screen_dc);

        if !captured || lines == 0 {
            return Err(anyhow!(
                "StretchBlt / PrintWindow / GetDIBits capture failed"
            ));
        }
        Ok(pixels)
    }
}
