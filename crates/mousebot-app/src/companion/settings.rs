use super::theme::*;
use super::welcome::voice_setup;
use super::widgets::*;
use super::*;

pub(super) fn build_models_pane(s: &CompanionState, k: &Kit) -> El {
    let active_provider = s
        .providers
        .iter()
        .find(|p| p.kind == s.cfg_snapshot.provider);
    let provider_models: Vec<ModelInfo> = active_provider
        .map(|p| p.models.clone())
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| fallback_models(&s.cfg_snapshot.provider));
    let supported_efforts: Vec<ReasoningEffort> = if s.cfg_snapshot.provider.is_byok() {
        Vec::new()
    } else {
        provider_models
            .iter()
            .find(|m| m.id == s.cfg_snapshot.model)
            .map(|m| {
                m.supported_efforts
                    .iter()
                    .filter_map(|e| ReasoningEffort::from_str_loose(e))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(|| {
                active_provider
                    .map(|p| {
                        p.effort_levels
                            .iter()
                            .filter_map(|e| ReasoningEffort::from_str_loose(e))
                            .collect()
                    })
                    .unwrap_or_else(|| {
                        vec![
                            ReasoningEffort::Low,
                            ReasoningEffort::Medium,
                            ReasoningEffort::High,
                            ReasoningEffort::XHigh,
                        ]
                    })
            })
    };
    let effort_labels: Vec<&'static str> = supported_efforts.iter().map(|e| e.label()).collect();
    let effort_idx = supported_efforts
        .iter()
        .position(|e| *e == s.cfg_snapshot.reasoning_effort)
        .unwrap_or(0);

    let scheme = glass_scheme();
    let switch_ground = rusty_glass::components::Ground::solid(
        &scheme,
        &s.glass,
        rusty_glass::material3::Fill {
            color: bg_surface(),
            ink: text_primary(),
        },
    );

    let mut hdr_glass = s.glass.group("settings-header");
    let discover_btn = rusty_glass::components::Button::new(
        &scheme,
        "btn-discover",
        if s.discovering_providers {
            "Discovering..."
        } else {
            "Refresh models"
        },
    )
    .size(rusty_glass::components::Size::Small)
    .disabled(s.discovering_providers)
    .on_press(|s: &mut CompanionState| s.trigger_provider_discovery(true))
    .el(&mut hdr_glass);
    let save_btn = rusty_glass::components::Button::new(&scheme, "btn-save", "Save")
        .size(rusty_glass::components::Size::Small)
        .color(rusty_glass::material3::Role::Primary)
        .on_press(|s: &mut CompanionState| s.commit_config(true))
        .el(&mut hdr_glass);

    let header = row()
        .w_full()
        .items_center()
        .justify_between()
        .child(
            col()
                .gap(2.0)
                .child(
                    text("Settings")
                        .font(inter_style(17.0, 600.0).lh(22.0))
                        .color(text_primary()),
                )
                .child(
                    text("Choose how MouseBot works on this computer.")
                        .font(inter_style(12.5, 400.0).lh(17.0))
                        .color(text_muted()),
                ),
        )
        .child(hdr_glass.el(row().gap(8.0).child(discover_btn).child(save_btn)));

    // Active Provider chips (lightweight Material pills — keeps GPU fast & obeys DESIGN.md)
    let mut prov_chips = row().w_full().flex_wrap().gap(6.0);
    for p in ProviderKind::all() {
        let active = s.cfg_snapshot.provider == *p;
        let pk = p.clone();
        prov_chips = prov_chips.child(
            row()
                .key(format!("prov-{}", p.id()))
                .px(11.0)
                .py(6.0)
                .radius(999.0)
                .fill(if active {
                    text_primary().alpha(0.14)
                } else {
                    bg_elevated()
                })
                .border(
                    1.0,
                    if active {
                        text_primary().alpha(0.55)
                    } else {
                        border_subtle()
                    },
                )
                .hover(bg_hover())
                .on_press(move |s: &mut CompanionState| {
                    let id = s.cfg_snapshot.account_id(&pk);
                    s.choose_account(pk.clone(), id);
                })
                .child(
                    text(p.short_name())
                        .font(inter_style(12.0, if active { 600.0 } else { 400.0 }).lh(15.0))
                        .color(if active { text_primary() } else { text_muted() }),
                ),
        );
    }

    // Quick-pick models for active provider (lightweight Material pills)
    let mut model_chips = row().w_full().flex_wrap().gap(6.0);
    for m in provider_models.iter().take(36) {
        let selected = s.cfg_snapshot.model == m.id;
        let mid = m.id.clone();
        let sup_effs = m.supported_efforts.clone();
        model_chips = model_chips.child(
            row()
                .key(format!("mod-{}", m.id))
                .px(10.0)
                .py(5.0)
                .radius(999.0)
                .fill(if selected { bg_hover() } else { bg_code() })
                .border(
                    1.0,
                    if selected {
                        text_primary().alpha(0.6)
                    } else {
                        border_subtle()
                    },
                )
                .hover(bg_hover())
                .on_press(move |s: &mut CompanionState| {
                    s.cfg_snapshot.model = mid.clone();
                    s.model_edit = TextEdit::new(&mid);
                    if !sup_effs.is_empty()
                        && !sup_effs.iter().any(|e| {
                            e.eq_ignore_ascii_case(s.cfg_snapshot.reasoning_effort.as_str())
                        })
                    {
                        if let Some(first) = sup_effs
                            .first()
                            .and_then(|e| ReasoningEffort::from_str_loose(e))
                        {
                            s.cfg_snapshot.reasoning_effort = first;
                        }
                    }
                    s.commit_config(true);
                    s.prewarm_selected_provider();
                })
                .child(
                    text(m.name.clone())
                        .font(inter_style(11.5, if selected { 600.0 } else { 400.0 }).lh(14.0))
                        .color(if selected {
                            text_primary()
                        } else {
                            text_muted()
                        }),
                ),
        );
    }

    let active_card = section_card(
        "Model",
        col()
            .w_full()
            .gap(12.0)
            .child(prov_chips)
            .child(accounts::picker(s, k, &s.cfg_snapshot.provider, "model"))
            .child(
                row()
                    .w_full()
                    .gap(12.0)
                    .items_center()
                    .child(
                        col()
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0)
                            .gap(4.0)
                            .child(field_label("Model ID"))
                            .child(
                                TextInput::new(&s.model_edit)
                                    .width(None)
                                    .on_edit(|s: &mut CompanionState| &mut s.model_edit)
                                    .on_blur(|s: &mut CompanionState, _| {
                                        s.commit_config(true);
                                        s.prewarm_selected_provider();
                                    })
                                    .build(k)
                                    .label("Model ID"),
                            ),
                    )
                    .child(if !effort_labels.is_empty() {
                        let choices = supported_efforts.clone();
                        let current_label = effort_labels.get(effort_idx).copied().unwrap_or("Low");
                        let mut effort_group = s.glass.group("effort-menu-group");
                        let opener = rusty_glass::components::Button::new(
                            &scheme,
                            "btn-effort-menu",
                            format!("Effort · {current_label}"),
                        )
                        .size(rusty_glass::components::Size::Small)
                        .on_press(|s: &mut CompanionState| {
                            s.effort_menu_open = !s.effort_menu_open
                        });
                        let mut menu = rusty_glass::components::Menu::new(
                            &scheme,
                            "effort-menu",
                            opener,
                            s.effort_menu_open,
                        )
                        .width(180.0);
                        for (idx, lbl) in effort_labels.iter().enumerate() {
                            menu = menu.item(
                                rusty_glass::components::MenuItem::new(*lbl)
                                    .checked(idx == effort_idx),
                            );
                        }
                        let menu_el = menu
                            .on_choose(move |s: &mut CompanionState, idx: usize, _| {
                                s.effort_menu_open = false;
                                if let Some(&eff) = choices.get(idx) {
                                    s.cfg_snapshot.reasoning_effort = eff;
                                    s.commit_config(true);
                                    s.prewarm_selected_provider();
                                }
                            })
                            .on_dismiss(|s: &mut CompanionState| s.effort_menu_open = false)
                            .el(&mut effort_group);
                        col()
                            .gap(4.0)
                            .child(field_label("Reasoning Effort"))
                            .child(effort_group.el(row().child(menu_el)))
                    } else {
                        el()
                    }),
            )
            .child(model_chips)
            .child(if s.cfg_snapshot.provider.is_byok() {
                build_byok_config_section(s, k)
            } else if let Some(p) = s
                .providers
                .iter()
                .find(|p| p.kind == s.cfg_snapshot.provider)
            {
                row()
                    .gap(12.)
                    .items_center()
                    .child(accounts::controls(s, p, k, "selected"))
                    .child(field_label(s.connection_note.as_deref().unwrap_or(
                        if p.signed_in == Some(true) {
                            p.account_email
                                .as_deref()
                                .unwrap_or("Signed in and ready on this computer.")
                        } else if p.signed_in == Some(false) {
                            "Sign in to connect your account."
                        } else if p.installed {
                            "Installed. Manage access in the provider window."
                        } else if crate::dependencies::package(&p.kind).is_some() {
                            crate::dependencies::INSTALL_NOTE
                        } else {
                            "Follow the setup guide, then refresh models."
                        },
                    )))
            } else {
                el()
            }),
    );

    // Subscription CLI roster table (aligned fixed columns, zero overlap)
    let mut roster = col().w_full().gap(6.0);
    for p in &s.providers {
        let badge_color = if p.installed {
            text_primary()
        } else {
            text_dim()
        };
        roster = roster.child(
            row()
                .key(format!("roster-{}", p.id))
                .w_full()
                .px(12.0)
                .py(9.0)
                .radius(7.0)
                .fill(bg_code())
                .border(1.0, border_subtle())
                .items_center()
                .gap(12.0)
                .child(
                    text(
                        s.cfg_snapshot
                            .account(&p.kind)
                            .map(|a| format!("{} Â· {}", p.short_label, a.name))
                            .unwrap_or_else(|| p.label.clone()),
                    )
                    .font(inter_style(12.5, 500.0).lh(16.0))
                    .color(text_primary())
                    .w(168.0)
                    .truncate(),
                )
                .child(row().w(86.0).child(pill_badge(
                    if p.kind.is_byok() {
                        "Built in"
                    } else if p.signed_in == Some(true) {
                        "Signed in"
                    } else if p.installed {
                        "Installed"
                    } else {
                        "Optional"
                    },
                    badge_color,
                )))
                .child(
                    text(format!(
                        "{}  Â·  {} model{}",
                        p.protocol,
                        p.models.len(),
                        if p.models.len() == 1 { "" } else { "s" }
                    ))
                    .font(inter_style(11.5, 400.).lh(15.))
                    .color(text_muted())
                    .truncate()
                    .grow(1.)
                    .shrink()
                    .min_w(0.),
                )
                .child(accounts::controls(s, p, k, "roster")),
        );
    }
    let roster_card = col()
        .w_full()
        .gap(14.)
        .child(accounts::panel(s, k))
        .child(section_card(
            "Provider availability",
            col()
                .w_full()
                .gap(10.)
                .child(field_label(s.connection_note.as_deref().unwrap_or(
                    "Access applies to the selected account for each provider.",
                )))
                .child(roster),
        ));

    // Microphone & Always-On Voice selector card
    let mut mic_group = s.glass.group("settings-mics");
    let mut mic_chips = row().w_full().flex_wrap().gap(6.0);
    let default_selected = self_mic_matches(&s.cfg_snapshot.voice.input_device, None);
    mic_chips = mic_chips.child(
        rusty_glass::components::Button::new(&scheme, "mic-default", "System default")
            .size(rusty_glass::components::Size::ExtraSmall)
            .checked(default_selected)
            .on_press(|s: &mut CompanionState| s.select_microphone(None))
            .el(&mut mic_group),
    );
    for (idx, dev) in s.input_devices.iter().enumerate() {
        let selected = self_mic_matches(&s.cfg_snapshot.voice.input_device, Some(dev.as_str()));
        let dev_clone = dev.clone();
        mic_chips = mic_chips.child(
            rusty_glass::components::Button::new(&scheme, &format!("mic-dev-{idx}"), dev)
                .size(rusty_glass::components::Size::ExtraSmall)
                .checked(selected)
                .on_press(move |s: &mut CompanionState| {
                    s.select_microphone(Some(dev_clone.clone()))
                })
                .el(&mut mic_group),
        );
    }
    let mic_chips = mic_group.el(mic_chips);

    let mic_level_pct = (s.voice_ui.rms_level * 1800.0).clamp(4.0, 140.0);
    let voice_card = section_card(
        "Microphone",
        col()
            .w_full()
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(10.0)
                    .child(
                        row()
                            .gap(8.0)
                            .items_center()
                            .child(pill_badge(
                                if s.voice_ui.listening { "ALWAYS ON" } else { "MUTED" },
                                if s.voice_ui.listening { text_primary() } else { text_primary() },
                            ))
                            .child(
                                text(if s.voice_ui.mic_name.is_empty() {
                                    "Waiting for microphone...".to_string()
                                } else {
                                    format!("Active: {}", s.voice_ui.mic_name)
                                })
                                .font(inter_style(12.0, 500.0).lh(15.0))
                                .color(text_primary())
                                .truncate(),
                            )
                            .child(
                                row()
                                    .w(140.0)
                                    .h(6.0)
                                    .radius(3.0)
                                    .fill(bg_code())
                                    .border(1.0, border_subtle())
                                    .clip_rounded(3.0)
                                    .child(el().w(mic_level_pct).h_full().fill(text_primary())),
                            ),
                    )
                    .child({
                        let mut refresh_glass = s.glass.group("mic-refresh-glass");
                        let btn = rusty_glass::components::Button::new(&scheme, "btn-refresh-mics", "Refresh")
                            .size(rusty_glass::components::Size::ExtraSmall)
                            .on_press(|s: &mut CompanionState| s.refresh_microphones())
                            .el(&mut refresh_glass);
                        refresh_glass.el(row().child(btn))
                    }),
            )
            .child(mic_chips)
            .child(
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
                                text("Speech model")
                                    .font(inter_style(13.0, 500.0).lh(16.0))
                                    .color(text_primary()),
                            )
                            .child(
                                text("Cohere Transcribe 2 Nano (14 languages, recommended â€” ~2x faster & half the errors of Moonshine), Moonshine Medium (EN), or GigaAM v4 (RU+EN). All run locally.")
                                    .font(inter_style(11.5, 400.0).lh(15.0))
                                    .color(text_dim())
                                    .wrap(),
                            ),
                    )
                    .child(
                        SegmentedControl::new(
                            &SpeechModel::ALL.map(SpeechModel::languages),
                            SpeechModel::ALL.iter().position(|m| *m == s.speech_model),
                        )
                        .key("seg-speech-model")
                        .fit()
                        .on_pick(|s: &mut CompanionState, idx: usize, _| s.choose_speech_model(SpeechModel::ALL[idx]))
                        .build(k),
                    ),
            )
            .child(toggle_row(
                "Listen on startup",
                "The shortcut toggles listening. Stop cancels the task.",
                s.cfg_snapshot.voice.always_listening,
                "sw-always-listen",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.voice.always_listening = !s.cfg_snapshot.voice.always_listening;
                    if s.cfg_snapshot.voice.always_listening {
                        if let Some(ref deps) = s.deps {
                            deps.voice.start_listening();
                        }
                    } else if let Some(ref deps) = s.deps {
                        deps.voice.stop_listening();
                    }
                    s.commit_config(true);
                },
                &switch_ground,
            ))
            .child(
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
                                text("Unload speech model when idle")
                                    .font(inter_style(13.0, 500.0).lh(16.0))
                                    .color(text_primary()),
                            )
                            .child(
                                text("Frees local STT RAM after inactivity and reloads automatically when you press the shortcut.")
                                    .font(inter_style(11.5, 400.0).lh(15.0))
                                    .color(text_dim())
                                    .wrap(),
                            ),
                    )
                    .child({
                        const IDLE_SECS: [u64; 5] = [0, 60, 300, 900, 1800];
                        let idle_idx = IDLE_SECS
                            .iter()
                            .position(|&v| v == s.cfg_snapshot.voice.idle_unload_secs)
                            .unwrap_or(2);
                        SegmentedControl::new(&["Never", "1m", "5m", "15m", "30m"], Some(idle_idx))
                            .key("seg-voice-idle-unload")
                            .fit()
                            .on_pick(|s: &mut CompanionState, idx: usize, _| {
                                s.cfg_snapshot.voice.idle_unload_secs = IDLE_SECS[idx];
                                s.commit_config(true);
                                if let Some(ref deps) = s.deps {
                                    deps.voice.reload(s.cfg_snapshot.voice.clone());
                                }
                            })
                            .build(k)
                    }),
            ),
    );

    // Clean Controls card (NO BYOK keys here â€” BYOK lives in OpenAI / Anthropic / Gemini under Model!)
    let notch_mode_idx = match s.cfg_snapshot.notch_mode {
        NotchMode::Compact => 0,
        NotchMode::Detailed => 1,
    };
    let toggles_card = section_card(
        "Controls",
        col()
            .w_full()
            .gap(10.0)
            .child(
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
                                text("Notch style")
                                    .font(inter_style(13.0, 500.0).lh(16.0))
                                    .color(text_primary()),
                            )
                            .child(
                                text("Compact monotone pill with expandable/hideable output drawer, or Full Detailed HUD. Click the notch to switch anytime.")
                                    .font(inter_style(11.5, 400.0).lh(15.0))
                                    .color(text_dim())
                                    .wrap(),
                            ),
                    )
                    .child(
                        SegmentedControl::new(&["Compact", "Detailed"], Some(notch_mode_idx))
                            .key("seg-notch-mode")
                            .fit()
                            .on_pick(|s: &mut CompanionState, idx: usize, _| {
                                s.cfg_snapshot.notch_mode = if idx == 0 {
                                    NotchMode::Compact
                                } else {
                                    NotchMode::Detailed
                                };
                                s.commit_config(true);
                                crate::notch::wake();
                            })
                            .build(k),
                    ),
            )
            .child(toggle_row(
                "Hide notch",
                &format!("Keep the top notch off screen. Shortcuts, the {TRAY} icon and Esc to stop still work."),
                s.cfg_snapshot.hide_notch,
                "sw-hide-notch",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.hide_notch = !s.cfg_snapshot.hide_notch;
                    s.commit_config(true);
                },
                &switch_ground,
            ))
            .child(toggle_row(
                &format!("Close to {TRAY}"),
                &format!("Closing the window hides it to the {TRAY} while keeping the Dynamic Notch and shortcuts active."),
                s.cfg_snapshot.close_to_tray,
                "sw-close-tray",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.close_to_tray = !s.cfg_snapshot.close_to_tray;
                    s.commit_config(true);
                },
                &switch_ground,
            ))
            .child(toggle_row(
                "Start with Windows",
                "Launch quietly in the background (notch + tray) when you sign in to Windows.",
                s.cfg_snapshot.launch_at_startup,
                "sw-launch-startup",
                |s: &mut CompanionState| {
                    let next = !s.cfg_snapshot.launch_at_startup;
                    match crate::startup::set_launch_at_startup(next) {
                        Ok(()) => {
                            s.cfg_snapshot.launch_at_startup = next;
                            s.commit_config(true);
                            s.toast = Some(if next {
                                "Will launch quietly in the background when Windows starts".into()
                            } else {
                                "Removed from Windows startup".into()
                            });
                        }
                        Err(e) => {
                            s.toast = Some(format!("Startup setting failed: {e:#}"));
                        }
                    }
                },
                &switch_ground,
            ))
            .child(toggle_row("Live typing", "Start after three words while typing", s.live_word_steer,
                "sw-3word", |s| s.live_word_steer = !s.live_word_steer, &switch_ground))
            .child(toggle_row(
                "Show agent cursor",
                "Show the current action beside the agent pointer.",
                s.cfg_snapshot.animate_cursor,
                "sw-cursor",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.animate_cursor = !s.cfg_snapshot.animate_cursor;
                    s.commit_config(true);
                },
                &switch_ground,
            ))
            .child(toggle_row(
                "Follow screen changes",
                "Watch for changes during a task.",
                s.cfg_snapshot.dom_event_steering,
                "sw-dom",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.dom_event_steering = !s.cfg_snapshot.dom_event_steering;
                    s.commit_config(true);
                },
                &switch_ground,
            ))
            .child(toggle_row(
                "Mouse override",
                "Cancel when you move the mouse quickly during a glide.",
                s.cfg_snapshot.human_override_enabled,
                "sw-override",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.human_override_enabled = !s.cfg_snapshot.human_override_enabled;
                    s.commit_config(true);
                },
                &switch_ground,
            ))
            .child(toggle_row(
                "Stream actions incrementally",
                "Dispatch validated actions as tokens arrive instead of waiting for full replies.",
                s.cfg_snapshot.streaming_execution,
                "sw-stream-exec",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.streaming_execution = !s.cfg_snapshot.streaming_execution;
                    s.commit_config(true);
                },
                &switch_ground,
            ))
            .child(toggle_row(
                "Pointer-independent mode",
                "Never move the real Windows cursor; explain if a gesture needs foreground pointer.",
                s.cfg_snapshot.pointer_independent_mode,
                "sw-ptr-indep",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.pointer_independent_mode = !s.cfg_snapshot.pointer_independent_mode;
                    s.commit_config(true);
                },
                &switch_ground,
            ))
            .child(toggle_row(
                "Numbered screenshot badges (Set-of-Mark)",
                "Stamp #1-#48 badges onto model fallback screenshots so fast models click accurately.",
                s.cfg_snapshot.set_of_mark_enabled,
                "sw-som",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.set_of_mark_enabled = !s.cfg_snapshot.set_of_mark_enabled;
                    s.commit_config(true);
                },
                &switch_ground,
            ))
            .child(toggle_row(
                "Bypass action permissions",
                "Skip confirmation popups before sending, posting, commenting, or deleting. When off, a dark monotone popup asks by click or voice (\"Yes\" / \"No\").",
                !s.cfg_snapshot.confirm_dialog_enabled,
                "sw-confirm-dlg",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.confirm_dialog_enabled = !s.cfg_snapshot.confirm_dialog_enabled;
                    s.commit_config(true);
                },
                &switch_ground,
            ))
            .child(toggle_row(
                "Track network health",
                "Detect weak or offline internet and distinguish it from slow AI providers.",
                s.cfg_snapshot.network_health_monitoring,
                "sw-net-health",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.network_health_monitoring = !s.cfg_snapshot.network_health_monitoring;
                    s.commit_config(true);
                },
                &switch_ground,
            ))
            .child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(12.0)
                    .child(
                        text(
                            s.network_summary
                                .clone()
                                .or_else(|| s.live_status.network_badge.clone())
                                .unwrap_or_else(|| "Internet health Â· ready to check".into()),
                        )
                        .font(inter_style(11.5, 450.0).lh(15.0))
                        .color(if s.live_status.network_badge.is_some() {
                            Color::srgb(0xFBBF24)
                        } else {
                            text_muted()
                        }),
                    )
                    .child({
                        let mut net_glass = s.glass.group("net-check-glass");
                        let btn = rusty_glass::components::Button::new(
                            &scheme,
                            "btn-check-network",
                            if s.network_checking { "Checking…" } else { "Check network" },
                        )
                        .size(rusty_glass::components::Size::ExtraSmall)
                        .disabled(s.network_checking)
                        .on_press(|s: &mut CompanionState| s.check_network_now())
                        .el(&mut net_glass);
                        net_glass.el(row().child(btn))
                    }),
            )
            .child(toggle_row(
                "Context speech correction",
                "Normalize app & channel names from screen context without changing dictated text.",
                s.cfg_snapshot.voice.contextual_correction,
                "sw-ctx-corr",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.voice.contextual_correction =
                        !s.cfg_snapshot.voice.contextual_correction;
                    s.commit_config(true);
                },
                &switch_ground,
            ))
            .child(
                row()
                    .w_full()
                    .pt(8.0)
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
                                text("Saved memory & history")
                                    .font(inter_style(13.0, 500.0).lh(16.0))
                                    .color(text_primary()),
                            )
                            .child(
                                text("Wipe local scratchpad, long-term memory, recent tabs, and session logs, and start a fresh context.")
                                    .font(inter_style(11.5, 400.0).lh(15.0))
                                    .color(text_dim())
                                    .wrap(),
                            ),
                    )
                    .child({
                        let mut mem_glass = s.glass.group("clear-memory-glass");
                        let btn = rusty_glass::components::Button::new(&scheme, "btn-clear-memory", "Clear memory")
                            .size(rusty_glass::components::Size::ExtraSmall)
                            .on_press(|s: &mut CompanionState| s.clear_memory())
                            .el(&mut mem_glass);
                        mem_glass.el(row().child(btn))
                    }),
            )
            .child(
                row()
                    .w_full()
                    .pt(8.0)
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
                                text("Microphone shortcut")
                                    .font(inter_style(13.0, 500.0).lh(16.0))
                                    .color(text_primary()),
                            )
                            .child(
                                text(
                                    s.hotkey_error
                                        .clone()
                                        .unwrap_or_else(|| {
                                            if s.recording_hotkey {
                                                "Press Ctrl/Alt/Shift + key now (Esc to cancel)".into()
                                            } else if s.deps.is_some() && !crate::notch::registered() {
                                                "Current shortcut unavailable â€” record a new one".into()
                                            } else {
                                                "Click Record or click the bottom-left shortcut badge anytime".into()
                                            }
                                        }),
                                )
                                .font(inter_style(11.5, 400.0).lh(15.0))
                                .color(text_dim()),
                            ),
                    )
                    .child(
                        row()
                            .gap(8.0)
                            .items_center()
                            .child(pill_badge(
                                if s.recording_hotkey {
                                    "Listening for keysâ€¦"
                                } else {
                                    &s.cfg_snapshot.hotkeys.toggle_notch
                                },
                                text_primary(),
                            ))
                            .child({
                                let mut hk_glass = s.glass.group("hotkey-record-glass");
                                let mut hk_btn = rusty_glass::components::Button::new(
                                    &scheme,
                                    "btn-record-hotkey",
                                    if s.recording_hotkey { "Cancel" } else { "Record shortcut" },
                                )
                                .size(rusty_glass::components::Size::Small)
                                .on_press(|s: &mut CompanionState| s.start_recording_hotkey());
                                if s.recording_hotkey {
                                    hk_btn = hk_btn.color(rusty_glass::material3::Role::Secondary);
                                }
                                let hk_el = hk_btn.el(&mut hk_glass);
                                hk_glass.el(row().child(hk_el))
                            }),
                    ),
            ),
    );

    col()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .w_full()
        .px(24.0)
        .py(20.0)
        .gap(16.0)
        .scroll(ScrollSpec::default())
        .child(header)
        .child(
            rusty_glass::components::LiquidTabs::new(
                &scheme,
                "settings-section",
                "Settings",
                s.settings_page,
            )
            .item("Model")
            .item("Voice")
            .item("Controls")
            .item("Providers")
            .item("Updates")
            .on_choose(&s.glass, |s: &mut CompanionState, page, _| {
                s.settings_page = page;
            }),
        )
        .child(match s.settings_page {
            1 => col()
                .w_full()
                .gap(16.)
                .child(voice_card)
                .child(voice_setup(s, k))
                .child({
                    let mut rev_glass = s.glass.group("review-setup-glass");
                    let rev_btn = rusty_glass::components::Button::new(
                        &scheme,
                        "review-setup",
                        "Review setup",
                    )
                    .size(rusty_glass::components::Size::Small)
                    .on_press(|s: &mut CompanionState| {
                        s.intro_seconds = 3.;
                        s.setup_page = Some(0);
                    })
                    .el(&mut rev_glass);
                    rev_glass.el(row().child(rev_btn))
                }),
            2 => toggles_card,
            3 => roster_card,
            4 => {
                let ready = crate::updates::ready();
                let busy = s.live_status.running
                    || s.voice_ui.listening
                    || s.test_running
                    || s.connecting.is_some()
                    || s.installing.is_some();
                let mut upd_glass = s.glass.group("updates-action-glass");
                let upd_btn = rusty_glass::components::Button::new(
                    &scheme,
                    "check-updates",
                    if ready {
                        "Install and restart"
                    } else {
                        "Check now"
                    },
                )
                .size(rusty_glass::components::Size::Small)
                .color(rusty_glass::material3::Role::Primary)
                .disabled(s.checking || (ready && busy))
                .on_press(|s: &mut CompanionState| {
                    if crate::updates::ready() {
                        s.restart_for_update()
                    } else {
                        s.check_updates()
                    }
                })
                .el(&mut upd_glass);
                section_card(
                    concat!("MouseBot  ·  ", env!("CARGO_PKG_VERSION")),
                    col()
                        .gap(14.)
                        .child(field_label(if s.checking {
                            "Checking GitHub…"
                        } else {
                            &s.update_status
                        }))
                        .child(field_label(if ready && busy {
                            "Finish your task and turn off the microphone to restart."
                        } else {
                            "Checks every six hours. Installed copies update when you quit."
                        }))
                        .child(upd_glass.el(row().child(upd_btn))),
                )
            }
            _ => active_card,
        })
        .child(field_label(s.toast.as_deref().unwrap_or("")))
}

/// Inline BYOK API Key + Base URL override + live "Test API" card rendered right inside
/// the OpenAI / Anthropic / Gemini provider area in Settings â†’ Model.
pub(super) fn build_byok_config_section(s: &CompanionState, k: &Kit) -> El {
    let (key_label, key_placeholder, url_placeholder, key_edit, url_edit, kind) =
        match s.cfg_snapshot.provider {
            ProviderKind::OpenAiByok => (
                "OpenAI API Key",
                "sk-...",
                "https://api.openai.com/v1 (optional proxy/compatible endpoint)",
                &s.openai_key_edit,
                &s.openai_url_edit,
                ProviderKind::OpenAiByok,
            ),
            ProviderKind::AnthropicByok => (
                "Anthropic API Key",
                "sk-ant-...",
                "https://api.anthropic.com (optional proxy/gateway URL)",
                &s.anthropic_key_edit,
                &s.anthropic_url_edit,
                ProviderKind::AnthropicByok,
            ),
            _ => (
                "Gemini API Key",
                "AIza...",
                "https://generativelanguage.googleapis.com (optional URL override)",
                &s.gemini_key_edit,
                &s.gemini_url_edit,
                ProviderKind::GeminiByok,
            ),
        };

    let key_input = match kind {
        ProviderKind::OpenAiByok => TextInput::new(key_edit)
            .secure()
            .width(None)
            .placeholder(key_placeholder)
            .on_edit(|s: &mut CompanionState| &mut s.openai_key_edit)
            .on_blur(|s: &mut CompanionState, _| s.commit_config(true))
            .build(k)
            .label(key_label),
        ProviderKind::AnthropicByok => TextInput::new(key_edit)
            .secure()
            .width(None)
            .placeholder(key_placeholder)
            .on_edit(|s: &mut CompanionState| &mut s.anthropic_key_edit)
            .on_blur(|s: &mut CompanionState, _| s.commit_config(true))
            .build(k)
            .label(key_label),
        _ => TextInput::new(key_edit)
            .secure()
            .width(None)
            .placeholder(key_placeholder)
            .on_edit(|s: &mut CompanionState| &mut s.gemini_key_edit)
            .on_blur(|s: &mut CompanionState, _| s.commit_config(true))
            .build(k)
            .label(key_label),
    };

    let url_input = match kind {
        ProviderKind::OpenAiByok => TextInput::new(url_edit)
            .width(None)
            .placeholder(url_placeholder)
            .on_edit(|s: &mut CompanionState| &mut s.openai_url_edit)
            .on_blur(|s: &mut CompanionState, _| s.commit_config(true))
            .build(k)
            .label("Base URL override"),
        ProviderKind::AnthropicByok => TextInput::new(url_edit)
            .width(None)
            .placeholder(url_placeholder)
            .on_edit(|s: &mut CompanionState| &mut s.anthropic_url_edit)
            .on_blur(|s: &mut CompanionState, _| s.commit_config(true))
            .build(k)
            .label("Base URL override"),
        _ => TextInput::new(url_edit)
            .width(None)
            .placeholder(url_placeholder)
            .on_edit(|s: &mut CompanionState| &mut s.gemini_url_edit)
            .on_blur(|s: &mut CompanionState, _| s.commit_config(true))
            .build(k)
            .label("Base URL override"),
    };

    let status_el = if let Some((ok, ref msg)) = s.byok_test_status {
        text(msg.clone())
            .font(inter_style(11.5, 500.0).lh(15.0))
            .color(if ok {
                Color::srgb(0x4ADE80)
            } else {
                Color::srgb(0xF87171)
            })
            .truncate()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
    } else {
        field_label("Keys and URL overrides save automatically on blur or Save.")
    };

    col()
        .w_full()
        .mt(4.0)
        .px(12.0)
        .py(12.0)
        .gap(10.0)
        .radius(8.0)
        .fill(bg_code())
        .border(1.0, border_subtle())
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .gap(4.0)
                        .child(field_label(key_label))
                        .child(key_input),
                )
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .gap(4.0)
                        .child(field_label("Base URL Override (Optional)"))
                        .child(url_input),
                ),
        )
        .child(if kind == ProviderKind::OpenAiByok {
            let scheme = glass_scheme();
            let mut preset_glass = s.glass.group("byok-presets-glass");
            let mut presets = row().w_full().flex_wrap().gap(6.0).items_center();
            presets = presets.child(field_label("Presets:"));
            for (label, url) in [
                ("OpenAI", ""),
                ("OpenRouter", "https://openrouter.ai/api/v1"),
                ("Ollama (Local)", "http://127.0.0.1:11434/v1"),
                ("LM Studio (Local)", "http://127.0.0.1:1234/v1"),
            ] {
                let active = s.openai_url_edit.text.trim().eq_ignore_ascii_case(url);
                let target_url = url.to_string();
                let btn = rusty_glass::components::Button::new(
                    &scheme,
                    &format!("byok-preset-{label}"),
                    label,
                )
                .size(rusty_glass::components::Size::ExtraSmall)
                .checked(active)
                .on_press(move |s: &mut CompanionState| {
                    s.openai_url_edit = TextEdit::new(&target_url);
                    s.commit_config(true);
                })
                .el(&mut preset_glass);
                presets = presets.child(btn);
            }
            preset_glass.el(presets)
        } else {
            row()
        })
        .child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child({
                    let scheme = glass_scheme();
                    let mut byok_glass = s.glass.group("byok-test-glass");
                    let test_btn = rusty_glass::components::Button::new(
                        &scheme,
                        "btn-test-byok",
                        if s.byok_testing {
                            "Testing…"
                        } else {
                            "Test API"
                        },
                    )
                    .size(rusty_glass::components::Size::ExtraSmall)
                    .color(rusty_glass::material3::Role::Primary)
                    .disabled(s.byok_testing)
                    .on_press(|s: &mut CompanionState| s.test_current_byok())
                    .el(&mut byok_glass);
                    byok_glass.el(row().child(test_btn))
                })
                .child(status_el),
        )
}
