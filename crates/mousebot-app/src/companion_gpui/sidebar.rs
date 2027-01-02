use std::sync::atomic::Ordering;

use gpui_liquid_glass::{
    ActionButton, ButtonStyle, Palette, Tabs, WindowShell,
    components::{bold, col, icon, row, text},
    gpui::{assets::IconName as Icon, prelude::*, *},
    surfaces::sidebar,
};

use super::GpuiCompanion;
use crate::companion::{ActiveTab, short_model, truncate};
use mousebot_core::TraceEventKind;

pub(super) fn render_sidebar(
    s: &GpuiCompanion,
    p: Palette,
    _w: &mut Window,
    cx: &mut Context<GpuiCompanion>,
) -> impl IntoElement {
    let brand = row()
        .w_full()
        .px(px(6.))
        .py(px(6.))
        .gap(px(10.))
        .items_center()
        .child(super::mousebot_logo(32.))
        .child(
            col()
                .flex_1()
                .min_w(px(0.))
                .gap(px(1.))
                .child(bold("MouseBot", 14.5, p.ink).truncate())
                .child(text(s.cfg_snapshot.model_effort_label(), 11., p.muted).truncate())
                .child(text(s.cfg_snapshot.provider.short_name(), 10., p.faint).truncate()),
        );

    let mut nav = Tabs::new("companion-nav", col().gap(px(4.)).w_full()).vertical();
    nav.item(
        s.tab == ActiveTab::Timeline,
        WindowShell::entry(
            "nav-timeline",
            p,
            Icon::Menu,
            "Timeline",
            s.tab == ActiveTab::Timeline,
            1.0,
        ),
        cx.listener(|this, _, _, cx| {
            this.tab = ActiveTab::Timeline;
            cx.notify();
        }),
    );
    nav.item(
        s.tab == ActiveTab::Models,
        WindowShell::entry(
            "nav-settings",
            p,
            Icon::Settings,
            "Settings",
            s.tab == ActiveTab::Models,
            1.0,
        ),
        cx.listener(|this, _, _, cx| {
            this.tab = ActiveTab::Models;
            cx.notify();
        }),
    );

    let recent_header = row()
        .w_full()
        .px(px(6.))
        .pt(px(6.))
        .items_center()
        .justify_between()
        .child(text("Recent", 11., p.muted))
        .child(
            row()
                .gap(px(4.))
                .child(
                    ActionButton::new(
                        "sb-clear",
                        "Clear",
                        cx.listener(|this, _, _, cx| this.clear_memory(cx)),
                    )
                    .style(ButtonStyle::Plain),
                )
                .child(
                    ActionButton::new(
                        "sb-new",
                        "+ New",
                        cx.listener(|this, _, _, cx| {
                            this.deps.new_session_signal.store(true, Ordering::SeqCst);
                            this.toast
                                .done("Next command starts a fresh session (memory .md persists)");
                            cx.notify();
                        }),
                    )
                    .style(ButtonStyle::Plain),
                ),
        );

    let mut runs_col = col().w_full().gap(px(3.));
    if s.runs.is_empty() {
        runs_col = runs_col.child(
            div()
                .px(px(8.))
                .py(px(6.))
                .child(text("No recent runs", 11.5, p.faint)),
        );
    } else {
        for run in s.runs.iter().rev().take(24) {
            let rid = run.run_id.clone();
            let selected = s.selected_run_id.as_deref() == Some(run.run_id.as_str());
            let commands = run
                .events
                .iter()
                .filter(|e| e.kind == TraceEventKind::RunStarted)
                .count();
            let meta = if commands > 1 {
                format!(
                    "{commands} commands · {:.1}s",
                    run.total_ms.unwrap_or(0) as f64 / 1000.
                )
            } else {
                format!(
                    "{} · {:.1}s",
                    short_model(&run.model),
                    run.total_ms.unwrap_or(0) as f64 / 1000.
                )
            };
            runs_col = runs_col.child(
                div()
                    .id(SharedString::from(format!("run-{}", run.run_id)))
                    .w_full()
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(11.))
                    .cursor_pointer()
                    .when(selected, |d| d.bg(rgba(0x2B4463AA)))
                    .hover(|d| d.bg(rgba(0xFFFFFF12)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_run_id = Some(rid.clone());
                        this.tab = ActiveTab::Timeline;
                        cx.notify();
                    }))
                    .child(
                        col()
                            .gap(px(2.))
                            .child(
                                bold(
                                    truncate(&run.goal, 26),
                                    12.,
                                    if selected { p.blue } else { p.ink },
                                )
                                .truncate(),
                            )
                            .child(text(meta, 10.5, p.faint).truncate()),
                    ),
            );
        }
    }

    let rec_mic = s.recording_hotkey == Some(super::HotkeyTarget::Mic);
    let rec_prompt = s.recording_hotkey == Some(super::HotkeyTarget::Prompt);

    let prompt_shortcut_pill = div()
        .id("footer-prompt-hotkey-recorder")
        .w_full()
        .px(px(10.))
        .py(px(8.))
        .rounded(px(12.))
        .bg(if rec_prompt {
            rgba(0x2B4463AA)
        } else {
            rgba(0xFFFFFF0F)
        })
        .hover(|d| d.bg(rgba(0xFFFFFF18)))
        .cursor_pointer()
        .on_click(cx.listener(|this, _, _, cx| {
            this.start_recording_hotkey(super::HotkeyTarget::Prompt, cx)
        }))
        .child(
            row()
                .gap(px(8.))
                .items_center()
                .child(icon(
                    Icon::ChevronRight,
                    14.,
                    if rec_prompt { p.blue } else { p.muted },
                ))
                .child(
                    col()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(1.))
                        .child(
                            bold(
                                if rec_prompt {
                                    "Press keys…".to_string()
                                } else {
                                    s.cfg_snapshot.hotkeys.quick_prompt.clone()
                                },
                                11.5,
                                if rec_prompt { p.blue } else { p.ink },
                            )
                            .truncate(),
                        )
                        .child(text(
                            if rec_prompt {
                                "Esc to cancel"
                            } else {
                                "Click to change prompt shortcut"
                            },
                            9.5,
                            p.faint,
                        )),
                ),
        );

    let hotkey_text = if rec_mic {
        "Press keys…".to_string()
    } else {
        s.cfg_snapshot.hotkeys.toggle_notch.clone()
    };
    let hotkey_sub = if rec_mic {
        "Esc to cancel"
    } else {
        "Click to change mic shortcut"
    };

    let shortcut_pill = div()
        .id("footer-hotkey-recorder")
        .w_full()
        .px(px(10.))
        .py(px(8.))
        .rounded(px(12.))
        .bg(if rec_mic {
            rgba(0x2B4463AA)
        } else {
            rgba(0xFFFFFF0F)
        })
        .hover(|d| d.bg(rgba(0xFFFFFF18)))
        .cursor_pointer()
        .on_click(cx.listener(|this, _, _, cx| {
            this.start_recording_hotkey(super::HotkeyTarget::Mic, cx)
        }))
        .child(
            row()
                .gap(px(8.))
                .items_center()
                .child(icon(
                    Icon::Mic,
                    14.,
                    if rec_mic { p.blue } else { p.muted },
                ))
                .child(
                    col()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(1.))
                        .child(
                            bold(
                                hotkey_text,
                                11.5,
                                if rec_mic { p.blue } else { p.ink },
                            )
                            .truncate(),
                        )
                        .child(text(hotkey_sub, 9.5, p.faint)),
                ),
        );

    sidebar(p)
        .w(px(232.))
        .h_full()
        .child(brand)
        .child(nav)
        .child(recent_header)
        .child(
            div()
                .id("sidebar-runs-scroll")
                .flex_1()
                .min_h(px(0.))
                .overflow_y_scroll()
                .child(runs_col),
        )
        .when(crate::updates::ready(), |d| {
            d.child(
                ActionButton::new(
                    "sb-update-ready",
                    "Update ready",
                    cx.listener(|this, _, _, cx| {
                        this.tab = ActiveTab::Models;
                        this.settings_page = 4;
                        cx.notify();
                    }),
                )
                .style(ButtonStyle::Filled),
            )
        })
        .child(prompt_shortcut_pill)
        .child(shortcut_pill)
}
