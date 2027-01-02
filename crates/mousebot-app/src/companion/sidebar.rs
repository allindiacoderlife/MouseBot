use super::theme::*;
use super::widgets::*;
use super::*;

pub(super) fn build_sidebar(s: &CompanionState, _k: &Kit) -> El {
    let scheme = glass_scheme();
    let mut sb_glass = s.glass.group("sidebar-glass");
    let active_pill_fill = Color::srgb(0x2B4463).alpha(0.68);
    let active_pill_text = Color::srgb(0x7CB8FF);
    let hover_film = Color::WHITE.alpha(0.08);
    let subtle_film = Color::WHITE.alpha(0.06);

    // Brand header: logo + MouseBot, Model · Effort, Provider
    let brand = row()
        .w_full()
        .px(14.0)
        .pt(14.0)
        .pb(12.0)
        .gap(10.0)
        .items_center()
        .child(logo(32.0))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(1.5)
                .child(
                    text("MouseBot")
                        .font(inter_style(15.0, 650.0).lh(18.0))
                        .color(text_primary()),
                )
                .child(
                    text(s.cfg_snapshot.model_effort_label())
                        .font(inter_style(11.0, 500.0).lh(14.0))
                        .color(text_muted())
                        .truncate(),
                )
                .child(
                    text(s.cfg_snapshot.provider.short_name())
                        .font(inter_style(10.0, 450.0).lh(12.0))
                        .color(text_dim())
                        .truncate(),
                ),
        );

    let nav_item = |label: &'static str, ic: &'static Icon, tab: ActiveTab, key: &'static str| {
        let active = s.tab == tab;
        row()
            .key(key)
            .w_full()
            .h(36.0)
            .px(12.0)
            .gap(10.0)
            .items_center()
            .radius(999.0)
            .fill(if active {
                active_pill_fill
            } else {
                Color::TRANSPARENT
            })
            .hover(if active { active_pill_fill } else { hover_film })
            .on_press(move |s: &mut CompanionState| s.tab = tab)
            .child(icon(ic, 15.0).color(if active {
                active_pill_text
            } else {
                text_muted()
            }))
            .child(
                text(label)
                    .font(inter_style(13.0, if active { 600.0 } else { 450.0 }).lh(16.0))
                    .color(if active {
                        active_pill_text
                    } else {
                        text_primary()
                    }),
            )
    };

    // Clean focused navigation
    let nav = col()
        .w_full()
        .px(10.0)
        .gap(3.0)
        .child(nav_item(
            "Timeline",
            &ICON_TIMELINE,
            ActiveTab::Timeline,
            "nav-timeline",
        ))
        .child(nav_item(
            "Settings",
            &ICON_MODELS,
            ActiveTab::Models,
            "nav-models",
        ));

    // Recent Runs list
    let mut runs_list = col().w_full().gap(4.0);
    if s.runs.is_empty() {
        runs_list = runs_list.child(
            text("No recent runs")
                .font(inter_style(11.5, 400.0).lh(16.0))
                .color(text_dim())
                .wrap()
                .px(8.0)
                .py(8.0),
        );
    } else {
        for run in s.runs.iter().rev().take(24) {
            let rid = run.run_id.clone();
            let selected = s.selected_run_id.as_deref() == Some(run.run_id.as_str());
            let dot = if run.success.is_none() {
                active_pill_text
            } else {
                text_dim()
            };
            let commands = run
                .events
                .iter()
                .filter(|e| e.kind == TraceEventKind::RunStarted)
                .count();
            let meta = if commands > 1 {
                format!(
                    "{commands} commands  ·  {:.1} s",
                    run.total_ms.unwrap_or(0) as f64 / 1000.
                )
            } else {
                format!(
                    "{}  ·  {:.1} s",
                    short_model(&run.model),
                    run.total_ms.unwrap_or(0) as f64 / 1000.
                )
            };
            runs_list = runs_list.child(
                col()
                    .key(format!("run-{}", run.run_id))
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .gap(3.0)
                    .radius(12.0)
                    .fill(if selected {
                        active_pill_fill
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover(if selected {
                        active_pill_fill
                    } else {
                        hover_film
                    })
                    .on_press(move |s: &mut CompanionState| {
                        s.selected_run_id = Some(rid.clone());
                        s.tab = ActiveTab::Timeline;
                    })
                    .child(
                        row()
                            .w_full()
                            .gap(7.0)
                            .items_center()
                            .child(el().size(6.0, 6.0).radius(3.0).fill(dot))
                            .child(
                                text(truncate(&run.goal, 26))
                                    .font(inter_style(12.2, 500.0).lh(15.0))
                                    .color(if selected {
                                        active_pill_text
                                    } else {
                                        text_primary()
                                    })
                                    .truncate()
                                    .grow(1.0)
                                    .shrink()
                                    .min_w(0.0),
                            ),
                    )
                    .child(
                        text(meta)
                            .font(inter_style(10.5, 400.0).lh(13.0))
                            .color(text_dim())
                            .pl(13.0)
                            .truncate(),
                    ),
            );
        }
    }

    // Bottom nav bar: clickable shortcut recorder right from the sidebar footer
    let shortcut_pill = row()
        .key("footer-hotkey-recorder")
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(8.0)
        .items_center()
        .radius(12.0)
        .fill(if s.recording_hotkey {
            active_pill_fill
        } else {
            subtle_film
        })
        .hover(hover_film)
        .on_press(|s: &mut CompanionState| s.start_recording_hotkey())
        .child(icon(&ICON_MIC, 14.0).color(if s.recording_hotkey {
            active_pill_text
        } else {
            text_muted()
        }))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(if s.recording_hotkey {
                        "Press keys…".to_string()
                    } else {
                        s.cfg_snapshot.hotkeys.toggle_notch.clone()
                    })
                    .font(inter_style(11.5, 550.0).lh(14.0))
                    .color(if s.recording_hotkey {
                        active_pill_text
                    } else {
                        text_primary()
                    })
                    .truncate(),
                )
                .child(
                    text(if s.recording_hotkey {
                        "Esc to cancel"
                    } else {
                        "Click to change shortcut"
                    })
                    .font(inter_style(9.5, 450.0).lh(12.0))
                    .color(text_dim()),
                ),
        );

    let footer = if crate::updates::ready() {
        col()
            .w_full()
            .px(10.0)
            .py(10.0)
            .gap(8.0)
            .child(
                row()
                    .key("show-updates")
                    .w_full()
                    .h(32.0)
                    .center()
                    .radius(999.0)
                    .fill(active_pill_fill)
                    .hover(hover_film)
                    .on_press(|s: &mut CompanionState| {
                        s.tab = ActiveTab::Models;
                        s.settings_page = 4;
                    })
                    .child(
                        text("Update ready")
                            .font(inter_style(12.0, 600.0).lh(14.0))
                            .color(active_pill_text),
                    ),
            )
            .child(shortcut_pill)
    } else {
        row().w_full().px(10.0).py(10.0).child(shortcut_pill)
    };

    let sidebar_content = col()
        .w_full()
        .h_full()
        .child(brand)
        .child(nav)
        .child(
            row()
                .w_full()
                .px(14.0)
                .pt(14.0)
                .pb(6.0)
                .items_center()
                .justify_between()
                .child(
                    text("Recent")
                        .font(inter_style(11.0, 550.0).lh(14.0))
                        .color(text_muted()),
                )
                .child(
                    row()
                        .gap(4.0)
                        .items_center()
                        .child(
                            el()
                                .key("clear-memory-sidebar-btn")
                                .px(7.0)
                                .py(3.0)
                                .radius(999.0)
                                .hover(hover_film)
                                .on_press(|s: &mut CompanionState| s.clear_memory())
                                .child(
                                    text("Clear")
                                        .font(inter_style(10.5, 500.0).lh(12.0))
                                        .color(text_dim()),
                                ),
                        )
                        .child(
                            el()
                                .key("new-session-btn")
                                .px(7.0)
                                .py(3.0)
                                .radius(999.0)
                                .hover(hover_film)
                                .on_press(|s: &mut CompanionState| {
                                    if let Some(ref d) = s.deps {
                                        d.new_session_signal.store(true, Ordering::SeqCst);
                                        s.toast = Some("Next command starts a fresh session (memory .md persists)".into());
                                    }
                                })
                                .child(
                                    text("+ New")
                                        .font(inter_style(10.5, 500.0).lh(12.0))
                                        .color(text_muted()),
                                ),
                        ),
                ),
        )
        .child(
            runs_list
                .px(8.0)
                .grow(1.0)
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec::default()),
        )
        .child(footer);

    let panel = sb_glass
        .piece("sidebar-panel", scheme.glass())
        .radius(18.0)
        .child(sidebar_content)
        .el()
        .w(228.0)
        .h_full();

    row().h_full().pl(10.0).py(10.0).child(sb_glass.el(panel))
}
