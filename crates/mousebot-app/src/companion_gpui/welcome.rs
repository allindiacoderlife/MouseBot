use gpui_liquid_glass::{
    ActionButton, ButtonStyle, Palette, Tabs,
    components::{bold, col, row, text},
    gpui::{prelude::*, *},
    surfaces::panel,
};

use super::GpuiCompanion;
use crate::companion::SpeechModel;

pub(super) fn render_welcome(
    s: &GpuiCompanion,
    page: usize,
    p: Palette,
    _w: &mut Window,
    cx: &mut Context<GpuiCompanion>,
) -> impl IntoElement {
    let center = match page {
        0 => col()
            .items_center()
            .gap(px(14.))
            .child(super::mousebot_logo(68.))
            .child(bold("Welcome to MouseBot", 30., p.ink))
            .child(text(
                "Say what you want done on this computer.",
                14.,
                p.muted,
            ))
            .child(
                ActionButton::new(
                    "welcome-next-0",
                    "Get started",
                    cx.listener(|this, _, _, cx| {
                        this.setup_page = Some(1);
                        cx.notify();
                    }),
                )
                .style(ButtonStyle::Filled),
            )
            .into_any_element(),
        1 => {
            let speech_tabs = Tabs::segments(
                "welcome-speech-tabs",
                p,
                SpeechModel::ALL.map(|m| (m.languages(), s.speech_model == m, m)),
                false,
                cx.listener(|this, &m: &SpeechModel, _, cx| this.choose_speech_model(m, cx)),
            );
            let action = if let Some(pct) = s.installing {
                text(
                    format!("Installing {} · {pct}%", s.speech_model.label()),
                    13.,
                    p.ink,
                )
                .into_any_element()
            } else if !s.speech_installed {
                ActionButton::new(
                    "welcome-install-voice",
                    format!(
                        "Install {} · {} MB",
                        s.speech_model.label(),
                        crate::install::download_mb(s.speech_model, true)
                    ),
                    cx.listener(|this, _, _, cx| this.install_voice(cx)),
                )
                .style(ButtonStyle::Filled)
                .into_any_element()
            } else {
                ActionButton::new(
                    "welcome-next-1",
                    "Continue",
                    cx.listener(|this, _, _, cx| {
                        this.setup_page = Some(2);
                        cx.notify();
                    }),
                )
                .style(ButtonStyle::Filled)
                .into_any_element()
            };

            panel(p)
                .w(px(640.))
                .max_w_full()
                .items_center()
                .gap(px(14.))
                .child(bold("Give your computer a voice command.", 24., p.ink))
                .child(
                    text(
                        "Speech is transcribed locally on this computer.",
                        13.,
                        p.muted,
                    )
                    .whitespace_normal(),
                )
                .child(speech_tabs)
                .child(action)
                .child(
                    ActionButton::new(
                        "welcome-text",
                        "Continue with text",
                        cx.listener(|this, _, _, cx| {
                            this.setup_page = Some(2);
                            cx.notify();
                        }),
                    )
                    .style(ButtonStyle::Plain),
                )
                .into_any_element()
        }
        _ => panel(p)
            .w(px(480.))
            .items_center()
            .gap(px(16.))
            .child(bold("Ready to run.", 26., p.ink))
            .child(text(
                format!(
                    "Current model: {} ({})",
                    s.cfg_snapshot.model_display_name(),
                    s.cfg_snapshot.provider.short_name()
                ),
                13.,
                p.muted,
            ))
            .child(
                row()
                    .gap(px(10.))
                    .child(
                        ActionButton::new(
                            "welcome-models",
                            "Choose model",
                            cx.listener(|this, _, _, cx| this.finish_setup(true, cx)),
                        )
                        .style(ButtonStyle::Gray),
                    )
                    .child(
                        ActionButton::new(
                            "welcome-open",
                            "Open MouseBot",
                            cx.listener(|this, _, _, cx| this.finish_setup(false, cx)),
                        )
                        .style(ButtonStyle::Filled),
                    ),
            )
            .into_any_element(),
    };

    col()
        .size_full()
        .bg(rgb(0x060608))
        .p(px(20.))
        .child(
            row()
                .w_full()
                .justify_between()
                .child(
                    ActionButton::new(
                        "welcome-back",
                        "Back",
                        cx.listener(|this, _, _, cx| {
                            this.setup_page = this.setup_page.map(|n| n.saturating_sub(1));
                            cx.notify();
                        }),
                    )
                    .disabled(page == 0)
                    .style(ButtonStyle::Plain),
                )
                .child(
                    ActionButton::new(
                        "welcome-skip",
                        "Skip setup",
                        cx.listener(|this, _, _, cx| this.finish_setup(false, cx)),
                    )
                    .style(ButtonStyle::Plain),
                ),
        )
        .child(
            div()
                .flex_1()
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .child(center),
        )
}
