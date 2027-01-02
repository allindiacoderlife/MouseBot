use gpui_liquid_glass::{
    ActionButton, ButtonStyle, Choice, Palette, Picker, Slider, Switch, Tabs,
    components::{bold, col, gap, row, text},
    gpui::{component::input::Input, prelude::*, *},
    surfaces::panel,
};
use mousebot_core::{NotchMode, ProviderKind, ReasoningEffort};
use mousebot_providers::{ModelInfo, ProviderStatus, discovery::fallback_models};

use super::GpuiCompanion;
use crate::companion::{SpeechModel, self_mic_matches};

fn section_card(title: &str, content: impl IntoElement, p: Palette) -> impl IntoElement {
    panel(p)
        .w_full()
        .p(px(16.))
        .gap(px(12.))
        .child(bold(title.to_string(), 13.5, p.ink))
        .child(content)
}

fn toggle_row(
    id: &'static str,
    title: &'static str,
    subtitle: &str,
    checked: bool,
    on_toggle: impl Fn(&mut GpuiCompanion, &(), &mut Window, &mut Context<GpuiCompanion>) + 'static,
    p: Palette,
    cx: &mut Context<GpuiCompanion>,
) -> impl IntoElement {
    row()
        .w_full()
        .py(px(4.))
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(
            col()
                .flex_1()
                .min_w(px(0.))
                .gap(px(2.))
                .child(bold(title, 13., p.ink))
                .child(text(subtitle.to_string(), 11.5, p.faint).whitespace_normal()),
        )
        .child(Switch::new(id, title, checked, cx.listener(on_toggle)).accessory())
}

pub(super) fn render_settings(
    s: &GpuiCompanion,
    p: Palette,
    w: &mut Window,
    cx: &mut Context<GpuiCompanion>,
) -> impl IntoElement {
    let header = row()
        .w_full()
        .items_center()
        .justify_between()
        .child(
            col()
                .gap(px(2.))
                .child(bold("Settings", 18., p.ink))
                .child(text(
                    "Choose how MouseBot works on this computer.",
                    12.5,
                    p.muted,
                )),
        )
        .child(
            row()
                .gap(px(8.))
                .child(
                    ActionButton::new(
                        "settings-discover",
                        if s.discovering_providers {
                            "Discovering…"
                        } else {
                            "Refresh models"
                        },
                        cx.listener(|this, _, _, cx| this.trigger_provider_discovery(true, cx)),
                    )
                    .disabled(s.discovering_providers)
                    .style(ButtonStyle::Gray),
                )
                .child(
                    ActionButton::new(
                        "settings-save",
                        "Save",
                        cx.listener(|this, _, _, cx| this.commit_config(false, cx)),
                    )
                    .style(ButtonStyle::Filled),
                ),
        );

    let tabs = Tabs::segments(
        "settings-tabs",
        p,
        [
            ("Model", s.settings_page == 0, 0usize),
            ("Voice", s.settings_page == 1, 1usize),
            ("Controls", s.settings_page == 2, 2usize),
            ("Providers", s.settings_page == 3, 3usize),
            ("Updates", s.settings_page == 4, 4usize),
        ],
        false,
        cx.listener(|this, &page: &usize, _, cx| {
            this.settings_page = page;
            cx.notify();
        }),
    );

    let body = match s.settings_page {
        1 => render_voice_page(s, p, cx).into_any_element(),
        2 => render_controls_page(s, p, cx).into_any_element(),
        3 => render_providers_page(s, p, cx).into_any_element(),
        4 => render_updates_page(s, p, cx).into_any_element(),
        _ => render_model_page(s, p, w, cx).into_any_element(),
    };

    col()
        .size_full()
        .px(px(24.))
        .py(px(20.))
        .gap(px(16.))
        .child(header)
        .child(row().child(tabs))
        .child(
            div()
                .id("settings-scroll-body")
                .flex_1()
                .min_h(px(0.))
                .w_full()
                .overflow_y_scroll()
                .track_scroll(&s.settings_scroll)
                .child(col().w_full().gap(px(14.)).pb(px(20.)).child(body)),
        )
}

fn render_model_page(
    s: &GpuiCompanion,
    p: Palette,
    _w: &mut Window,
    cx: &mut Context<GpuiCompanion>,
) -> impl IntoElement {
    let active_provider = s
        .providers
        .iter()
        .find(|pr| pr.kind == s.cfg_snapshot.provider);
    let provider_models: Vec<ModelInfo> = active_provider
        .map(|pr| pr.models.clone())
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
    };

    let mut prov_chips = div().w_full().flex().flex_wrap().gap(px(6.));
    for pk in ProviderKind::all() {
        let active = s.cfg_snapshot.provider == *pk;
        let kind = pk.clone();
        prov_chips = prov_chips.child(
            ActionButton::new(
                SharedString::from(format!("prov-{}", pk.id())),
                pk.short_name(),
                cx.listener(move |this, _, w, cx| {
                    let id = this.cfg_snapshot.account_id(&kind);
                    this.choose_account(kind.clone(), id, w, cx);
                }),
            )
            .style(if active {
                ButtonStyle::Filled
            } else {
                ButtonStyle::Gray
            }),
        );
    }

    let mut model_chips = div().w_full().flex().flex_wrap().gap(px(6.));
    for m in provider_models.iter().take(36) {
        let selected = s.cfg_snapshot.model == m.id;
        let mid = m.id.clone();
        let sup_effs = m.supported_efforts.clone();
        model_chips = model_chips.child(
            ActionButton::new(
                SharedString::from(format!("mod-{}", m.id)),
                m.name.clone(),
                cx.listener(move |this, _, w, cx| {
                    this.cfg_snapshot.model = mid.clone();
                    this.model_input
                        .update(cx, |i, cx| i.set_value(mid.clone(), w, cx));
                    if !sup_effs.is_empty()
                        && !sup_effs.iter().any(|e| {
                            e.eq_ignore_ascii_case(this.cfg_snapshot.reasoning_effort.as_str())
                        })
                    {
                        if let Some(first) = sup_effs
                            .first()
                            .and_then(|e| ReasoningEffort::from_str_loose(e))
                        {
                            this.cfg_snapshot.reasoning_effort = first;
                        }
                    }
                    this.commit_config(true, cx);
                    this.prewarm_selected_provider();
                }),
            )
            .style(if selected {
                ButtonStyle::Filled
            } else {
                ButtonStyle::Gray
            }),
        );
    }

    let effort_picker = (!supported_efforts.is_empty()).then(|| {
        let choices: Vec<Choice<ReasoningEffort>> = supported_efforts
            .iter()
            .map(|&e| Choice::new(e.label(), s.cfg_snapshot.reasoning_effort == e, e))
            .collect();
        col()
            .gap(px(4.))
            .child(text("Reasoning Effort", 11.5, p.muted))
            .child(
                Picker::new(
                    "effort-picker",
                    "Reasoning Effort",
                    choices,
                    cx.listener(|this, &eff: &ReasoningEffort, _, cx| {
                        this.cfg_snapshot.reasoning_effort = eff;
                        this.commit_config(true, cx);
                        this.prewarm_selected_provider();
                    }),
                )
                .track_scroll(&s.settings_scroll),
            )
    });

    let byok_or_account = if s.cfg_snapshot.provider.is_byok() {
        render_byok_section(s, p, cx).into_any_element()
    } else if let Some(pr) = active_provider {
        row()
            .gap(px(10.))
            .items_center()
            .child(render_provider_controls(s, pr, "selected", cx))
            .child(text(
                s.connection_note.clone().unwrap_or_else(|| {
                    if pr.signed_in == Some(true) {
                        pr.account_email
                            .clone()
                            .unwrap_or_else(|| "Signed in and ready on this computer.".into())
                    } else if pr.signed_in == Some(false) {
                        "Sign in to connect your account.".into()
                    } else if pr.installed {
                        "Installed. Manage access in the provider window.".into()
                    } else {
                        "Follow the setup guide, then refresh models.".into()
                    }
                }),
                11.5,
                p.muted,
            ))
            .into_any_element()
    } else {
        div().into_any_element()
    };

    section_card(
        "Model",
        col()
            .w_full()
            .gap(px(12.))
            .child(prov_chips)
            .child(
                row()
                    .w_full()
                    .gap(px(12.))
                    .items_end()
                    .child(
                        col()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(4.))
                            .child(text("Model ID", 11.5, p.muted))
                            .child(Input::new(&s.model_input)),
                    )
                    .children(effort_picker),
            )
            .child(model_chips)
            .child(byok_or_account),
        p,
    )
}

fn render_byok_section(
    s: &GpuiCompanion,
    p: Palette,
    cx: &mut Context<GpuiCompanion>,
) -> impl IntoElement {
    let is_local = s.cfg_snapshot.provider.is_local();
    let (key_label, key_input, url_input, is_openai) = match s.cfg_snapshot.provider {
        ProviderKind::OpenAiByok => (
            "OpenAI API Key",
            Some(&s.openai_key_input),
            &s.openai_url_input,
            true,
        ),
        ProviderKind::AnthropicByok => (
            "Anthropic API Key",
            Some(&s.anthropic_key_input),
            &s.anthropic_url_input,
            false,
        ),
        ProviderKind::Ollama => ("", None, &s.ollama_url_input, false),
        ProviderKind::LlamaCpp => ("", None, &s.llamacpp_url_input, false),
        _ => (
            "Gemini API Key",
            Some(&s.gemini_key_input),
            &s.gemini_url_input,
            false,
        ),
    };

    let mut presets = row().w_full().flex_wrap().gap(px(6.)).items_center();
    if is_openai || is_local {
        presets = presets.child(text("Presets:", 11.5, p.muted));
        let preset_list: &[(&str, &str)] = if is_local {
            &[
                ("Ollama (11434)", "http://127.0.0.1:11434/v1"),
                ("llama-server (8080)", "http://127.0.0.1:8080/v1"),
                ("LM Studio (1234)", "http://127.0.0.1:1234/v1"),
            ]
        } else {
            &[
                ("OpenAI", ""),
                ("OpenRouter", "https://openrouter.ai/api/v1"),
                ("Ollama (Local)", "http://127.0.0.1:11434/v1"),
                ("LM Studio (Local)", "http://127.0.0.1:1234/v1"),
            ]
        };
        let prov = s.cfg_snapshot.provider.clone();
        for (lbl, url) in preset_list {
            let active = url_input.read(cx).value().trim().eq_ignore_ascii_case(url);
            let target = (*url).to_string();
            let prov2 = prov.clone();
            presets = presets.child(
                ActionButton::new(
                    SharedString::from(format!("byok-{lbl}")),
                    *lbl,
                    cx.listener(move |this, _, w, cx| {
                        let entity = match prov2 {
                            ProviderKind::Ollama => &this.ollama_url_input,
                            ProviderKind::LlamaCpp => &this.llamacpp_url_input,
                            _ => &this.openai_url_input,
                        };
                        entity.update(cx, |i, cx| i.set_value(target.clone(), w, cx));
                        this.commit_config(true, cx);
                    }),
                )
                .style(if active {
                    ButtonStyle::Filled
                } else {
                    ButtonStyle::Gray
                }),
            );
        }
    }

    let mut fields = row().w_full().gap(px(12.));
    if let Some(ki) = key_input {
        fields = fields.child(
            col()
                .flex_1()
                .min_w(px(0.))
                .gap(px(4.))
                .child(text(key_label, 11.5, p.muted))
                .child(Input::new(ki)),
        );
    }
    fields = fields.child(
        col()
            .flex_1()
            .min_w(px(0.))
            .gap(px(4.))
            .child(text(
                if is_local {
                    "Local Server Base URL"
                } else {
                    "Base URL Override (Optional)"
                },
                11.5,
                p.muted,
            ))
            .child(Input::new(url_input)),
    );

    col()
        .w_full()
        .p(px(12.))
        .gap(px(10.))
        .rounded(px(10.))
        .bg(rgba(0x00000055))
        .child(fields)
        .when(is_openai || is_local, |d| d.child(presets))
        .child(
            row()
                .w_full()
                .gap(px(10.))
                .items_center()
                .child(
                    ActionButton::new(
                        "byok-test",
                        if s.byok_testing {
                            "Testing…"
                        } else if is_local {
                            "Test Server"
                        } else {
                            "Test API"
                        },
                        cx.listener(|this, _, _, cx| this.test_current_byok(cx)),
                    )
                    .disabled(s.byok_testing)
                    .style(ButtonStyle::Filled),
                )
                .child(if let Some((ok, ref msg)) = s.byok_test_status {
                    text(msg.clone(), 11.5, if ok { 0x4ADE80 } else { 0xF87171 })
                } else if is_local {
                    text(
                        "Run `ollama serve` or `llama-server` locally, then click Refresh models.",
                        11.5,
                        p.muted,
                    )
                } else {
                    text(
                        "Keys and URL overrides save automatically on blur or Save.",
                        11.5,
                        p.muted,
                    )
                }),
        )
}

fn render_voice_page(
    s: &GpuiCompanion,
    p: Palette,
    cx: &mut Context<GpuiCompanion>,
) -> impl IntoElement {
    let mut mic_chips = row().w_full().flex_wrap().gap(px(6.));
    let def_sel = self_mic_matches(&s.cfg_snapshot.voice.input_device, None);
    mic_chips = mic_chips.child(
        ActionButton::new(
            "mic-default",
            "System default",
            cx.listener(|this, _, _, cx| this.select_microphone(None, cx)),
        )
        .style(if def_sel {
            ButtonStyle::Filled
        } else {
            ButtonStyle::Gray
        }),
    );
    for (idx, dev) in s.input_devices.iter().enumerate() {
        let sel = self_mic_matches(&s.cfg_snapshot.voice.input_device, Some(dev.as_str()));
        let dev_c = dev.clone();
        mic_chips = mic_chips.child(
            ActionButton::new(
                SharedString::from(format!("mic-{idx}")),
                dev.clone(),
                cx.listener(move |this, _, _, cx| this.select_microphone(Some(dev_c.clone()), cx)),
            )
            .style(if sel {
                ButtonStyle::Filled
            } else {
                ButtonStyle::Gray
            }),
        );
    }

    let speech_tabs = Tabs::segments(
        "speech-model-tabs",
        p,
        SpeechModel::ALL.map(|m| (m.label(), s.speech_model == m, m)),
        false,
        cx.listener(|this, &m: &SpeechModel, _, cx| this.choose_speech_model(m, cx)),
    );

    const IDLE_SECS: [u64; 5] = [0, 60, 300, 900, 1800];
    let idle_tabs = Tabs::segments(
        "voice-idle-tabs",
        p,
        [
            ("Never", s.cfg_snapshot.voice.idle_unload_secs == 0, 0usize),
            ("1m", s.cfg_snapshot.voice.idle_unload_secs == 60, 1usize),
            ("5m", s.cfg_snapshot.voice.idle_unload_secs == 300, 2usize),
            ("15m", s.cfg_snapshot.voice.idle_unload_secs == 900, 3usize),
            ("30m", s.cfg_snapshot.voice.idle_unload_secs == 1800, 4usize),
        ],
        false,
        cx.listener(|this, &idx: &usize, _, cx| {
            this.cfg_snapshot.voice.idle_unload_secs = IDLE_SECS[idx];
            this.commit_config(true, cx);
            this.deps.voice.reload(this.cfg_snapshot.voice.clone());
        }),
    );

    let install_card = if let Some(pct) = s.installing {
        text(
            format!("Installing {} · {pct}%", s.speech_model.label()),
            12.5,
            p.ink,
        )
        .into_any_element()
    } else if !s.speech_installed {
        row()
            .gap(px(10.))
            .items_center()
            .child(
                ActionButton::new(
                    "voice-install",
                    format!(
                        "Install {} · {} MB",
                        s.speech_model.label(),
                        crate::install::download_mb(s.speech_model, true)
                    ),
                    cx.listener(|this, _, _, cx| this.install_voice(cx)),
                )
                .style(ButtonStyle::Filled),
            )
            .when_some(s.setup_error.clone(), |d, err| {
                d.child(text(err, 11.5, 0xF87171))
            })
            .into_any_element()
    } else {
        text(
            format!("{} is ready on this computer.", s.speech_model.label()),
            12.,
            p.muted,
        )
        .into_any_element()
    };

    col()
        .w_full()
        .gap(px(14.))
        .child(section_card(
            "Microphone & Speech",
            col()
                .w_full()
                .gap(px(12.))
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(text(
                            if s.voice_ui.mic_name.is_empty() {
                                "Waiting for microphone…".to_string()
                            } else {
                                format!("Active: {}", s.voice_ui.mic_name)
                            },
                            12.,
                            p.ink,
                        ))
                        .child(
                            ActionButton::new(
                                "mic-refresh",
                                "Refresh",
                                cx.listener(|this, _, _, cx| this.refresh_microphones(cx)),
                            )
                            .style(ButtonStyle::Plain),
                        ),
                )
                .child(mic_chips)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(bold("Speech model", 13., p.ink))
                        .child(speech_tabs),
                )
                .child(install_card)
                .child(toggle_row(
                    "sw-always-listen",
                    "Listen on startup",
                    "The shortcut toggles listening. Stop cancels the task.",
                    s.cfg_snapshot.voice.always_listening,
                    |this, _, _, cx| {
                        this.cfg_snapshot.voice.always_listening =
                            !this.cfg_snapshot.voice.always_listening;
                        if this.cfg_snapshot.voice.always_listening {
                            this.deps.voice.start_listening();
                        } else {
                            this.deps.voice.stop_listening();
                        }
                        this.commit_config(true, cx);
                    },
                    p,
                    cx,
                ))
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(bold("Unload speech model when idle", 13., p.ink))
                        .child(idle_tabs),
                ),
            p,
        ))
        .child(
            ActionButton::new(
                "review-setup",
                "Review setup",
                cx.listener(|this, _, _, cx| {
                    this.setup_page = Some(0);
                    cx.notify();
                }),
            )
            .style(ButtonStyle::Plain),
        )
}

fn render_controls_page(
    s: &GpuiCompanion,
    p: Palette,
    cx: &mut Context<GpuiCompanion>,
) -> impl IntoElement {
    let notch_tabs = Tabs::segments(
        "notch-style-tabs",
        p,
        [
            (
                "Compact",
                s.cfg_snapshot.notch_mode == NotchMode::Compact,
                0usize,
            ),
            (
                "Detailed",
                s.cfg_snapshot.notch_mode == NotchMode::Detailed,
                1usize,
            ),
        ],
        false,
        cx.listener(|this, &idx: &usize, _, cx| {
            this.cfg_snapshot.notch_mode = if idx == 0 {
                NotchMode::Compact
            } else {
                NotchMode::Detailed
            };
            this.commit_config(true, cx);
            crate::notch::wake();
        }),
    );

    section_card(
        "Controls",
        col()
            .w_full()
            .gap(px(10.))
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        col()
                            .flex_1()
                            .gap(px(2.))
                            .child(bold("Notch style", 13., p.ink))
                            .child(text(
                                "Compact monotone pill or Full Detailed HUD.",
                                11.5,
                                p.faint,
                            )),
                    )
                    .child(notch_tabs),
            )
            .child({
                let ns = s.cfg_snapshot.notch_scale.clamp(0.75, 1.50);
                let frac = ((ns - 0.75) / 0.75).clamp(0.0, 1.0);
                let pct = (ns * 100.0).round() as i32;
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        col()
                            .flex_1()
                            .gap(px(2.))
                            .child(bold("Notch size", 13., p.ink))
                            .child(text(
                                format!("Scale the Dynamic Notch from 75% to 150% ({pct}%)."),
                                11.5,
                                p.faint,
                            )),
                    )
                    .child(
                        Slider::new(
                            "notch-size-slider",
                            format!("{pct}%"),
                            frac,
                            cx.listener(|this, &v: &f32, _, cx| {
                                let next = (0.75 + v.clamp(0.0, 1.0) * 0.75).clamp(0.75, 1.50);
                                this.cfg_snapshot.notch_scale = next;
                                this.commit_config(true, cx);
                                crate::notch::wake();
                            }),
                        )
                        .width(200.)
                        .step(0.05),
                    )
            })
            .child({
                let g = s.cfg_snapshot.notch_glass;
                let mut rows = col().w_full().gap(px(8.)).pt(px(4.)).child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            col()
                                .flex_1()
                                .gap(px(2.))
                                .child(bold("Notch glass (Dev)", 13., p.ink))
                                .child(text(
                                    "Live optics tuning for the Dynamic Notch & GPUI Liquid Glass.",
                                    11.5,
                                    p.faint,
                                )),
                        )
                        .child(
                            ActionButton::new(
                                "notch-glass-reset",
                                "Reset optics",
                                cx.listener(|this, _, _, cx| {
                                    this.cfg_snapshot.notch_glass =
                                        mousebot_core::NotchGlassConfig::default();
                                    this.commit_config(true, cx);
                                    crate::notch::wake();
                                }),
                            )
                            .style(ButtonStyle::Gray),
                        ),
                );
                for (id, label, val, max_val, field_idx) in [
                    ("ng-refraction", "Refraction", g.refraction, 2.0f32, 0u8),
                    ("ng-blur", "Blur", g.blur, 10.0f32, 1u8),
                    ("ng-highlights", "Highlights", g.highlights, 2.0f32, 2u8),
                    ("ng-dispersion", "Dispersion", g.dispersion, 2.0f32, 3u8),
                ] {
                    let frac = (val / max_val).clamp(0.0, 1.0);
                    rows = rows.child(
                        row()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .child(text(format!("{label}: {val:.2}"), 12., p.muted))
                            .child(
                                Slider::new(
                                    id,
                                    format!("{val:.2}"),
                                    frac,
                                    cx.listener(move |this, &v: &f32, _, cx| {
                                        let next = (v.clamp(0.0, 1.0) * max_val * 100.0).round()
                                            / 100.0;
                                        match field_idx {
                                            0 => this.cfg_snapshot.notch_glass.refraction = next,
                                            1 => this.cfg_snapshot.notch_glass.blur = next,
                                            2 => this.cfg_snapshot.notch_glass.highlights = next,
                                            _ => this.cfg_snapshot.notch_glass.dispersion = next,
                                        }
                                        let ng = this.cfg_snapshot.notch_glass;
                                        gpui_liquid_glass::Tuning {
                                            optics: gpui_liquid_glass::Optics {
                                                refraction: ng.refraction,
                                                blur: ng.blur,
                                                highlights: ng.highlights,
                                                dispersion: ng.dispersion,
                                            },
                                            dynamics: gpui_liquid_glass::Dynamics {
                                                stiffness: 1.00,
                                                damping: 1.00,
                                            },
                                        }
                                        .apply(cx);
                                        this.commit_config(true, cx);
                                        crate::notch::wake();
                                    }),
                                )
                                .width(200.)
                                .step(0.05),
                            ),
                    );
                }
                rows
            })
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        col()
                            .flex_1()
                            .gap(px(2.))
                            .child(bold("Quick Prompt pill", 13., p.ink))
                            .child(text(
                                format!(
                                    "Press {} (or click Prompt) to open. Drag the glass pill anywhere to set its position manually.",
                                    s.cfg_snapshot.hotkeys.quick_prompt
                                ),
                                11.5,
                                p.faint,
                            )),
                    )
                    .children(s.cfg_snapshot.quick_prompt_pos.map(|(qx, qy)| {
                        ActionButton::new(
                            "reset-quick-prompt-pos",
                            format!("Reset ({qx}, {qy})"),
                            cx.listener(|this, _, _, cx| {
                                this.cfg_snapshot.quick_prompt_pos = None;
                                this.commit_config(true, cx);
                            }),
                        )
                        .style(ButtonStyle::Gray)
                    })),
            )
            .child(toggle_row(
                "sw-notch-black",
                "Solid black notch",
                "Use a pure obsidian black Dynamic Notch instead of transparent glass.",
                s.cfg_snapshot.notch_black,
                |this, _, _, cx| {
                    this.cfg_snapshot.notch_black = !this.cfg_snapshot.notch_black;
                    this.commit_config(true, cx);
                    crate::notch::wake();
                },
                p,
                cx,
            ))
            .child(toggle_row(
                "sw-hide-notch",
                "Hide notch",
                "Keep the top notch off screen. Shortcuts, tray icon and Esc still work.",
                s.cfg_snapshot.hide_notch,
                |this, _, _, cx| {
                    this.cfg_snapshot.hide_notch = !this.cfg_snapshot.hide_notch;
                    this.commit_config(true, cx);
                },
                p,
                cx,
            ))
            .child(toggle_row(
                "sw-close-tray",
                "Close to system tray",
                "Closing the window hides it to the tray while keeping the Dynamic Notch and shortcuts active.",
                s.cfg_snapshot.close_to_tray,
                |this, _, _, cx| {
                    this.cfg_snapshot.close_to_tray = !this.cfg_snapshot.close_to_tray;
                    this.commit_config(true, cx);
                },
                p,
                cx,
            ))
            .child(toggle_row(
                "sw-launch-startup",
                "Start with Windows",
                "Launch quietly in the background (notch + tray) when you sign in to Windows.",
                s.cfg_snapshot.launch_at_startup,
                |this, _, _, cx| {
                    let next = !this.cfg_snapshot.launch_at_startup;
                    if crate::startup::set_launch_at_startup(next).is_ok() {
                        this.cfg_snapshot.launch_at_startup = next;
                        this.commit_config(true, cx);
                    }
                },
                p,
                cx,
            ))
            .child(toggle_row(
                "sw-3word",
                "Live typing",
                "Start after three words while typing.",
                s.live_word_steer,
                |this, _, _, cx| {
                    this.live_word_steer = !this.live_word_steer;
                    cx.notify();
                },
                p,
                cx,
            ))
            .child(toggle_row(
                "sw-cursor",
                "Show agent cursor",
                "Show the current action beside the agent pointer.",
                s.cfg_snapshot.animate_cursor,
                |this, _, _, cx| {
                    this.cfg_snapshot.animate_cursor = !this.cfg_snapshot.animate_cursor;
                    this.commit_config(true, cx);
                },
                p,
                cx,
            ))
            .child(toggle_row(
                "sw-dom-watch",
                "Follow screen changes",
                "Watch for changes during a task.",
                s.cfg_snapshot.dom_event_steering,
                |this, _, _, cx| {
                    this.cfg_snapshot.dom_event_steering = !this.cfg_snapshot.dom_event_steering;
                    this.commit_config(true, cx);
                },
                p,
                cx,
            ))
            .child(toggle_row(
                "sw-human",
                "Mouse override",
                "Cancel when you move the mouse quickly during a glide.",
                s.cfg_snapshot.human_override_enabled,
                |this, _, _, cx| {
                    this.cfg_snapshot.human_override_enabled =
                        !this.cfg_snapshot.human_override_enabled;
                    this.commit_config(true, cx);
                },
                p,
                cx,
            ))
            .child(toggle_row(
                "sw-stream-exec",
                "Stream actions",
                "Run steps as they arrive.",
                s.cfg_snapshot.streaming_execution,
                |this, _, _, cx| {
                    this.cfg_snapshot.streaming_execution =
                        !this.cfg_snapshot.streaming_execution;
                    this.commit_config(true, cx);
                },
                p,
                cx,
            ))
            .child(toggle_row(
                "sw-ptr-indep",
                "Pointer-independent mode",
                "Never move the real Windows cursor; explain if a gesture needs foreground pointer.",
                s.cfg_snapshot.pointer_independent_mode,
                |this, _, _, cx| {
                    this.cfg_snapshot.pointer_independent_mode =
                        !this.cfg_snapshot.pointer_independent_mode;
                    this.commit_config(true, cx);
                },
                p,
                cx,
            ))
            .child(toggle_row(
                "sw-som",
                "Numbered screenshot badges (Set-of-Mark)",
                "Stamp #1-#48 badges onto model fallback screenshots so fast models click accurately.",
                s.cfg_snapshot.set_of_mark_enabled,
                |this, _, _, cx| {
                    this.cfg_snapshot.set_of_mark_enabled =
                        !this.cfg_snapshot.set_of_mark_enabled;
                    this.commit_config(true, cx);
                },
                p,
                cx,
            ))
            .child(toggle_row(
                "sw-confirm-dlg",
                "Bypass action permissions",
                "Skip confirmation popups before sending, posting, commenting, or deleting.",
                !s.cfg_snapshot.confirm_dialog_enabled,
                |this, _, _, cx| {
                    this.cfg_snapshot.confirm_dialog_enabled =
                        !this.cfg_snapshot.confirm_dialog_enabled;
                    this.commit_config(true, cx);
                },
                p,
                cx,
            ))
            .child(toggle_row(
                "sw-net-health",
                "Track network health",
                "Detect weak or offline internet and distinguish it from slow AI providers.",
                s.cfg_snapshot.network_health_monitoring,
                |this, _, _, cx| {
                    this.cfg_snapshot.network_health_monitoring =
                        !this.cfg_snapshot.network_health_monitoring;
                    this.commit_config(true, cx);
                },
                p,
                cx,
            ))
            .child(toggle_row(
                "sw-ctx-corr",
                "Context speech correction",
                "Normalize app & channel names from screen context without changing dictated text.",
                s.cfg_snapshot.voice.contextual_correction,
                |this, _, _, cx| {
                    this.cfg_snapshot.voice.contextual_correction =
                        !this.cfg_snapshot.voice.contextual_correction;
                    this.commit_config(true, cx);
                },
                p,
                cx,
            ))
            .child(
                row()
                    .w_full()
                    .pt(px(6.))
                    .justify_between()
                    .items_center()
                    .child(text(
                        s.network_summary
                            .clone()
                            .unwrap_or_else(|| "Internet health · ready to check".into()),
                        11.5,
                        p.muted,
                    ))
                    .child(
                        ActionButton::new(
                            "btn-check-net",
                            if s.network_checking {
                                "Checking…"
                            } else {
                                "Check network"
                            },
                            cx.listener(|this, _, _, cx| this.check_network_now(cx)),
                        )
                        .disabled(s.network_checking)
                        .style(ButtonStyle::Gray),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .pt(px(4.))
                    .justify_between()
                    .items_center()
                    .child(bold("Saved memory & history", 13., p.ink))
                    .child(
                        ActionButton::new(
                            "btn-clear-mem",
                            "Clear memory",
                            cx.listener(|this, _, _, cx| this.clear_memory(cx)),
                        )
                        .style(ButtonStyle::Gray),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .pt(px(4.))
                    .justify_between()
                    .items_center()
                    .child(
                        col()
                            .gap(px(2.))
                            .child(bold("Microphone shortcut", 13., p.ink))
                            .child(text(
                                s.hotkey_error.clone().unwrap_or_else(|| {
                                    s.cfg_snapshot.hotkeys.toggle_notch.clone()
                                }),
                                11.5,
                                p.faint,
                            )),
                    )
                    .child(
                        ActionButton::new(
                            "btn-record-hk",
                            if s.recording_hotkey == Some(super::HotkeyTarget::Mic) {
                                "Cancel"
                            } else {
                                "Record shortcut"
                            },
                            cx.listener(|this, _, _, cx| {
                                this.start_recording_hotkey(super::HotkeyTarget::Mic, cx)
                            }),
                        )
                        .style(if s.recording_hotkey == Some(super::HotkeyTarget::Mic) {
                            ButtonStyle::Filled
                        } else {
                            ButtonStyle::Gray
                        }),
                    ),
            ),
        p,
    )
}

fn render_provider_controls(
    s: &GpuiCompanion,
    pr: &ProviderStatus,
    prefix: &str,
    cx: &mut Context<GpuiCompanion>,
) -> impl IntoElement {
    let kind = pr.kind.clone();
    let confirm = s.signout_confirm.as_ref() == Some(&kind);
    let busy = s.connecting.is_some() || s.live_status.running;
    let mut actions = row().gap(px(6.)).items_center();

    if !pr.kind.is_byok() && pr.signed_in != Some(true) {
        let k2 = kind.clone();
        let inst = pr.installed;
        actions = actions.child(
            ActionButton::new(
                SharedString::from(format!("{prefix}-in-{}", pr.id)),
                if inst { "Sign in" } else { "Install" },
                cx.listener(move |this, _, _, cx| {
                    this.connect_provider(k2.clone(), inst, false, cx)
                }),
            )
            .disabled(busy)
            .style(ButtonStyle::Filled),
        );
    }

    if pr.installed && !kind.is_byok() && pr.signed_in != Some(false) && s.connecting.is_none() {
        if confirm {
            actions = actions.child(
                ActionButton::new(
                    SharedString::from(format!("{prefix}-cancel-{}", pr.id)),
                    "Cancel",
                    cx.listener(|this, _, _, cx| {
                        this.signout_confirm = None;
                        this.connection_note = None;
                        cx.notify();
                    }),
                )
                .style(ButtonStyle::Plain),
            );
        }
        actions = actions.child(
            ActionButton::new(
                SharedString::from(format!("{prefix}-out-{}", pr.id)),
                if confirm {
                    "Confirm sign out"
                } else {
                    "Sign out"
                },
                cx.listener(move |this, _, _, cx| {
                    this.connect_provider(kind.clone(), true, true, cx)
                }),
            )
            .disabled(busy || s.discovering_providers)
            .style(ButtonStyle::Gray),
        );
    }
    actions
}

fn render_providers_page(
    s: &GpuiCompanion,
    p: Palette,
    cx: &mut Context<GpuiCompanion>,
) -> impl IntoElement {
    let mut roster = col().w_full().gap(px(6.));
    for pr in &s.providers {
        let status = if pr.kind.is_byok() {
            "Built in"
        } else if pr.signed_in == Some(true) {
            "Signed in"
        } else if pr.installed {
            "Installed"
        } else {
            "Optional"
        };
        roster = roster.child(
            row()
                .w_full()
                .px(px(12.))
                .py(px(8.))
                .rounded(px(8.))
                .bg(rgba(0x00000044))
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .w(px(160.))
                        .child(bold(pr.label.clone(), 12.5, p.ink).truncate()),
                )
                .child(div().w(px(86.)).child(text(status, 11., p.muted)))
                .child(
                    div().flex_1().min_w(px(0.)).child(
                        text(
                            format!(
                                "{} · {} model{}",
                                pr.protocol,
                                pr.models.len(),
                                if pr.models.len() == 1 { "" } else { "s" }
                            ),
                            11.5,
                            p.faint,
                        )
                        .truncate(),
                    ),
                )
                .child(render_provider_controls(s, pr, "roster", cx)),
        );
    }

    section_card("Provider availability", roster, p)
}

fn render_updates_page(
    s: &GpuiCompanion,
    p: Palette,
    cx: &mut Context<GpuiCompanion>,
) -> impl IntoElement {
    let ready = crate::updates::ready();
    let busy = s.live_status.running
        || s.voice_ui.listening
        || s.connecting.is_some()
        || s.installing.is_some();

    section_card(
        concat!("MouseBot · ", env!("CARGO_PKG_VERSION")),
        col()
            .gap(px(12.))
            .child(text(
                if s.checking {
                    "Checking GitHub…".to_string()
                } else {
                    s.update_status.clone()
                },
                12.,
                p.muted,
            ))
            .child(text(
                if ready && busy {
                    "Finish your task and turn off the microphone to restart."
                } else {
                    "Checks every six hours. Installed copies update when you quit."
                },
                11.5,
                p.faint,
            ))
            .child(
                row()
                    .child(
                        ActionButton::new(
                            "upd-check",
                            if ready {
                                "Install and restart"
                            } else {
                                "Check now"
                            },
                            cx.listener(|this, _, _, cx| {
                                if crate::updates::ready() {
                                    this.restart_for_update(cx);
                                } else {
                                    this.check_updates(cx);
                                }
                            }),
                        )
                        .disabled(s.checking || (ready && busy))
                        .style(ButtonStyle::Filled),
                    )
                    .child(gap()),
            ),
        p,
    )
}
