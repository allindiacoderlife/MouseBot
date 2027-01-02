//! Win32 layered window, tray icon and hotkey behind the notch.
use super::*;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, BitBlt,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SRCCOPY, ScreenToClient, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
    RegisterHotKey, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
    UnregisterHotKey, VK_ESCAPE, VK_RETURN, VK_SPACE,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CS_HREDRAW, CS_VREDRAW, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics,
    GetWindowRect, HTCLIENT, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_SIZEALL,
    IDI_APPLICATION, IsWindow, IsWindowVisible, KillTimer, LoadCursorW, LoadIconW, MA_NOACTIVATE,
    MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SM_CXSCREEN, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetCursor, SetForegroundWindow, SetTimer,
    SetWindowDisplayAffinity, SetWindowPos, ShowWindow, TPM_BOTTOMALIGN, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, ULW_ALPHA,
    UpdateLayeredWindow, WA_INACTIVE, WDA_EXCLUDEFROMCAPTURE, WM_ACTIVATE, WM_APP, WM_CHAR,
    WM_DESTROY, WM_DISPLAYCHANGE, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCHITTEST, WM_NULL, WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

pub(super) type Window = HWND;

const HOTKEY_TOGGLE_ID: i32 = 0xBD01;
const HOTKEY_LENS_ID: i32 = 0xBD03;
const HOTKEY_PROMPT_ID: i32 = 0xBD04;
const TIMER_ANIM_ID: usize = 1;
const TIMER_KEEPALIVE_ID: usize = 2;
const TRAY_ICON_ID: u32 = 0xBD02;
const WM_TRAY_ICON: u32 = WM_APP + 17;
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;

const REBIND_PROMPT: u32 = WM_APP + 22;
const OPEN_PROMPT: u32 = WM_APP + 21;
const RELEASE_HOTKEY: u32 = WM_APP + 20;
const REBIND: u32 = WM_APP + 19;
const WAKE: u32 = WM_APP + 18;
static ACTIVE_KEY: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static LENS_KEY_ACTIVE: AtomicBool = AtomicBool::new(false);
static PROMPT_KEY_ACTIVE: AtomicBool = AtomicBool::new(false);
static NOTCH_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

pub fn open_quick_prompt_window() {
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    if raw != 0 {
        unsafe {
            let _ = PostMessageW(HWND(raw as *mut _), OPEN_PROMPT, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn release_shortcut() {
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    if raw != 0 {
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                HWND(raw as *mut _),
                RELEASE_HOTKEY,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

pub fn wake() {
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    if raw != 0 {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                HWND(raw as *mut _),
                WAKE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

pub(super) fn run_notch_window(shared: Arc<NotchShared>) -> Result<()> {
    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(800);
    let init_x = (screen_w - IDLE_W) / 2;

    let hwnd = unsafe {
        let hinstance = GetModuleHandleW(None)?;
        let class_name = w!("MouseBotDynamicNotchClass");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(notch_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name,
            w!("MouseBot Dynamic Notch"),
            WS_POPUP,
            init_x,
            0,
            IDLE_W,
            IDLE_H,
            None,
            None,
            hinstance,
            None,
        )?;
        if hwnd.0.is_null() {
            return Err(anyhow!("CreateWindowExW for Dynamic Notch returned null"));
        }
        // Exclude the Dynamic Notch from desktop screenshots sent to AI models.
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);

        let (hotkey_str, lens_hotkey_str, prompt_hotkey_str) = {
            let c = shared.config.read();
            (
                c.hotkeys.toggle_notch.clone(),
                c.hotkeys.dive_lens.clone(),
                c.hotkeys.quick_prompt.clone(),
            )
        };
        if let Ok((mods, vk)) = parse_hotkey(&hotkey_str) {
            if RegisterHotKey(hwnd, HOTKEY_TOGGLE_ID, mods | MOD_NOREPEAT, vk).is_ok() {
                ACTIVE_KEY.store(HOTKEY_TOGGLE_ID, Ordering::Release);
            } else {
                tracing::warn!(
                    "Shortcut {hotkey_str} unavailable. Click the notch or change it in Controls."
                );
            }
        }
        if let Ok((mods, vk)) = parse_hotkey(&lens_hotkey_str) {
            if RegisterHotKey(hwnd, HOTKEY_LENS_ID, mods | MOD_NOREPEAT, vk).is_ok() {
                LENS_KEY_ACTIVE.store(true, Ordering::Release);
            } else {
                tracing::debug!("Dive Lens shortcut {lens_hotkey_str} unavailable.");
            }
        }

        if let Ok((mods, vk)) = parse_hotkey(&prompt_hotkey_str) {
            if RegisterHotKey(hwnd, HOTKEY_PROMPT_ID, mods | MOD_NOREPEAT, vk).is_ok() {
                PROMPT_KEY_ACTIVE.store(true, Ordering::Release);
            } else {
                tracing::debug!("Quick Prompt shortcut {prompt_hotkey_str} unavailable.");
            }
        }

        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            init_x,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        );
        sync_visibility(hwnd, shared.config.read().hide_notch);
        add_tray_icon(hwnd);
        hwnd
    };

    NOTCH_HWND.store(hwnd.0 as isize, Ordering::Release);
    if let Some(st) = state_slot().lock().as_mut() {
        let scale = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) } as f32 / 96.0;
        st.scale = scale
            .clamp(1.0, 2.5)
            .min((screen_w - 32) as f32 / EXP_W as f32);
        st.last_screen_w = screen_w;
    }
    // Always-on low-frequency keepalive (1.5s, ~0% CPU) keeps the notch pinned HWND_TOPMOST
    // and recovers instantly after Win+D, Snipping Tool, UWP overlays, or fullscreen exits!
    unsafe {
        let _ = SetTimer(hwnd, TIMER_KEEPALIVE_ID, 1500, None);
    }
    wake();
    render_and_present(hwnd);

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = KillTimer(hwnd, TIMER_KEEPALIVE_ID);
        remove_tray_icon(hwnd);
        let _ = UnregisterHotKey(hwnd, ACTIVE_KEY.swap(0, Ordering::AcqRel));
        if LENS_KEY_ACTIVE.swap(false, Ordering::AcqRel) {
            let _ = UnregisterHotKey(hwnd, HOTKEY_LENS_ID);
        }
        if PROMPT_KEY_ACTIVE.swap(false, Ordering::AcqRel) {
            let _ = UnregisterHotKey(hwnd, HOTKEY_PROMPT_ID);
        }
        let _ = DestroyWindow(hwnd);
    }
    Ok(())
}

fn add_tray_icon(hwnd: HWND) {
    unsafe {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY_ICON,
            hIcon: LoadIconW(
                GetModuleHandleW(None).unwrap_or_default(),
                windows::core::PCWSTR(1usize as _),
            )
            .or_else(|_| LoadIconW(None, IDI_APPLICATION))
            .unwrap_or_default(),
            ..Default::default()
        };
        let tip = "MouseBot · Click to toggle the mic · Right-click to open or quit";
        for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16()) {
            *dst = src;
        }
        TRAY_READY.store(
            Shell_NotifyIconW(NIM_ADD, &nid).as_bool(),
            Ordering::Release,
        );
    }
}

/// Broadcast by Explorer when the taskbar is recreated, which drops every tray icon.
fn taskbar_created() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

/// Shows the tray menu at the pointer and waits for a choice. Do not hold the state lock here:
/// the menu runs its own message loop, which keeps delivering timers to the notch.
fn pick_tray_command(hwnd: HWND) -> Option<TrayCommand> {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return Some(TrayCommand::Open);
        };
        let _ = AppendMenuW(menu, MF_STRING, TrayCommand::Open.id(), w!("Open MouseBot"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, TrayCommand::Quit.id(), w!("Quit MouseBot"));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        // Windows only dismisses a tray menu on an outside click if its owner is in the foreground.
        let _ = SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        TrayCommand::from_id(picked.0 as usize)
    }
}

fn remove_tray_icon(hwnd: HWND) {
    TRAY_READY.store(false, Ordering::Release);
    unsafe {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

unsafe extern "system" fn notch_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        RELEASE_HOTKEY => {
            let old = ACTIVE_KEY.swap(0, Ordering::AcqRel);
            if old != 0 {
                let _ = unsafe { UnregisterHotKey(hwnd, old) };
            }
            if LENS_KEY_ACTIVE.swap(false, Ordering::AcqRel) {
                let _ = unsafe { UnregisterHotKey(hwnd, HOTKEY_LENS_ID) };
            }
            if PROMPT_KEY_ACTIVE.swap(false, Ordering::AcqRel) {
                let _ = unsafe { UnregisterHotKey(hwnd, HOTKEY_PROMPT_ID) };
            }
            remove_tray_icon(hwnd);
            LRESULT(0)
        }
        REBIND => {
            let previous = ACTIVE_KEY.load(Ordering::Acquire);
            let new = if previous == HOTKEY_TOGGLE_ID {
                HOTKEY_TOGGLE_ID + 1
            } else {
                HOTKEY_TOGGLE_ID
            };
            let mods = HOT_KEY_MODIFIERS(wparam.0 as u32);
            if unsafe { RegisterHotKey(hwnd, new, mods | MOD_NOREPEAT, lparam.0 as u32) }.is_err() {
                return LRESULT(0);
            }
            ACTIVE_KEY.store(new, Ordering::Release);
            if previous != 0 {
                let _ = unsafe { UnregisterHotKey(hwnd, previous) };
            }
            LRESULT(1)
        }
        REBIND_PROMPT => {
            let mods = HOT_KEY_MODIFIERS(wparam.0 as u32);
            if PROMPT_KEY_ACTIVE.swap(false, Ordering::AcqRel) {
                let _ = unsafe { UnregisterHotKey(hwnd, HOTKEY_PROMPT_ID) };
            }
            if unsafe {
                RegisterHotKey(hwnd, HOTKEY_PROMPT_ID, mods | MOD_NOREPEAT, lparam.0 as u32)
            }
            .is_err()
            {
                return LRESULT(0);
            }
            PROMPT_KEY_ACTIVE.store(true, Ordering::Release);
            LRESULT(1)
        }
        WM_HOTKEY => {
            let id = wparam.0 as i32;
            if id == ACTIVE_KEY.load(Ordering::Acquire) {
                toggle_mic(hwnd);
            } else if id == HOTKEY_LENS_ID {
                trigger_dive_lens_point(hwnd);
            } else if id == HOTKEY_PROMPT_ID {
                open_quick_prompt(hwnd);
            }
            LRESULT(0)
        }
        OPEN_PROMPT => {
            open_quick_prompt(hwnd);
            LRESULT(0)
        }
        WM_TRAY_ICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP {
                toggle_mic(hwnd);
            } else if ev == WM_RBUTTONUP {
                if let Some(command) = pick_tray_command(hwnd) {
                    if let Some(st) = state_slot().lock().as_ref() {
                        command.signal(&st.shared.open_companion, &st.shared.quit);
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let changed = {
                let mut guard = state_slot().lock();
                if let Some(st) = guard.as_mut() {
                    if !st.tracking_mouse {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        unsafe {
                            let _ = TrackMouseEvent(&mut tme);
                        }
                        st.tracking_mouse = true;
                    }
                    let prev_row = st.hovered_row;
                    let prev_stop = st.hovered_stop;
                    let prev_hide = st.hovered_hide;
                    update_hover(st, x, y);
                    prev_row != st.hovered_row
                        || prev_stop != st.hovered_stop
                        || prev_hide != st.hovered_hide
                } else {
                    false
                }
            };
            if changed {
                render_and_present(hwnd);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            let changed = {
                let mut guard = state_slot().lock();
                if let Some(st) = guard.as_mut() {
                    st.tracking_mouse = false;
                    let had = st.hovered_row.is_some() || st.hovered_stop || st.hovered_hide;
                    st.hovered_row = None;
                    st.hovered_stop = false;
                    st.hovered_hide = false;
                    had
                } else {
                    false
                }
            };
            if changed {
                render_and_present(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            handle_notch_click(hwnd, x, y);
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            show_notch_context_menu(hwnd);
            LRESULT(0)
        }
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        WM_SETCURSOR => {
            let hand = is_cursor_over_interactive(hwnd);
            if let Ok(cur) = unsafe { LoadCursorW(None, if hand { IDC_HAND } else { IDC_ARROW }) } {
                unsafe { SetCursor(cur) };
                return LRESULT(1);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WAKE => {
            if let Some(st) = state_slot().lock().as_mut() {
                st.last_tick = Instant::now();
                ensure_timer(hwnd, st, true);
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            keep_notch_always_on_top(hwnd, true);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_ANIM_ID {
                tick_notch_animation(hwnd);
            } else if wparam.0 == TIMER_KEEPALIVE_ID {
                keep_notch_always_on_top(hwnd, true);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        m if m == taskbar_created() => {
            add_tray_icon(hwnd);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub(super) fn hide(hwnd: Window) {
    sync_visibility(hwnd, true);
}

/// Shows or hides the notch window and returns whether that changed anything. The window itself
/// stays alive while hidden because it owns the shortcuts, the tray icon and the Esc check.
fn sync_visibility(hwnd: HWND, hide: bool) -> bool {
    unsafe {
        if IsWindowVisible(hwnd).as_bool() != hide {
            return false;
        }
        let _ = ShowWindow(hwnd, if hide { SW_HIDE } else { SW_SHOWNOACTIVATE });
    }
    true
}

fn keep_notch_always_on_top(hwnd: HWND, force_redraw: bool) {
    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(800);
    let mut needs_redraw = force_redraw;
    let mut hide = false;
    if let Some(st) = state_slot().lock().as_mut() {
        hide = st.shared.config.read().hide_notch;
        let dpi_scale = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) } as f32 / 96.0;
        let clamped = dpi_scale
            .clamp(1.0, 2.5)
            .min((screen_w - 32) as f32 / EXP_W as f32);
        if st.last_screen_w != screen_w || (st.scale - clamped).abs() > 0.01 {
            st.last_screen_w = screen_w;
            st.scale = clamped;
            needs_redraw = true;
        }
    }
    needs_redraw |= sync_visibility(hwnd, hide);
    if hide {
        return;
    }
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
    if needs_redraw {
        render_and_present(hwnd);
    }
}

pub(super) fn ensure_timer(hwnd: HWND, st: &mut NotchWindowState, run: bool) {
    if run && !st.timer_running {
        unsafe {
            let _ = SetTimer(hwnd, TIMER_ANIM_ID, 16, None);
        }
        st.timer_running = true;
    } else if !run && st.timer_running {
        unsafe {
            let _ = KillTimer(hwnd, TIMER_ANIM_ID);
        }
        st.timer_running = false;
    }
}

fn is_cursor_over_interactive(hwnd: HWND) -> bool {
    let guard = state_slot().lock();
    let Some(st) = guard.as_ref() else {
        return false;
    };
    if !st.expanded {
        return true;
    }
    let mut pt = POINT::default();
    unsafe {
        if GetCursorPos(&mut pt).is_err() || !ScreenToClient(hwnd, &mut pt).as_bool() {
            return false;
        }
    }
    hit_test_expanded(st, pt.x, pt.y) != NotchHit::None
}

pub(super) fn escape_down() -> bool {
    unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0 }
}

fn capture_frosted_backdrop(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    blur_r: usize,
    refraction: f32,
    dispersion: f32,
) -> Option<Vec<u8>> {
    if w <= 0 || h <= 0 {
        return None;
    }
    let uw = w as usize;
    let uh = h as usize;
    let mut bgra = vec![0u8; uw * uh * 4];
    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return None;
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            return None;
        };
        let old = SelectObject(mem_dc, bmp);
        let ok = BitBlt(mem_dc, 0, 0, w, h, screen_dc, x, y, SRCCOPY).is_ok();
        if ok && !bits.is_null() {
            std::ptr::copy_nonoverlapping(bits as *const u8, bgra.as_mut_ptr(), uw * uh * 4);
        }
        SelectObject(mem_dc, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
        if !ok {
            return None;
        }
    }

    // Fast 2-pass separable box blur (radius = blur_r) for smooth frosted glass
    let r = blur_r.min(30) as isize;
    if r > 0 {
        let mut tmp = vec![0u8; uw * uh * 4];
        for row in 0..uh {
            let row_off = row * uw * 4;
            for col in 0..uw {
                let mut sb = 0u32;
                let mut sg = 0u32;
                let mut sr = 0u32;
                let mut cnt = 0u32;
                let c0 = (col as isize - r).max(0) as usize;
                let c1 = (col as isize + r).min(uw as isize - 1) as usize;
                for cc in c0..=c1 {
                    let i = row_off + cc * 4;
                    sb += bgra[i] as u32;
                    sg += bgra[i + 1] as u32;
                    sr += bgra[i + 2] as u32;
                    cnt += 1;
                }
                let o = row_off + col * 4;
                tmp[o] = (sb / cnt) as u8;
                tmp[o + 1] = (sg / cnt) as u8;
                tmp[o + 2] = (sr / cnt) as u8;
                tmp[o + 3] = 255;
            }
        }
        for row in 0..uh {
            for col in 0..uw {
                let mut sb = 0u32;
                let mut sg = 0u32;
                let mut sr = 0u32;
                let mut cnt = 0u32;
                let r0 = (row as isize - r).max(0) as usize;
                let r1 = (row as isize + r).min(uh as isize - 1) as usize;
                for rr in r0..=r1 {
                    let i = (rr * uw + col) * 4;
                    sb += tmp[i] as u32;
                    sg += tmp[i + 1] as u32;
                    sr += tmp[i + 2] as u32;
                    cnt += 1;
                }
                let o = (row * uw + col) * 4;
                bgra[o] = (sb / cnt) as u8;
                bgra[o + 1] = (sg / cnt) as u8;
                bgra[o + 2] = (sr / cnt) as u8;
                bgra[o + 3] = 255;
            }
        }
    }

    // Edge lens refraction + chromatic dispersion controlled by NotchGlassConfig
    let refr_amt = refraction.clamp(0.0, 2.0) * 3.5;
    let disp_amt = dispersion.clamp(0.0, 2.0) * 1.8;
    if refr_amt <= 0.01 && disp_amt <= 0.01 {
        return Some(bgra);
    }
    let mut refracted = bgra.clone();
    let cx = uw as f32 * 0.5;
    let cy = uh as f32 * 0.5;
    for row in 0..uh {
        for col in 0..uw {
            let edge_d = (col.min(uw - 1 - col)).min(row.min(uh - 1 - row)) as f32;
            if edge_d < 10.0 {
                let falloff = (10.0 - edge_d) / 10.0;
                let dx = (col as f32 - cx) / cx.max(1.0);
                let dy = (row as f32 - cy) / cy.max(1.0);
                let k = falloff * refr_amt;
                let d_shift = falloff * disp_amt;
                let sx = (col as f32 - dx * k).clamp(0.0, (uw - 1) as f32) as usize;
                let sy = (row as f32 - dy * k).clamp(0.0, (uh - 1) as f32) as usize;
                let sx_r = (col as f32 - dx * (k + d_shift)).clamp(0.0, (uw - 1) as f32) as usize;
                let sy_r = (row as f32 - dy * (k + d_shift)).clamp(0.0, (uh - 1) as f32) as usize;
                let sx_b = (col as f32 - dx * (k - d_shift)).clamp(0.0, (uw - 1) as f32) as usize;
                let sy_b = (row as f32 - dy * (k - d_shift)).clamp(0.0, (uh - 1) as f32) as usize;
                let si_g = (sy * uw + sx) * 4;
                let si_r = (sy_r * uw + sx_r) * 4;
                let si_b = (sy_b * uw + sx_b) * 4;
                let di = (row * uw + col) * 4;
                refracted[di] = bgra[si_b];
                refracted[di + 1] = bgra[si_g + 1];
                refracted[di + 2] = bgra[si_r + 2];
            }
        }
    }
    Some(refracted)
}

fn present_layered_glass_with_optics(
    hwnd: HWND,
    screen_x: i32,
    screen_y: i32,
    fg: &Pixmap,
    blur_r: usize,
    refraction: f32,
    dispersion: f32,
    shadow_cutoff: u8,
    body_alpha: u16,
) {
    let w = fg.width() as i32;
    let h = fg.height() as i32;
    let Some(backdrop) =
        capture_frosted_backdrop(screen_x, screen_y, w, h, blur_r, refraction, dispersion)
    else {
        present_layered(hwnd, screen_x, screen_y, fg);
        return;
    };
    let mut composited = fg.clone();
    let dst = composited.data_mut();
    for (px, bg) in dst.chunks_exact_mut(4).zip(backdrop.chunks_exact(4)) {
        let fa = px[3] as u16;
        if fa <= shadow_cutoff as u16 {
            continue;
        }
        let m = (((fa - shadow_cutoff as u16) * 255) / (body_alpha - shadow_cutoff as u16).max(1))
            .min(255);
        // tiny_skia is premultiplied RGBA; backdrop is BGRA
        let br = (bg[2] as u16 * m) / 255;
        let bg_c = (bg[1] as u16 * m) / 255;
        let bb = (bg[0] as u16 * m) / 255;
        let inv = 255 - fa;
        px[0] = (px[0] as u16 + (br * inv) / 255).min(255) as u8;
        px[1] = (px[1] as u16 + (bg_c * inv) / 255).min(255) as u8;
        px[2] = (px[2] as u16 + (bb * inv) / 255).min(255) as u8;
        px[3] = (fa + (m * inv) / 255).min(255) as u8;
    }
    present_layered(hwnd, screen_x, screen_y, &composited);
}

fn present_layered_glass(
    hwnd: HWND,
    screen_x: i32,
    screen_y: i32,
    fg: &Pixmap,
    blur_r: usize,
    shadow_cutoff: u8,
    body_alpha: u16,
) {
    present_layered_glass_with_optics(
        hwnd,
        screen_x,
        screen_y,
        fg,
        blur_r,
        1.0,
        1.0,
        shadow_cutoff,
        body_alpha,
    );
}

pub(super) fn present(
    hwnd: Window,
    frame: &Pixmap,
    scale: f32,
    glass: mousebot_core::NotchGlassConfig,
    solid_black: bool,
) {
    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(800);
    let x = (screen_w - frame.width() as i32) / 2;
    if solid_black {
        present_layered(hwnd, x, 0, frame);
        return;
    }
    let blur_r = (glass.blur.clamp(0.0, 10.0) * 3.0 * scale.max(1.0)).round() as usize;
    present_layered_glass_with_optics(
        hwnd,
        x,
        0,
        frame,
        blur_r,
        glass.refraction,
        glass.dispersion,
        0,
        36,
    );
}

struct GlassMenuState {
    items: Vec<(usize, &'static str, bool, bool)>, // (cmd_id, label, checked, separator_before)
    hovered: Option<usize>,
    selected: usize,
    scale: f32,
    font: Option<&'static Font>,
}

const MENU_W: f32 = 216.0;
const MENU_PAD: f32 = 6.0;
const MENU_ROW_H: f32 = 28.0;
const MENU_SEP_H: f32 = 9.0;

fn menu_row_rects(items: &[(usize, &'static str, bool, bool)]) -> (f32, Vec<(f32, f32)>) {
    let mut y = MENU_PAD;
    let mut rects = Vec::with_capacity(items.len());
    for (_, _, _, sep) in items {
        if *sep {
            y += MENU_SEP_H;
        }
        rects.push((y, y + MENU_ROW_H));
        y += MENU_ROW_H;
    }
    (y + MENU_PAD, rects)
}

fn paint_glass_menu(st: &GlassMenuState) -> Option<Pixmap> {
    let (lh, rects) = menu_row_rects(&st.items);
    let w = (MENU_W * st.scale).round().max(1.0);
    let h = (lh * st.scale).round().max(1.0);
    let mut frame = Pixmap::new(w as u32, h as u32)?;
    let mut paint = Paint::default();
    paint.anti_alias = true;

    let body = rounded_rect(0.0, 0.0, w, h, 14.0 * st.scale)?;
    paint.set_color(Color::from_rgba8(24, 24, 26, 40));
    frame.fill_path(
        &body,
        &paint,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    paint.set_color(Color::from_rgba8(255, 255, 255, 110));
    frame.stroke_path(
        &body,
        &paint,
        &Stroke {
            width: 1.0 * st.scale,
            ..Stroke::default()
        },
        Transform::identity(),
        None,
    );

    let tr = Transform::from_scale(st.scale, st.scale);
    for (idx, ((_, label, checked, sep), (y0, y1))) in st.items.iter().zip(rects.iter()).enumerate()
    {
        if *sep {
            paint.set_color(Color::from_rgba8(255, 255, 255, 22));
            if let Some(line) = rounded_rect(12.0, *y0 - MENU_SEP_H * 0.5, MENU_W - 24.0, 1.0, 0.5)
            {
                frame.fill_path(&line, &paint, FillRule::Winding, tr, None);
            }
        }
        let hov = st.hovered == Some(idx);
        if hov {
            paint.set_color(Color::from_rgba8(255, 255, 255, 30));
            if let Some(pill) = rounded_rect(
                MENU_PAD,
                *y0 + 1.0,
                MENU_W - MENU_PAD * 2.0,
                (y1 - y0) - 2.0,
                8.0,
            ) {
                frame.fill_path(&pill, &paint, FillRule::Winding, tr, None);
            }
        }
        if *checked {
            paint.set_color(Color::from_rgba8(96, 165, 250, 255));
            let mut pb = PathBuilder::new();
            let cy = (y0 + y1) * 0.5;
            pb.move_to(15.0, cy + 0.5);
            pb.line_to(18.0, cy + 3.5);
            pb.line_to(23.5, cy - 2.5);
            if let Some(chk) = pb.finish() {
                frame.stroke_path(
                    &chk,
                    &paint,
                    &Stroke {
                        width: 1.6,
                        line_cap: LineCap::Round,
                        line_join: LineJoin::Round,
                        ..Stroke::default()
                    },
                    tr,
                    None,
                );
            }
        }
        if let Some(font) = st.font {
            let rgb = if hov {
                (250, 250, 252)
            } else {
                (214, 216, 224)
            };
            draw_text(
                &mut frame,
                font,
                label,
                12.5 * st.scale,
                (30.0 * st.scale) as i32,
                (((y0 + y1) * 0.5 + 4.2) * st.scale) as i32,
                rgb,
            );
        }
    }
    Some(frame)
}

static GLASS_MENU_STATE: OnceLock<parking_lot::Mutex<Option<GlassMenuState>>> = OnceLock::new();

fn glass_menu_slot() -> &'static parking_lot::Mutex<Option<GlassMenuState>> {
    GLASS_MENU_STATE.get_or_init(|| parking_lot::Mutex::new(None))
}

unsafe extern "system" fn glass_menu_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let frame = {
                let mut guard = glass_menu_slot().lock();
                if let Some(st) = guard.as_mut() {
                    let ly = y as f32 / st.scale;
                    let lx = x as f32 / st.scale;
                    let (_, rects) = menu_row_rects(&st.items);
                    let next = if lx >= 0.0 && lx <= MENU_W {
                        rects.iter().position(|(y0, y1)| ly >= *y0 && ly <= *y1)
                    } else {
                        None
                    };
                    if next != st.hovered {
                        st.hovered = next;
                        paint_glass_menu(st)
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(pix) = frame {
                let mut r = RECT::default();
                if unsafe { GetWindowRect(hwnd, &mut r) }.is_ok() {
                    present_layered_glass(hwnd, r.left, r.top, &pix, 10, 0, 40);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            {
                let mut guard = glass_menu_slot().lock();
                if let Some(st) = guard.as_mut() {
                    let ly = y as f32 / st.scale;
                    let (_, rects) = menu_row_rects(&st.items);
                    if let Some(idx) = rects.iter().position(|(y0, y1)| ly >= *y0 && ly <= *y1) {
                        st.selected = st.items[idx].0;
                    }
                }
            }
            let _ = unsafe { DestroyWindow(hwnd) };
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if (wparam.0 as u16) == VK_ESCAPE.0 {
                let _ = unsafe { DestroyWindow(hwnd) };
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if let Ok(cur) = unsafe { LoadCursorW(None, IDC_HAND) } {
                unsafe { SetCursor(cur) };
                return LRESULT(1);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                let _ = unsafe { DestroyWindow(hwnd) };
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn show_notch_context_menu(hwnd: HWND) {
    let (mode, scale, font) = {
        let guard = state_slot().lock();
        let Some(st) = guard.as_ref() else { return };
        let cfg = st.shared.config.read();
        (
            cfg.notch_mode,
            st.scale.max(1.0),
            st.font_reg.or(st.font_bold),
        )
    };
    let mode_lbl = match mode {
        mousebot_core::NotchMode::Compact => "Switch to Detailed HUD",
        mousebot_core::NotchMode::Detailed => "Switch to Compact Pill",
    };
    let items = vec![
        (1, "Open Companion", false, false),
        (2, "Quick prompt…", false, false),
        (3, mode_lbl, false, false),
        (7, "Hide Notch", false, true),
        (8, "Quit MouseBot", false, false),
    ];
    let init_state = GlassMenuState {
        items,
        hovered: None,
        selected: 0,
        scale,
        font,
    };
    let Some(pix) = paint_glass_menu(&init_state) else {
        return;
    };
    *glass_menu_slot().lock() = Some(init_state);

    let mut pt = POINT::default();
    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(800);
    unsafe {
        let _ = GetCursorPos(&mut pt);
        let mx = pt.x.clamp(8, (screen_w - pix.width() as i32 - 8).max(8));
        let my = pt.y.max(8);
        let Ok(hinstance) = GetModuleHandleW(None) else {
            return;
        };
        let cls = w!("MouseBotGlassMenuClass");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(glass_menu_proc),
            hInstance: hinstance.into(),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let Ok(menu_hwnd) = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls,
            w!("MouseBot Menu"),
            WS_POPUP | WS_VISIBLE,
            mx,
            my,
            pix.width() as i32,
            pix.height() as i32,
            None,
            None,
            hinstance,
            None,
        ) else {
            *glass_menu_slot().lock() = None;
            return;
        };
        let _ = SetWindowDisplayAffinity(menu_hwnd, WDA_EXCLUDEFROMCAPTURE);
        present_layered_glass(menu_hwnd, mx, my, &pix, 10, 0, 40);
        let _ = ShowWindow(menu_hwnd, SW_SHOW);
        let _ = SetForegroundWindow(menu_hwnd);

        let mut msg = MSG::default();
        while IsWindow(menu_hwnd).as_bool() && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let cmd = glass_menu_slot()
            .lock()
            .take()
            .map(|s| s.selected)
            .unwrap_or(0);
        match cmd {
            1 => {
                if let Some(st) = state_slot().lock().as_ref() {
                    st.shared.open_companion.store(true, Ordering::SeqCst);
                }
            }
            2 => open_quick_prompt(hwnd),
            3 => toggle_notch_mode(hwnd),
            7 => {
                if let Some(st) = state_slot().lock().as_ref() {
                    let mut cfg = st.shared.config.write();
                    cfg.hide_notch = true;
                    let _ = cfg.save();
                }
                let _ = sync_visibility(hwnd, true);
            }
            8 => {
                if let Some(st) = state_slot().lock().as_ref() {
                    st.shared.quit.store(true, Ordering::SeqCst);
                }
            }
            _ => {}
        }
    }
}

struct GlassPromptState {
    text: String,
    scale: f32,
    font_reg: Option<&'static Font>,
    font_bold: Option<&'static Font>,
    hovered_run: bool,
    hovered_grip: bool,
    dragging: bool,
    drag_offset: (i32, i32),
    win_pos: (i32, i32),
    submitted: Option<String>,
    caret_on: bool,
}

const GP_PAD: f32 = 8.0;
const GP_W: f32 = 436.0;
const GP_H: f32 = 48.0;
const GP_RUN_W: f32 = 58.0;
const GP_RUN_H: f32 = 30.0;

fn gp_run_bounds() -> (f32, f32, f32, f32) {
    let x1 = GP_PAD + GP_W - 10.0;
    let x0 = x1 - GP_RUN_W;
    let y0 = GP_PAD + (GP_H - GP_RUN_H) * 0.5;
    (x0, y0, x1, y0 + GP_RUN_H)
}

fn gp_grip_bounds() -> (f32, f32, f32, f32) {
    (
        GP_PAD + 4.0,
        GP_PAD + 4.0,
        GP_PAD + 40.0,
        GP_PAD + GP_H - 4.0,
    )
}

fn paint_glass_prompt(st: &GlassPromptState) -> Option<Pixmap> {
    let lw = GP_W + GP_PAD * 2.0;
    let lh = GP_H + GP_PAD * 2.0;
    let w = (lw * st.scale).round().max(1.0);
    let h = (lh * st.scale).round().max(1.0);
    let mut frame = Pixmap::new(w as u32, h as u32)?;
    let mut paint = Paint::default();
    paint.anti_alias = true;
    let tr = Transform::from_scale(st.scale, st.scale);

    // Subtle outer shadow under the glass capsule
    for (expand, a) in [(3.0, 12u8), (1.5, 20u8)] {
        if let Some(sh) = rounded_rect(
            GP_PAD - expand * 0.5,
            GP_PAD + 2.0,
            GP_W + expand,
            GP_H + expand,
            (GP_H + expand) * 0.5,
        ) {
            paint.set_color(Color::from_rgba8(0, 0, 0, a));
            frame.fill_path(&sh, &paint, FillRule::Winding, tr, None);
        }
    }

    // Clear frosted Liquid Glass capsule (minimal tint so live blurred desktop shines through)
    let body = rounded_rect(GP_PAD, GP_PAD, GP_W, GP_H, GP_H * 0.5)?;
    paint.set_color(Color::from_rgba8(24, 24, 26, 34));
    frame.fill_path(&body, &paint, FillRule::Winding, tr, None);

    // Outer specular glass rim
    paint.set_color(Color::from_rgba8(255, 255, 255, 64));
    frame.stroke_path(
        &body,
        &paint,
        &Stroke {
            width: 1.25,
            ..Stroke::default()
        },
        tr,
        None,
    );
    if let Some(inner_rim) = rounded_rect(
        GP_PAD + 1.5,
        GP_PAD + 1.5,
        GP_W - 3.0,
        GP_H - 3.0,
        (GP_H - 3.0) * 0.5,
    ) {
        paint.set_color(Color::from_rgba8(140, 200, 255, 36));
        frame.stroke_path(
            &inner_rim,
            &paint,
            &Stroke {
                width: 0.9,
                ..Stroke::default()
            },
            tr,
            None,
        );
    }

    // Left drag-grip + `>_` prompt glyph
    let gcx = GP_PAD + 24.0;
    let gcy = GP_PAD + GP_H * 0.5;
    let grip_col = if st.hovered_grip || st.dragging {
        Color::from_rgba8(147, 197, 253, 255)
    } else {
        Color::from_rgba8(186, 196, 214, 210)
    };
    paint.set_color(grip_col);
    let mut pb = PathBuilder::new();
    pb.move_to(gcx - 5.0, gcy - 4.0);
    pb.line_to(gcx - 0.5, gcy);
    pb.line_to(gcx - 5.0, gcy + 4.0);
    pb.move_to(gcx + 1.5, gcy + 4.0);
    pb.line_to(gcx + 6.5, gcy + 4.0);
    if let Some(p) = pb.finish() {
        frame.stroke_path(
            &p,
            &paint,
            &Stroke {
                width: 1.65,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            },
            tr,
            None,
        );
    }

    // Glossy blue "Run" pill button on the right
    let (rx0, ry0, rx1, ry1) = gp_run_bounds();
    let run_pill = rounded_rect(rx0, ry0, rx1 - rx0, ry1 - ry0, GP_RUN_H * 0.5)?;
    paint.set_color(if st.hovered_run {
        Color::from_rgba8(59, 130, 246, 255)
    } else {
        Color::from_rgba8(37, 99, 235, 255)
    });
    frame.fill_path(&run_pill, &paint, FillRule::Winding, tr, None);
    paint.set_color(Color::from_rgba8(255, 255, 255, 95));
    frame.stroke_path(
        &run_pill,
        &paint,
        &Stroke {
            width: 0.9,
            ..Stroke::default()
        },
        tr,
        None,
    );
    if let Some(fb) = st.font_bold.or(st.font_reg) {
        let rpx = 12.2 * st.scale;
        let rw = mousebot_cursor::typography::measure_text("Run", rpx, Some(fb));
        draw_text(
            &mut frame,
            fb,
            "Run",
            rpx,
            (((rx0 + rx1) * 0.5) * st.scale - rw * 0.5) as i32,
            (((ry0 + ry1) * 0.5 + 4.0) * st.scale) as i32,
            (250, 252, 255),
        );
    }

    // Prompt text or placeholder + blinking caret
    if let Some(fr) = st.font_reg.or(st.font_bold) {
        let tx = GP_PAD + 44.0;
        let max_w = (rx0 - tx - 10.0).max(40.0) * st.scale;
        let tpx = 13.5 * st.scale;
        let baseline = ((GP_PAD + GP_H * 0.5 + 4.6) * st.scale) as i32;
        if st.text.is_empty() {
            let ph = truncate_head("Ask MouseBot… (Drag pill to move)", fr, tpx, max_w);
            draw_text(
                &mut frame,
                fr,
                &ph,
                tpx,
                (tx * st.scale) as i32,
                baseline,
                (156, 166, 186),
            );
            if st.caret_on {
                paint.set_color(Color::from_rgba8(147, 197, 253, 240));
                if let Some(c) = rounded_rect(tx, GP_PAD + 14.0, 1.5, GP_H - 28.0, 0.75) {
                    frame.fill_path(&c, &paint, FillRule::Winding, tr, None);
                }
            }
        } else {
            let shown = truncate_tail(&st.text, fr, tpx, max_w - 4.0 * st.scale);
            let tw = mousebot_cursor::typography::measure_text(&shown, tpx, Some(fr));
            draw_text(
                &mut frame,
                fr,
                &shown,
                tpx,
                (tx * st.scale) as i32,
                baseline,
                (248, 250, 254),
            );
            if st.caret_on {
                paint.set_color(Color::from_rgba8(147, 197, 253, 245));
                let cx = tx + tw / st.scale + 1.5;
                if let Some(c) = rounded_rect(cx, GP_PAD + 14.0, 1.6, GP_H - 28.0, 0.8) {
                    frame.fill_path(&c, &paint, FillRule::Winding, tr, None);
                }
            }
        }
    }

    Some(frame)
}

static GLASS_PROMPT_STATE: OnceLock<parking_lot::Mutex<Option<GlassPromptState>>> = OnceLock::new();

fn glass_prompt_slot() -> &'static parking_lot::Mutex<Option<GlassPromptState>> {
    GLASS_PROMPT_STATE.get_or_init(|| parking_lot::Mutex::new(None))
}

unsafe extern "system" fn quick_prompt_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER => {
            let pix = {
                let mut guard = glass_prompt_slot().lock();
                if let Some(st) = guard.as_mut() {
                    st.caret_on = !st.caret_on;
                    paint_glass_prompt(st)
                } else {
                    None
                }
            };
            if let Some(p) = pix {
                let pos = glass_prompt_slot()
                    .lock()
                    .as_ref()
                    .map(|s| s.win_pos)
                    .unwrap_or((0, 0));
                present_layered_glass(hwnd, pos.0, pos.1, &p, 10, 22, 34);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let (dragging, new_pos, pix) = {
                let mut guard = glass_prompt_slot().lock();
                if let Some(st) = guard.as_mut() {
                    if st.dragging {
                        let mut pt = POINT::default();
                        let _ = unsafe { GetCursorPos(&mut pt) };
                        let nx = pt.x - st.drag_offset.0;
                        let ny = pt.y - st.drag_offset.1;
                        st.win_pos = (nx, ny);
                        (true, Some((nx, ny)), None)
                    } else {
                        let lx = x as f32 / st.scale;
                        let ly = y as f32 / st.scale;
                        let (rx0, ry0, rx1, ry1) = gp_run_bounds();
                        let (gx0, gy0, gx1, gy1) = gp_grip_bounds();
                        let hr = lx >= rx0 && lx <= rx1 && ly >= ry0 && ly <= ry1;
                        let hg = lx >= gx0 && lx <= gx1 && ly >= gy0 && ly <= gy1;
                        let p = if hr != st.hovered_run || hg != st.hovered_grip {
                            st.hovered_run = hr;
                            st.hovered_grip = hg;
                            paint_glass_prompt(st)
                        } else {
                            None
                        };
                        (false, None, p)
                    }
                } else {
                    (false, None, None)
                }
            };
            if dragging {
                if let Some((nx, ny)) = new_pos {
                    let _ = unsafe { SetWindowPos(hwnd, HWND_TOPMOST, nx, ny, 0, 0, SWP_NOSIZE) };
                }
            } else if let Some(p) = pix {
                let pos = glass_prompt_slot()
                    .lock()
                    .as_ref()
                    .map(|s| s.win_pos)
                    .unwrap_or((0, 0));
                present_layered(hwnd, pos.0, pos.1, &p);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut start_drag = false;
            let mut submit_now = false;
            {
                let mut guard = glass_prompt_slot().lock();
                if let Some(st) = guard.as_mut() {
                    let lx = x as f32 / st.scale;
                    let ly = y as f32 / st.scale;
                    let (rx0, ry0, rx1, ry1) = gp_run_bounds();
                    if lx >= rx0 && lx <= rx1 && ly >= ry0 && ly <= ry1 {
                        submit_now = true;
                    } else if lx <= GP_PAD + 42.0
                        || ly <= GP_PAD + 10.0
                        || ly >= GP_PAD + GP_H - 10.0
                    {
                        let mut pt = POINT::default();
                        let _ = unsafe { GetCursorPos(&mut pt) };
                        st.dragging = true;
                        st.drag_offset = (pt.x - st.win_pos.0, pt.y - st.win_pos.1);
                        start_drag = true;
                    }
                }
            }
            if submit_now {
                let mut guard = glass_prompt_slot().lock();
                if let Some(st) = guard.as_mut() {
                    let t = st.text.trim().to_string();
                    if !t.is_empty() {
                        st.submitted = Some(t);
                    }
                }
                let _ = unsafe { DestroyWindow(hwnd) };
            } else if start_drag {
                unsafe { SetCapture(hwnd) };
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let saved_pos = {
                let mut guard = glass_prompt_slot().lock();
                if let Some(st) = guard.as_mut() {
                    if st.dragging {
                        st.dragging = false;
                        Some(st.win_pos)
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(pos) = saved_pos {
                let _ = unsafe { ReleaseCapture() };
                if let Some(st) = state_slot().lock().as_ref() {
                    let mut cfg = st.shared.config.write();
                    cfg.quick_prompt_pos = Some(pos);
                    let _ = cfg.save();
                }
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let (hr, hg) = glass_prompt_slot()
                .lock()
                .as_ref()
                .map(|s| (s.hovered_run, s.hovered_grip || s.dragging))
                .unwrap_or((false, false));
            let id = if hr {
                IDC_HAND
            } else if hg {
                IDC_SIZEALL
            } else {
                IDC_IBEAM
            };
            if let Ok(cur) = unsafe { LoadCursorW(None, id) } {
                unsafe { SetCursor(cur) };
                return LRESULT(1);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 {
                let _ = unsafe { DestroyWindow(hwnd) };
                return LRESULT(0);
            }
            if vk == VK_RETURN.0 {
                {
                    let mut guard = glass_prompt_slot().lock();
                    if let Some(st) = guard.as_mut() {
                        let t = st.text.trim().to_string();
                        if !t.is_empty() {
                            st.submitted = Some(t);
                        }
                    }
                }
                let _ = unsafe { DestroyWindow(hwnd) };
                return LRESULT(0);
            }
            // Ctrl+V paste
            if vk == b'V' as u16 && unsafe { GetAsyncKeyState(0x11) } < 0 {
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    if let Ok(pasted) = cb.get_text() {
                        let clean = pasted.replace(['\r', '\n'], " ");
                        let pix = {
                            let mut guard = glass_prompt_slot().lock();
                            if let Some(st) = guard.as_mut() {
                                st.text.push_str(&clean);
                                st.caret_on = true;
                                paint_glass_prompt(st)
                            } else {
                                None
                            }
                        };
                        if let Some(p) = pix {
                            let pos = glass_prompt_slot()
                                .lock()
                                .as_ref()
                                .map(|s| s.win_pos)
                                .unwrap_or((0, 0));
                            present_layered_glass(hwnd, pos.0, pos.1, &p, 10, 22, 34);
                        }
                    }
                }
                return LRESULT(0);
            }
            LRESULT(0)
        }
        WM_CHAR => {
            let ch = wparam.0 as u32;
            let pix = {
                let mut guard = glass_prompt_slot().lock();
                if let Some(st) = guard.as_mut() {
                    if ch == 8 {
                        st.text.pop();
                    } else if ch >= 32 && ch != 127 {
                        if let Some(c) = char::from_u32(ch) {
                            st.text.push(c);
                        }
                    }
                    st.caret_on = true;
                    paint_glass_prompt(st)
                } else {
                    None
                }
            };
            if let Some(p) = pix {
                let pos = glass_prompt_slot()
                    .lock()
                    .as_ref()
                    .map(|s| s.win_pos)
                    .unwrap_or((0, 0));
                present_layered_glass(hwnd, pos.0, pos.1, &p, 10, 22, 34);
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                let _ = unsafe { DestroyWindow(hwnd) };
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = unsafe { KillTimer(hwnd, 99) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub(super) fn open_quick_prompt(hwnd: Window) {
    let (scale, font_reg, font_bold, saved_pos) = {
        let guard = state_slot().lock();
        let Some(s) = guard.as_ref() else { return };
        (
            s.scale.max(1.0),
            s.font_reg,
            s.font_bold,
            s.shared.config.read().quick_prompt_pos,
        )
    };
    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(800);
    let pw = ((GP_W + GP_PAD * 2.0) * scale).round() as i32;
    let ph = ((GP_H + GP_PAD * 2.0) * scale).round() as i32;
    let (px, py) = if let Some((sx, sy)) = saved_pos {
        (sx.clamp(0, (screen_w - pw).max(0)), sy.max(0))
    } else {
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() {
            let cx = (rect.left + rect.right) / 2;
            (
                (cx - pw / 2).clamp(8, (screen_w - pw - 8).max(8)),
                rect.bottom + (6.0 * scale).round() as i32,
            )
        } else {
            ((screen_w - pw) / 2, (48.0 * scale).round() as i32)
        }
    };

    let init = GlassPromptState {
        text: String::new(),
        scale,
        font_reg,
        font_bold,
        hovered_run: false,
        hovered_grip: false,
        dragging: false,
        drag_offset: (0, 0),
        win_pos: (px, py),
        submitted: None,
        caret_on: true,
    };
    let Some(pix) = paint_glass_prompt(&init) else {
        return;
    };
    *glass_prompt_slot().lock() = Some(init);

    unsafe {
        let Ok(hinstance) = GetModuleHandleW(None) else {
            *glass_prompt_slot().lock() = None;
            return;
        };
        let cls = w!("MouseBotQuickPromptGlassClass");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(quick_prompt_proc),
            hInstance: hinstance.into(),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let Ok(popup) = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls,
            w!("MouseBot Quick Prompt"),
            WS_POPUP | WS_VISIBLE,
            px,
            py,
            pw,
            ph,
            None,
            None,
            hinstance,
            None,
        ) else {
            *glass_prompt_slot().lock() = None;
            return;
        };
        let _ = SetWindowDisplayAffinity(popup, WDA_EXCLUDEFROMCAPTURE);
        present_layered_glass(popup, px, py, &pix, 10, 22, 34);
        let _ = ShowWindow(popup, SW_SHOW);
        let _ = SetForegroundWindow(popup);
        let _ = SetTimer(popup, 99, 530, None);

        let mut msg = MSG::default();
        while IsWindow(popup).as_bool() && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let submitted = glass_prompt_slot().lock().take().and_then(|s| s.submitted);
        if let Some(text) = submitted {
            if let Some(st) = state_slot().lock().as_ref() {
                let wc = text.split_whitespace().count();
                st.shared.hub.send(
                    mousebot_core::SteerEvent::text_final(text, wc)
                        .in_session(mousebot_voice::next_session()),
                );
            }
        }
    }
}

fn present_layered(hwnd: HWND, screen_x: i32, screen_y: i32, pixmap: &Pixmap) {
    let w = pixmap.width() as i32;
    let h = pixmap.height() as i32;
    unsafe {
        let mem_dc = CreateCompatibleDC(None);
        if mem_dc.is_invalid() {
            return;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(hbmp) = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0)
        else {
            let _ = DeleteDC(mem_dc);
            return;
        };
        let src = pixmap.data();
        let dst = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, (w * h * 4) as usize);
        for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
        let old = SelectObject(mem_dc, hbmp);
        let dst_pt = POINT {
            x: screen_x,
            y: screen_y,
        };
        let size = SIZE { cx: w, cy: h };
        let src_pt = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let _ = UpdateLayeredWindow(
            hwnd,
            None,
            Some(&dst_pt),
            Some(&size),
            mem_dc,
            Some(&src_pt),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = SelectObject(mem_dc, old);
        let _ = DeleteObject(hbmp);
        let _ = DeleteDC(mem_dc);
    }
}

fn parse_hotkey(spec: &str) -> Result<(HOT_KEY_MODIFIERS, u32)> {
    let mut mods = HOT_KEY_MODIFIERS(0);
    let mut key = None;
    for part in spec.split('+').map(|s| s.trim().to_ascii_uppercase()) {
        let modifier = match part.as_str() {
            "ALT" => MOD_ALT,
            "CTRL" | "CONTROL" => MOD_CONTROL,
            "SHIFT" => MOD_SHIFT,
            s => {
                anyhow::ensure!(key.is_none(), "Use only one key with the modifiers");
                key = Some(match s {
                    "SPACE" => VK_SPACE.0 as u32,
                    s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => {
                        s.as_bytes()[0] as u32
                    }
                    s if s.starts_with('F') => {
                        let f = s[1..].parse::<u32>().unwrap_or_default();
                        anyhow::ensure!(
                            (1..=24).contains(&f) && f != 12,
                            "Choose F1–F11 or F13–F24"
                        );
                        0x70 + f - 1
                    }
                    _ => {
                        return Err(anyhow!(
                            "Use Ctrl, Shift or Alt with Space, a letter, number or function key"
                        ));
                    }
                });
                continue;
            }
        };
        anyhow::ensure!(mods.0 & modifier.0 == 0, "Remove the duplicate modifier");
        mods |= modifier;
    }
    anyhow::ensure!(mods.0 != 0, "Include Ctrl, Alt or Shift");
    Ok((mods, key.ok_or_else(|| anyhow!("Add a key such as Space"))?))
}

pub fn registered() -> bool {
    ACTIVE_KEY.load(Ordering::Acquire) != 0
}

pub fn rebind(previous: &str, requested: &str) -> Result<()> {
    let (mods, key) = parse_hotkey(requested)?;
    if registered() && parse_hotkey(previous).ok() == Some((mods, key)) {
        return Ok(());
    }
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    anyhow::ensure!(raw != 0, "The notch is still starting");
    let result = unsafe {
        windows::Win32::UI::WindowsAndMessaging::SendMessageW(
            HWND(raw as *mut _),
            REBIND,
            WPARAM(mods.0 as usize),
            LPARAM(key as isize),
        )
    };
    anyhow::ensure!(
        result.0 == 1,
        "Shortcut unavailable. Try a different combination."
    );
    Ok(())
}

pub fn rebind_quick_prompt(previous: &str, requested: &str) -> Result<()> {
    let (mods, key) = parse_hotkey(requested)?;
    if PROMPT_KEY_ACTIVE.load(Ordering::Acquire) && parse_hotkey(previous).ok() == Some((mods, key))
    {
        return Ok(());
    }
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    anyhow::ensure!(raw != 0, "The notch is still starting");
    let result = unsafe {
        windows::Win32::UI::WindowsAndMessaging::SendMessageW(
            HWND(raw as *mut _),
            REBIND_PROMPT,
            WPARAM(mods.0 as usize),
            LPARAM(key as isize),
        )
    };
    anyhow::ensure!(
        result.0 == 1,
        "Shortcut unavailable. Try a different combination."
    );
    Ok(())
}

#[test]
fn validate_shortcuts_without_silent_fallbacks() {
    assert_eq!(
        parse_hotkey(" Ctrl + alt + k ").unwrap(),
        (MOD_ALT | MOD_CONTROL, 75)
    );
    assert_eq!(parse_hotkey("Shift+F9").unwrap().1, 0x78);
    for invalid in [
        "",
        "Alt",
        "A",
        "Alt+Shift+X+Y",
        "Ctrl+Ctrl+K",
        "Ctrl+F12",
        "Alt+Unknown",
    ] {
        assert!(parse_hotkey(invalid).is_err());
    }
}

#[test]
fn hidden_notch_window_stays_alive_and_can_be_shown_again() {
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!("MouseBot visibility test"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            None,
            None,
        )
    }
    .unwrap();
    let visible = || unsafe { IsWindowVisible(hwnd) }.as_bool();

    assert!(!sync_visibility(hwnd, true), "already hidden at launch");
    assert!(sync_visibility(hwnd, false));
    assert!(visible());
    assert!(
        !sync_visibility(hwnd, false),
        "no redraw when nothing changed"
    );
    assert!(sync_visibility(hwnd, true));
    assert!(!visible());
    // The same window still exists, so its shortcuts and tray icon keep working.
    assert!(sync_visibility(hwnd, false));
    assert!(visible());
    unsafe { DestroyWindow(hwnd) }.unwrap();
}
