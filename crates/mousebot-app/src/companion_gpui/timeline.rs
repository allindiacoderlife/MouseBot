use gpui_liquid_glass::{
    ActionButton, ButtonStyle, Palette,
    components::{bold, col, row, text},
    gpui::{
        assets::IconName as Icon,
        component::input::Input,
        prelude::*,
        *,
    },
    surfaces::panel,
};
use mousebot_core::TraceEventKind;

use super::GpuiCompanion;
use crate::companion::short_model;

pub(super) fn render_timeline(
    s: &GpuiCompanion,
    p: Palette,
    _w: &mut Window,
    cx: &mut Context<GpuiCompanion>,
) -> impl IntoElement {
    let selected = s
        .selected_run_id
        .as_deref()
        .and_then(|id| s.runs.iter().find(|r| r.run_id == id))
        .or_else(|| s.runs.last());

    let main_view = if let Some(run) = selected {
        let run_id = run.run_id.clone();
        let json_id = run_id.clone();
        let state = match run.success {
            Some(true) => "Completed",
            Some(false) => "Stopped",
            None => "Running",
        };
        let is_latest = s.runs.last().is_some_and(|l| l.run_id == run.run_id);
        let shown_model = if is_latest && run.model != s.cfg_snapshot.model {
            format!(
                "{} (next: {})",
                short_model(&run.model),
                s.cfg_snapshot.model_display_name()
            )
        } else {
            short_model(&run.model)
        };

        let header = row()
            .w_full()
            .pl(px(24.))
            .pr(px(192.))
            .py(px(16.))
            .gap(px(8.))
            .items_center()
            .child(
                col()
                    .flex_1()
                    .min_w(px(0.))
                    .gap(px(4.))
                    .child(bold(run.goal.clone(), 19., p.ink).truncate())
                    .child(text(
                        format!(
                            "{state}  ·  {shown_model}  ·  {:.2} s",
                            run.total_ms.unwrap_or(0) as f64 / 1000.
                        ),
                        12.,
                        p.faint,
                    )),
            )
            .child(
                ActionButton::new(
                    "tl-details",
                    if s.details { "Summary" } else { "Details" },
                    cx.listener(|this, _, _, cx| {
                        this.details = !this.details;
                        cx.notify();
                    }),
                )
                .style(if s.details {
                    ButtonStyle::Filled
                } else {
                    ButtonStyle::Gray
                }),
            )
            .child(
                ActionButton::new(
                    "tl-copy-md",
                    "Copy",
                    cx.listener(move |this, _, _, cx| {
                        if let Some(r) = this.runs.iter().find(|r| r.run_id == run_id) {
                            let md = r.to_markdown();
                            this.copy_text(&md, "Markdown", cx);
                        }
                    }),
                )
                .icon(Icon::Copy)
                .style(ButtonStyle::Plain),
            )
            .child(
                ActionButton::new(
                    "tl-copy-json",
                    "JSON",
                    cx.listener(move |this, _, _, cx| {
                        if let Some(r) = this.runs.iter().find(|r| r.run_id == json_id) {
                            let js = r.to_json_pretty();
                            this.copy_text(&js, "JSON", cx);
                        }
                    }),
                )
                .style(ButtonStyle::Plain),
            );

        let mut feed = col().w_full().px(px(24.)).py(px(12.)).gap(px(8.));
        for (idx, ev) in run.events.iter().enumerate().rev() {
            if !s.details {
                let (label, body) = match ev.kind {
                    TraceEventKind::RunStarted => {
                        ("You", ev.content.trim_start_matches("Goal: "))
                    }
                    TraceEventKind::ContextHandoff => ("Handoff", ev.content.as_str()),
                    TraceEventKind::WordSteer => (
                        "Update",
                        ev.content
                            .split(" | New:")
                            .next()
                            .unwrap_or_default()
                            .trim_start_matches("Full: ")
                            .trim_matches('"'),
                    ),
                    TraceEventKind::ModelThought if ev.title == "Plan Thought" => {
                        ("Thinking", ev.content.as_str())
                    }
                    TraceEventKind::ToolResult => ("Action", ev.content.as_str()),
                    TraceEventKind::Error => ("Error", ev.content.as_str()),
                    TraceEventKind::RunCompleted => ("Done", ev.content.as_str()),
                    TraceEventKind::RunCancelled => ("Stopped", ev.content.as_str()),
                    _ => continue,
                };
                feed = feed.child(
                    row()
                        .w_full()
                        .gap(px(16.))
                        .px(px(6.))
                        .py(px(12.))
                        .border_t_1()
                        .border_color(rgba(0xFFFFFF12))
                        .items_start()
                        .child(div().w(px(68.)).child(bold(label, 12.5, p.faint)))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .child(text(body.to_owned(), 13.5, p.ink).whitespace_normal()),
                        )
                        .when_some(ev.duration_ms, |d, ms| {
                            d.child(text(format!("{ms} ms"), 11., p.faint))
                        }),
                );
                continue;
            }

            let tag = match ev.kind {
                TraceEventKind::ContextHandoff => "HANDOFF",
                TraceEventKind::ReadinessCheck => "READY",
                TraceEventKind::LocalDecision => "LOCAL",
                TraceEventKind::WordSteer | TraceEventKind::UserUtterance => "3-WORD STEER",
                TraceEventKind::DomChangeSteer => "DOM EVENT",
                TraceEventKind::DomSnapshot => "UIA DOM",
                TraceEventKind::ModelThought => "THOUGHT",
                TraceEventKind::StreamAction => "STREAM",
                TraceEventKind::ToolCall => "TOOL CALL",
                TraceEventKind::ToolResult => "RESULT",
                TraceEventKind::Verification => "VERIFY",
                TraceEventKind::LensSelection => "LENS",
                TraceEventKind::Error => "ERROR",
                TraceEventKind::RunCompleted => "COMPLETED",
                TraceEventKind::RunCancelled => "CANCELLED",
                _ => "INFO",
            };
            let event_id = ev.id.clone();
            let copy_lbl = format!("Step {} {tag}", ev.step);
            let time_str = ev.timestamp.format("%H:%M:%S%.3f").to_string();

            let mut card = col()
                .w_full()
                .px(px(14.))
                .py(px(10.))
                .gap(px(6.))
                .rounded(px(10.))
                .bg(rgba(0xFFFFFF08))
                .border_1()
                .border_color(rgba(0xFFFFFF14))
                .child(
                    row()
                        .w_full()
                        .gap(px(8.))
                        .items_center()
                        .child(
                            div()
                                .px(px(7.))
                                .py(px(2.))
                                .rounded(px(5.))
                                .bg(rgba(0xFFFFFF12))
                                .child(bold(format!("S{} · {tag}", ev.step), 10.5, p.ink)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .child(bold(ev.title.clone(), 12.5, p.ink).truncate()),
                        )
                        .child(text(
                            match ev.duration_ms {
                                Some(ms) => format!("{ms}ms · {time_str}"),
                                None => time_str,
                            },
                            11.,
                            p.faint,
                        ))
                        .child(
                            ActionButton::new(
                                SharedString::from(format!("copy-ev-{idx}")),
                                "Copy",
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(ev) = this
                                        .runs
                                        .iter()
                                        .flat_map(|r| &r.events)
                                        .find(|e| e.id == event_id)
                                    {
                                        let md = ev.to_markdown();
                                        this.copy_text(&md, &copy_lbl, cx);
                                    }
                                }),
                            )
                            .style(ButtonStyle::Plain),
                        ),
                );

            if let Some(ref args) = ev.tool_args {
                let pretty = serde_json::to_string_pretty(args).unwrap_or_default();
                card = card.child(
                    div()
                        .w_full()
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(6.))
                        .bg(rgba(0x00000066))
                        .child(text(pretty, 11.5, p.muted).whitespace_normal()),
                );
            }
            if !ev.content.trim().is_empty() {
                card = card.child(text(ev.content.trim().to_string(), 12.5, p.ink).whitespace_normal());
            }
            feed = feed.child(card);
        }

        col()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(header)
            .child(
                div()
                    .id("timeline-feed-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .overflow_y_scroll()
                    .track_scroll(&s.timeline_scroll)
                    .child(feed),
            )
            .into_any_element()
    } else {
        col()
            .flex_1()
            .w_full()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .child(super::mousebot_logo(68.))
            .child(bold("What can I do for you?", 24., p.ink))
            .child(text(
                format!(
                    "Type below or press {} to speak.",
                    s.cfg_snapshot.hotkeys.toggle_notch
                ),
                12.5,
                p.muted,
            ))
            .into_any_element()
    };

    let composer = render_composer(s, p, cx);

    col()
        .size_full()
        .child(main_view)
        .child(composer)
}

fn render_composer(
    s: &GpuiCompanion,
    p: Palette,
    cx: &mut Context<GpuiCompanion>,
) -> impl IntoElement {
    let mut box_col = col().w_full().px(px(20.)).pb(px(14.)).pt(px(8.)).gap(px(8.));

    if let Some(ref cli_boot) = s.cli_startup {
        box_col = box_col.child(
            row()
                .w_full()
                .px(px(12.))
                .py(px(7.))
                .gap(px(8.))
                .items_center()
                .rounded(px(10.))
                .bg(rgba(0xFFFFFF0D))
                .border_1()
                .border_color(rgba(0xFFFFFF1C))
                .child(bold("CLI STARTUP", 10.5, p.ink))
                .child(
                    div().flex_1().min_w(px(0.)).child(
                        text(
                            format!(
                                "{cli_boot} First-time CLI boot takes a few seconds — subsequent turns stay warm."
                            ),
                            12.,
                            p.muted,
                        )
                        .truncate(),
                    ),
                ),
        );
    }

    if let Some(ref net_msg) = s.live_status.network_prompt {
        let badge = s
            .live_status
            .network_badge
            .as_deref()
            .unwrap_or("Network notice");
        box_col = box_col.child(
            row()
                .w_full()
                .px(px(12.))
                .py(px(7.))
                .gap(px(8.))
                .items_center()
                .rounded(px(10.))
                .bg(rgb(0x241B08))
                .border_1()
                .border_color(rgb(0x6B4A0E))
                .child(bold(badge.to_string(), 11.5, 0xFBBF24))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .child(text(net_msg.clone(), 12., 0xFDE68A).truncate()),
                ),
        );
    }

    if let Some(ref lens_label) = s.active_lens_label {
        box_col = box_col.child(
            row()
                .w_full()
                .px(px(12.))
                .py(px(7.))
                .gap(px(8.))
                .items_center()
                .rounded(px(10.))
                .bg(rgb(0x111C2D))
                .border_1()
                .border_color(rgb(0x2563EB))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .child(bold(lens_label.clone(), 11.5, 0x93C5FD).truncate()),
                )
                .child(
                    ActionButton::new(
                        "btn-clear-lens",
                        "Clear",
                        cx.listener(|this, _, _, cx| this.clear_lens(cx)),
                    )
                    .style(ButtonStyle::Plain),
                ),
        );
    }

    let status_line = if s.live_status.running && !s.live_status.thinking_text.is_empty() {
        Some(format!("Thinking · {}", s.live_status.thinking_text))
    } else if s.live_status.running {
        Some(s.live_status.status_text.clone())
    } else if !s.voice_ui.partial_transcript.is_empty() {
        Some(s.voice_ui.partial_transcript.clone())
    } else {
        s.status_message.clone()
    };

    if let Some(msg) = status_line {
        box_col = box_col.child(text(msg, 12., p.muted).truncate());
    }

    let voice_btn = ActionButton::new(
        "composer-voice",
        if s.voice_ui.listening {
            "Listening"
        } else {
            "Voice"
        },
        cx.listener(|this, _, _, cx| this.toggle_voice(cx)),
    )
    .icon(Icon::Mic)
    .style(if s.voice_ui.listening {
        ButtonStyle::Filled
    } else {
        ButtonStyle::Gray
    });

    let run_btn = ActionButton::new(
        "composer-run",
        "Run",
        cx.listener(|this, _, w, cx| this.submit_goal(w, cx)),
    )
    .style(ButtonStyle::Filled);

    let bar = panel(p)
        .w_full()
        .p(px(10.))
        .child(
            row()
                .w_full()
                .gap(px(8.))
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .child(Input::new(&s.goal_input).cleanable(true)),
                )
                .child(voice_btn)
                .child(run_btn)
                .when(s.live_status.running, |d| {
                    d.child(
                        ActionButton::new(
                            "composer-stop",
                            "Stop",
                            cx.listener(|this, _, _, cx| this.stop_active(cx)),
                        )
                        .style(ButtonStyle::Gray),
                    )
                }),
        );

    box_col.child(bar)
}
