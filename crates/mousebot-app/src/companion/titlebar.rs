use super::*;
use super::theme::*;

pub(super) fn build_custom_titlebar(s: &CompanionState) -> El {
    let win_btn = |key: &'static str, ic: &'static Icon, hover_bg: Color, label: &'static str| {
        row()
            .key(key)
            .w(42.0)
            .h(34.0)
            .center()
            .fill(Color::TRANSPARENT)
            .hover(hover_bg)
            .role("button")
            .label(label)
            .child(icon(ic, 12.5).color(text_muted()))
    };

    let status_pill = if s.recording_hotkey {
        row()
            .px(8.0)
            .py(2.0)
            .radius(5.0)
            .fill(text_primary().alpha(0.14))
            .border(1.0, text_primary().alpha(0.55))
            .child(
                text("Recording shortcut Â· Press keys (Esc to cancel)")
                    .font(inter_style(10.5, 500.0).lh(13.0))
                    .color(text_primary()),
            )
    } else if let Some(ref cli_boot) = s.cli_startup {
        row()
            .px(8.0)
            .py(2.0)
            .radius(5.0)
            .fill(bg_elevated())
            .border(1.0, border_strong())
            .child(
                text(format!("First-time startup Â· {cli_boot}"))
                    .font(inter_style(10.5, 550.0).lh(13.0))
                    .color(text_primary()),
            )
    } else {
        el()
    };

    let kill_switch = if s.live_status.running || s.voice_ui.listening {
        row()
            .key("titlebar-kill-switch")
            .h(22.0)
            .px(10.0)
            .mr(8.0)
            .gap(5.0)
            .items_center()
            .radius(6.0)
            .fill(text_primary())
            .hover(Color::srgb(0xD4D4D8))
            .role("button")
            .label("Stop execution and mic")
            .on_press(|s: &mut CompanionState| s.stop_active())
            .child(icon(&ICON_STOP, 10.5).color(bg_void()))
            .child(
                text("Stop")
                    .font(inter_style(11.0, 650.0).lh(13.0))
                    .color(bg_void()),
            )
    } else {
        el()
    };

    row()
        .key("custom-titlebar")
        .w_full()
        .h(34.0)
        .fill(bg_void())
        .border_sides([0.0, 0.0, 1.0, 0.0], border_subtle())
        .items_center()
        .child(
            row()
                .grow(1.0)
                .h_full()
                .px(12.0)
                .gap(8.0)
                .items_center()
                .window_drag()
                .child(logo(16.0))
                .child(
                    text("MouseBot")
                        .font(inter_style(11.5, 550.0).lh(14.0))
                        .color(text_muted()),
                )
                .child(el().w(8.0))
                .child(status_pill)
                .child(el().grow(1.0)),
        )
        .child(kill_switch)
        .child(
            win_btn("win-min", &ICON_WIN_MIN, bg_hover(), "Minimize")
                .on_press(|_: &mut CompanionState, tx: &mut Tx| tx.minimize()),
        )
        .child(
            win_btn("win-max", &ICON_WIN_MAX, bg_hover(), "Maximize")
                .on_press(|_: &mut CompanionState, tx: &mut Tx| tx.toggle_maximized()),
        )
        .child(
            win_btn("win-close", &ICON_WIN_CLOSE, Color::srgb(0xB91C1C), "Close")
                .on_press(|s: &mut CompanionState, tx: &mut Tx| {
                    // `close_window` skips the close-request hook, so check here as well.
                    if !s.hide_to_tray(crate::notch::tray_ready()) {
                        tx.close_window();
                    }
                }),
        )
}

pub(super) fn speech_model_banner(s: &CompanionState, k: &Kit) -> Option<El> {
    if s.speech_installed && s.installing.is_none() {
        return None;
    }
    let model = s.speech_model.label();
    let content = if let Some(p) = s.installing {
        row()
            .w_full()
            .items_center()
            .justify_between()
            .gap(12.0)
            .child(
                text(format!("Installing {model} STT Â· {p}%"))
                    .font(inter_style(12.0, 500.0).lh(15.0))
                    .color(text_primary()),
            )
            .child(
                row()
                    .w(160.0)
                    .h(5.0)
                    .radius(2.5)
                    .fill(bg_hover())
                    .child(el().w(1.6 * p as f32).h(5.0).radius(2.5).fill(text_primary())),
            )
    } else {
        row()
            .w_full()
            .items_center()
            .justify_between()
            .gap(12.0)
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        text(format!("{model} voice model not installed"))
                            .font(inter_style(12.5, 600.0).lh(16.0))
                            .color(text_primary()),
                    )
                    .child(
                        text(
                            s.setup_error
                                .clone()
                                .unwrap_or_else(|| format!("{} speech recognition on this computer ({} MB).",
                                    s.speech_model.languages(), crate::install::download_mb(s.speech_model, true))),
                        )
                        .font(inter_style(11.5, 400.0).lh(15.0))
                        .color(text_muted())
                        .truncate(),
                    ),
            )
            .child(
                Button::new(&format!("Install {model}"))
                    .variant(ButtonVariant::Contrast)
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut CompanionState| s.install_voice())
                    .build(k)
                    .key("banner-install-speech"),
            )
    };

    Some(
        row()
            .w_full()
            .px(24.0)
            .pt(12.0)
            .child(
                row()
                    .w_full()
                    .px(14.0)
                    .py(10.0)
                    .radius(10.0)
                    .fill(bg_surface())
                    .border(1.0, border_strong())
                    .child(content),
            ),
    )
}

