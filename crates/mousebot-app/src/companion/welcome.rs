use super::theme::*;
use super::widgets::*;
use super::*;

pub(crate) fn welcome_marker() -> std::path::PathBuf {
    AppConfig::config_path().with_file_name("welcome-v1")
}

pub(super) fn welcome(s: &CompanionState, page: usize, k: &Kit) -> El {
    let mut center = col().w_full().grow(1.).center().gap(14.);
    let heading = |title: &str| {
        text(title.to_owned())
            .font(inter_style(34., 600.).lh(46.))
            .color(text_primary())
    };
    let note = |line: &str| {
        text(line.to_owned())
            .font(inter_style(14., 420.).lh(21.))
            .color(text_muted())
    };
    let next = |label: &'static str, id: &'static str, page| {
        Button::new(label)
            .control_size(ControlSize::Large)
            .variant(if page == 2 && !s.voice_ui.ready {
                ButtonVariant::GhostMuted
            } else {
                ButtonVariant::Contrast
            })
            .on_press(move |s: &mut CompanionState| s.setup_page = Some(page))
            .build(k)
            .key(id)
    };
    match page {
        0 => {
            let t = s.intro_seconds;
            let light = 1. - (1. - (t / 1.25).clamp(0., 1.)).powi(4);
            let write = ((t - 0.16) / 1.18).clamp(0., 1.);
            let fade = ((t - 0.84) / 0.52).clamp(0., 1.);
            center = center
                .child(crate::art::light(770., light))
                .child(crate::art::signature(write))
                .child(
                    text("MouseBot")
                        .font(inter_style(60., 630.).lh(72.))
                        .color(text_primary())
                        .opacity(fade),
                )
                .child(
                    note("Speak a task. Watch it happen. Change your mind as you go.")
                        .opacity(fade),
                )
                .child(el().h(16.))
                .child(next("Get started", "intro-go", 1));
        }
        1 => {
            center = center.child(crate::art::light(470., 1.))
                .child(heading("Give your computer a voice command."))
                .child(note("Speech is transcribed locally on this computer. Cohere Transcribe 2 Nano (14 languages) is the recommended default."))
                .child(note("Commands and screen context go to your chosen model for planning."))
                .child(el().h(6.))
                .child(
                    SegmentedControl::new(
                        &SpeechModel::ALL.map(SpeechModel::languages),
                        SpeechModel::ALL.iter().position(|m| *m == s.speech_model),
                    )
                    .key("welcome-speech-model")
                    .fit()
                    .on_pick(|s: &mut CompanionState, idx: usize, _| s.choose_speech_model(SpeechModel::ALL[idx]))
                    .build(k),
                )
                .child(el().h(6.))
                .child(voice_setup(s, k))
                .child(el().h(8.))
                .child(next(if s.voice_ui.ready { "Continue" } else { "Continue with text" }, "voice-next", 2));
        }
        _ => {
            let mut choices = row().gap(10.).items_center();
            for provider in s
                .providers
                .iter()
                .filter(|p| matches!(p.kind, ProviderKind::Antigravity | ProviderKind::Codex))
            {
                choices = choices.child(provider_button(s, provider, k, "welcome"));
            }
            let available = s
                .providers
                .iter()
                .any(|p| p.kind == s.cfg_snapshot.provider && p.installed);
            center = center
                .child(logo(84.))
                .child(heading("Youâ€™re in control."))
                .child(note(&format!(
                    "{} toggles the microphone. {} ends the task.",
                    s.cfg_snapshot.hotkeys.toggle_notch,
                    if s.cfg_snapshot.hide_notch {
                        "Esc"
                    } else {
                        "Stop on the notch"
                    }
                )))
                .child(note(
                    "Try saying â€œOpen YouTubeâ€ or type a command below the timeline.",
                ))
                .child(el().h(12.))
                .child(note(&format!(
                    "{}  Â·  {}",
                    s.cfg_snapshot.model_pill_label(),
                    if available {
                        "Provider detected"
                    } else {
                        "Choose one provider to get started"
                    }
                )))
                .child(choices)
                .child(
                    text(s.connection_note.clone().unwrap_or_else(|| {
                        format!(
                            "{} Sign in with your own account.",
                            crate::dependencies::INSTALL_NOTE
                        )
                        .into()
                    }))
                    .w(560.)
                    .wrap()
                    .font(inter_style(12., 400.).lh(17.))
                    .color(text_muted()),
                )
                .child(
                    row()
                        .gap(12.)
                        .items_center()
                        .child(
                            Button::new("Choose model")
                                .variant(ButtonVariant::Neutral)
                                .control_size(ControlSize::Large)
                                .on_press(|s: &mut CompanionState| s.finish_setup(true))
                                .build(k)
                                .key("choose-model"),
                        )
                        .child(
                            Button::new("Open MouseBot")
                                .variant(ButtonVariant::Contrast)
                                .control_size(ControlSize::Large)
                                .on_press(|s: &mut CompanionState| s.finish_setup(false))
                                .build(k)
                                .key("finish"),
                        ),
                );
        }
    }
    let mut dots = row().w_full().h(68.).center().gap(6.);
    for i in 0..3 {
        dots = dots.child(
            el().size(if page == i { 20. } else { 6. }, 6.)
                .radius(3.)
                .fill(if page == i {
                    text_primary()
                } else {
                    border_strong()
                }),
        );
    }
    col()
        .w_full()
        .h_full()
        .fill(bg_void())
        .child(
            row()
                .w_full()
                .h(68.)
                .px(24.)
                .justify_between()
                .items_center()
                .child(
                    Button::new("Back")
                        .variant(ButtonVariant::GhostMuted)
                        .disabled(page == 0)
                        .on_press(move |s: &mut CompanionState| {
                            s.setup_page = Some(page.saturating_sub(1))
                        })
                        .build(k)
                        .key("intro-back")
                        .opacity(if page == 0 { 0. } else { 1. }),
                )
                .child(
                    Button::new("Skip setup")
                        .variant(ButtonVariant::GhostMuted)
                        .on_press(|s: &mut CompanionState| s.finish_setup(false))
                        .build(k)
                        .key("intro-skip"),
                ),
        )
        .child(center)
        .child(dots)
}

pub(super) fn provider_button(s: &CompanionState, p: &ProviderStatus, k: &Kit, prefix: &str) -> El {
    let kind = p.kind.clone();
    if kind.is_byok() {
        let pk = kind.clone();
        return Button::new("Configure API")
            .variant(ButtonVariant::Neutral)
            .on_press(move |s: &mut CompanionState| {
                let id = s.cfg_snapshot.account_id(&pk);
                s.choose_account(pk.clone(), id);
                s.settings_page = 0;
            })
            .build(k)
            .key(format!("{prefix}-{}", p.id));
    }
    let installed = p.installed;
    let is_signed_in = p.signed_in == Some(true);
    let verb = if s.connecting.as_ref() == Some(&kind) {
        if s.logging_out {
            "Signing outâ€¦"
        } else if installed {
            "Signing inâ€¦"
        } else {
            "Installingâ€¦"
        }
    } else if is_signed_in {
        "Signed in"
    } else if installed {
        "Sign in"
    } else if crate::dependencies::package(&kind).is_some() {
        "Install"
    } else {
        "Setup guide"
    };
    let label = if prefix == "welcome" {
        format!("{verb}  Â·  {}", kind.short_name())
    } else {
        verb.to_string()
    };
    Button::new(label)
        .variant(if is_signed_in {
            ButtonVariant::GhostMuted
        } else {
            ButtonVariant::Neutral
        })
        .disabled(
            is_signed_in
                || s.connecting.is_some()
                || s.discovering_providers
                || s.live_status.running,
        )
        .on_press(move |s: &mut CompanionState| s.connect_provider(kind.clone(), installed, false))
        .build(k)
        .key(format!("{prefix}-{}", p.id))
}

pub(super) fn voice_setup(s: &CompanionState, k: &Kit) -> El {
    let mut panel = col().w_full().gap(12.).items_center();
    let model = s.speech_model.label();
    if let Some(p) = s.installing {
        return panel
            .child(field_label(&format!("Installing {model}  Â·  {p}%")))
            .child(
                row().w(280.).h(5.).radius(2.5).fill(bg_hover()).child(
                    el().w(2.8 * p as f32)
                        .h(5.)
                        .radius(2.5)
                        .fill(text_primary()),
                ),
            );
    }
    if s.voice_ui.ready && s.speech_installed {
        panel = panel.child(field_label(&format!(
            "{} is ready on this computer.",
            s.voice_ui.backend_label
        )));
        // Give existing Dive 2 users on Moonshine a direct 1-click upgrade button to Cohere Transcribe 2 Nano!
        if s.speech_model == SpeechModel::Moonshine
            && SpeechModel::Cohere2Nano.installed_path().is_none()
        {
            let dll_ok = s
                .cfg_snapshot
                .voice
                .transcribe_dll_path
                .contains("voice-0.6")
                || s.voice_ui.backend_label.contains("0.6.");
            let runtime_ready = std::path::Path::new(&s.cfg_snapshot.voice.transcribe_dll_path)
                .is_file()
                && std::path::Path::new(&s.cfg_snapshot.voice.vad_model_path).is_file()
                && dll_ok;
            let mb = crate::install::download_mb(SpeechModel::Cohere2Nano, runtime_ready);
            panel = panel
                .child(
                    Button::new(&format!("Upgrade to Cohere Transcribe 2 Nano  Â·  {mb} MB"))
                        .variant(ButtonVariant::Contrast)
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut CompanionState| {
                            s.choose_speech_model(SpeechModel::Cohere2Nano);
                            s.install_voice();
                        })
                        .build(k)
                        .key("upgrade-cohere2"),
                )
                .child(field_label(
                    "2x faster on CPU, half the English word errors of Moonshine, 14 languages.",
                ));
        }
        return panel;
    }
    if s.voice_ui.last_error.is_none()
        && (s.voice_ui.backend_label.starts_with("Initializing")
            || s.voice_ui.backend_label.starts_with("Loading"))
    {
        return panel.child(field_label("Checking speech filesâ€¦"));
    }
    if let Some(error) = &s.setup_error {
        panel = panel.child(text(error.clone()).w(440.).wrap().color(text_muted()));
    }
    let runtime_ready = std::path::Path::new(&s.cfg_snapshot.voice.transcribe_dll_path).is_file()
        && std::path::Path::new(&s.cfg_snapshot.voice.vad_model_path).is_file();
    let label = if s.setup_error.is_some() {
        format!("Retry {model} download")
    } else {
        format!(
            "Install {model}  Â·  {} MB",
            crate::install::download_mb(s.speech_model, runtime_ready)
        )
    };
    panel
        .child(
            Button::new(&label)
                .variant(ButtonVariant::Contrast)
                .control_size(ControlSize::Large)
                .on_press(|s: &mut CompanionState| s.install_voice())
                .build(k)
                .key("install-voice"),
        )
        .child(field_label(&format!(
            "{model} ({}), Silero VAD and speech libraries",
            s.speech_model.quant_label()
        )))
}
