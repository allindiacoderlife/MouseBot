use super::theme::*;
use super::widgets::*;
use super::*;

pub(super) fn build_top_composer(s: &CompanionState, k: &Kit) -> El {
    let scheme = glass_scheme();
    let mut composer_glass = s.glass.group("composer-actions");

    let input = TextInput::new(&s.goal_edit)
        .width(None)
        .height(36.0)
        .placeholder("What would you like to do?")
        .on_edit(|s: &mut CompanionState| &mut s.goal_edit)
        .on_change(|s: &mut CompanionState, _| s.handle_goal_changed())
        .on_submit(|s: &mut CompanionState, _| s.submit_goal())
        .build(k)
        .label("Command prompt");

    let run_btn = rusty_glass::components::Button::new(&scheme, "btn-run", "Run")
        .size(rusty_glass::components::Size::Small)
        .color(rusty_glass::material3::Role::Primary)
        .on_press(|s: &mut CompanionState| s.submit_goal())
        .el(&mut composer_glass);

    let mic_btn = rusty_glass::components::Button::new(
        &scheme,
        "btn-voice",
        if s.voice_ui.listening {
            "Listening"
        } else {
            "Voice"
        },
    )
    .icon(&ICON_MIC)
    .size(rusty_glass::components::Size::Small)
    .checked(s.voice_ui.listening)
    .on_press(|s: &mut CompanionState| s.toggle_voice())
    .el(&mut composer_glass);

    let mut actions = row().gap(8.0).items_center().child(mic_btn).child(run_btn);
    if s.live_status.running {
        let stop_btn = rusty_glass::components::Button::new(&scheme, "btn-stop", "Stop")
            .icon(&ICON_STOP)
            .size(rusty_glass::components::Size::Small)
            .color(rusty_glass::material3::Role::Secondary)
            .on_press(|s: &mut CompanionState| s.stop_active())
            .el(&mut composer_glass);
        actions = actions.child(stop_btn);
    }

    let top_row = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(el().grow(1.0).shrink().min_w(0.0).child(input))
        .child(composer_glass.el(actions));

    let message = if s.live_status.running {
        Some(&s.live_status.status_text)
    } else if !s.voice_ui.partial_transcript.is_empty() {
        Some(&s.voice_ui.partial_transcript)
    } else {
        s.toast.as_ref()
    };
    let mut panel = col().w_full().px(24.).pb(22.).pt(10.).gap(10.);
    if let Some(ref cli_boot) = s.cli_startup {
        panel = panel.child(
            row()
                .w_full()
                .px(12.)
                .py(8.)
                .gap(8.)
                .items_center()
                .fill(bg_elevated())
                .radius(10.)
                .border(1., border_strong())
                .child(
                    text("CLI STARTUP")
                        .font(inter_style(10.5, 650.))
                        .color(text_primary()),
                )
                .child(
                    text(format!("{cli_boot} First-time CLI boot takes a few seconds â€” subsequent turns stay warm."))
                        .grow(1.)
                        .shrink()
                        .min_w(0.)
                        .font(inter_style(12., 450.))
                        .color(text_muted())
                        .truncate(),
                ),
        );
    }
    if let Some(ref net_msg) = s.live_status.network_prompt {
        let badge = s
            .live_status
            .network_badge
            .as_deref()
            .unwrap_or("Network notice");
        panel = panel.child(
            row()
                .w_full()
                .px(12.)
                .py(8.)
                .gap(8.)
                .items_center()
                .fill(Color::srgb(0x241B08))
                .radius(10.)
                .border(1., Color::srgb(0x6B4A0E))
                .child(
                    text(badge.to_string())
                        .font(inter_style(11.5, 650.))
                        .color(Color::srgb(0xFBBF24)),
                )
                .child(
                    text(net_msg.clone())
                        .grow(1.)
                        .shrink()
                        .min_w(0.)
                        .font(inter_style(12., 450.))
                        .color(Color::srgb(0xFDE68A))
                        .truncate(),
                ),
        );
    }
    if let Some(ref lens_label) = s.active_lens_label {
        panel = panel.child(
            row()
                .w_full()
                .px(12.)
                .py(7.)
                .gap(8.)
                .items_center()
                .justify_between()
                .fill(Color::srgb(0x111C2D))
                .radius(10.)
                .border(1., Color::srgb(0x2563EB))
                .child(
                    text(lens_label.clone())
                        .grow(1.)
                        .shrink()
                        .min_w(0.)
                        .font(inter_style(11.8, 550.))
                        .color(Color::srgb(0x93C5FD))
                        .truncate(),
                )
                .child({
                    let scheme = glass_scheme();
                    let mut lens_glass = s.glass.group("lens-clear-glass");
                    let btn =
                        rusty_glass::components::Button::new(&scheme, "btn-clear-lens", "Clear")
                            .size(rusty_glass::components::Size::ExtraSmall)
                            .on_press(|s: &mut CompanionState| s.clear_lens())
                            .el(&mut lens_glass);
                    lens_glass.el(row().child(btn))
                }),
        );
    }
    if s.live_status.running && !s.live_status.thinking_text.is_empty() {
        panel = panel.child(
            text(format!("Thinking  Â·  {}", s.live_status.thinking_text))
                .font(inter_style(13., 500.))
                .color(text_primary())
                .truncate(),
        );
    }
    if let Some(msg) = message {
        panel = panel.child(
            text(msg.clone())
                .font(inter_style(12., 450.))
                .color(text_muted())
                .truncate(),
        );
    }
    panel.child(
        top_row
            .px(12.)
            .py(12.)
            .fill(bg_surface())
            .radius(18.)
            .border(1., border_strong()),
    )
}

pub(super) fn build_timeline_pane(s: &CompanionState, _k: &Kit) -> El {
    let selected = s
        .selected_run_id
        .as_deref()
        .and_then(|id| s.runs.iter().find(|r| r.run_id == id))
        .or_else(|| s.runs.last());

    let Some(run) = selected else {
        return col()
            .grow(1.)
            .w_full()
            .center()
            .gap(12.)
            .child(crate::art::light(460., 1.))
            .child(
                text("What can I do for you?")
                    .font(inter_style(25., 560.))
                    .color(text_primary()),
            )
            .child(field_label(&format!(
                "Type below or press {} to speak.",
                s.cfg_snapshot.hotkeys.toggle_notch
            )));
    };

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
        .pl(28.)
        .pr(196.)
        .py(20.)
        .gap(8.)
        .items_center()
        .child(
            col()
                .grow(1.)
                .shrink()
                .min_w(0.)
                .gap(6.)
                .child(
                    text(run.goal.clone())
                        .font(inter_style(20., 600.).lh(26.))
                        .color(text_primary())
                        .truncate(),
                )
                .child(
                    text(format!(
                        "{}   Â·   {}   Â·   {:.2} s",
                        state,
                        shown_model,
                        run.total_ms.unwrap_or(0) as f64 / 1000.
                    ))
                    .font(inter_style(12., 450.))
                    .color(text_dim()),
                ),
        )
        .child({
            let scheme = glass_scheme();
            let mut hdr_glass = s.glass.group("timeline-header-actions");
            let details_btn = rusty_glass::components::Button::new(
                &scheme,
                "details",
                if s.details { "Summary" } else { "Details" },
            )
            .size(rusty_glass::components::Size::ExtraSmall)
            .checked(s.details)
            .on_press(|s: &mut CompanionState| s.details = !s.details)
            .el(&mut hdr_glass);
            let copy_md_btn = rusty_glass::components::Button::new(&scheme, "copy-md", "Copy")
                .icon(&ICON_COPY)
                .size(rusty_glass::components::Size::ExtraSmall)
                .on_press(move |s: &mut CompanionState| {
                    if let Some(r) = s.runs.iter().find(|r| r.run_id == run_id) {
                        s.copy_text(&r.to_markdown(), "Markdown");
                    }
                })
                .el(&mut hdr_glass);
            let copy_json_btn = rusty_glass::components::Button::new(&scheme, "copy-json", "JSON")
                .size(rusty_glass::components::Size::ExtraSmall)
                .on_press(move |s: &mut CompanionState| {
                    if let Some(r) = s.runs.iter().find(|r| r.run_id == json_id) {
                        s.copy_text(&r.to_json_pretty(), "JSON");
                    }
                })
                .el(&mut hdr_glass);
            hdr_glass.el(row()
                .gap(6.0)
                .items_center()
                .child(details_btn)
                .child(copy_md_btn)
                .child(copy_json_btn))
        });

    let mut feed = col().w_full().px(24.0).py(16.0).gap(10.0);
    for (idx, ev) in run.events.iter().enumerate().rev() {
        if !s.details {
            let (label, body) = match ev.kind {
                TraceEventKind::RunStarted => ("You", ev.content.trim_start_matches("Goal: ")),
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
            let mut item = row()
                .w_full()
                .gap(18.)
                .px(6.)
                .py(16.)
                .border_sides([1., 0., 0., 0.], border_subtle())
                .child(
                    text(label)
                        .w(65.)
                        .font(inter_style(13., 550.).lh(21.))
                        .color(text_dim()),
                )
                .child(
                    text(body.to_owned())
                        .grow(1.)
                        .shrink()
                        .min_w(0.)
                        .wrap()
                        .font(inter_style(14., 450.).lh(21.))
                        .color(text_primary()),
                );
            if let Some(ms) = ev.duration_ms {
                item = item.child(
                    text(format!("{ms} ms"))
                        .font(inter_style(11., 450.).lh(21.))
                        .color(text_dim()),
                );
            }
            feed = feed.child(item);
            continue;
        }
        let (accent, tag) = match ev.kind {
            TraceEventKind::ContextHandoff => (text_primary(), "HANDOFF"),
            TraceEventKind::ReadinessCheck => (text_muted(), "READY"),
            TraceEventKind::LocalDecision => (text_primary(), "LOCAL"),
            TraceEventKind::WordSteer | TraceEventKind::UserUtterance => {
                (text_primary(), "3-WORD STEER")
            }
            TraceEventKind::DomChangeSteer => (text_primary(), "DOM EVENT"),
            TraceEventKind::DomSnapshot => (text_muted(), "UIA DOM"),
            TraceEventKind::ModelThought => (text_primary(), "THOUGHT"),
            TraceEventKind::StreamAction => (text_primary(), "STREAM"),
            TraceEventKind::ToolCall => (text_primary(), "TOOL CALL"),
            TraceEventKind::ToolResult => (text_primary(), "RESULT"),
            TraceEventKind::Verification => (text_primary(), "VERIFY"),
            TraceEventKind::LensSelection => (text_primary(), "LENS"),
            TraceEventKind::Error => (text_primary(), "ERROR"),
            TraceEventKind::RunCompleted => (text_primary(), "COMPLETED"),
            TraceEventKind::RunCancelled => (text_primary(), "CANCELLED"),
            _ => (text_muted(), "INFO"),
        };

        let event_id = ev.id.clone();
        let copy_lbl = format!("Step {} {}", ev.step, tag);
        let time_str = ev.timestamp.format("%H:%M:%S%.3f").to_string();

        let mut card_inner = col()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .px(14.0)
            .py(11.0)
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .items_center()
                    .child(pill_badge(&format!("S{} Â· {}", ev.step, tag), accent))
                    .child(
                        text(ev.title.clone())
                            .font(inter_style(13.0, 600.0).lh(17.0))
                            .color(text_primary())
                            .truncate()
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0),
                    )
                    .child(
                        text(match ev.duration_ms {
                            Some(ms) => format!("{}ms Â· {}", ms, time_str),
                            None => time_str,
                        })
                        .font(inter_style(11.0, 400.0).lh(14.0))
                        .color(text_dim()),
                    )
                    .child(
                        Button::new("Copy")
                            .variant(ButtonVariant::GhostMuted)
                            .control_size(ControlSize::Small)
                            .on_press(move |s: &mut CompanionState| {
                                if let Some(ev) = s
                                    .runs
                                    .iter()
                                    .flat_map(|r| &r.events)
                                    .find(|e| e.id == event_id)
                                {
                                    s.copy_text(&ev.to_markdown(), &copy_lbl);
                                }
                            })
                            .build(_k)
                            .key(format!("copy-ev-{idx}")),
                    ),
            );

        if let Some(ref args) = ev.tool_args {
            let pretty = serde_json::to_string_pretty(args).unwrap_or_default();
            card_inner = card_inner.child(code_block(&pretty, text_primary()));
        }

        if !ev.content.trim().is_empty() {
            let is_code = matches!(
                ev.kind,
                TraceEventKind::DomSnapshot | TraceEventKind::DomChangeSteer
            );
            if is_code {
                card_inner = card_inner.child(code_block(ev.content.trim(), text_muted()));
            } else {
                card_inner = card_inner.child(
                    text(ev.content.trim().to_string())
                        .font(inter_style(12.5, 400.0).lh(18.0))
                        .color(text_primary().alpha(0.9))
                        .wrap(),
                );
            }
        }

        let card = row()
            .key(format!("ev-card-{}", ev.id))
            .w_full()
            .radius(9.0)
            .fill(bg_surface())
            .border(1.0, border_subtle())
            .clip_rounded(9.0)
            .child(card_inner);

        feed = feed.child(card);
    }

    col()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .w_full()
        .child(header)
        .child(
            el().grow(1.0)
                .shrink()
                .min_h(0.0)
                .w_full()
                .child(feed.w_full().h_full().scroll(ScrollSpec::default()))
                .child(
                    rusty_glass::scroll_edge(rusty_glass::Edge::Top, bg_void(), 36.0, 0.0).pin(
                        Some(0.0),
                        Some(0.0),
                        Some(0.0),
                        None,
                    ),
                ),
        )
}
