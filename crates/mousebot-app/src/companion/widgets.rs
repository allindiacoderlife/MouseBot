use super::theme::*;
use super::*;

pub(super) fn section_card(title: &str, content: El) -> El {
    col()
        .w_full()
        .px(16.0)
        .py(16.0)
        .gap(12.0)
        .radius(10.0)
        .fill(bg_surface())
        .border(1.0, border_subtle())
        .child(
            text(title.to_string())
                .font(inter_style(13.0, 600.0).lh(17.0))
                .color(text_primary()),
        )
        .child(content)
}

pub(super) fn field_label(label: &str) -> El {
    text(label.to_string())
        .font(inter_style(11.5, 500.0).lh(14.0))
        .color(text_muted())
}

pub(super) fn pill_badge(label: &str, color: Color) -> El {
    row()
        .px(7.0)
        .py(2.0)
        .radius(5.0)
        .fill(bg_elevated())
        .border(1.0, border_subtle())
        .child(
            text(label.to_string())
                .font(inter_style(10.5, 600.0).lh(13.0))
                .color(color),
        )
}

pub(super) fn code_block(content: &str, color: Color) -> El {
    el().w_full()
        .px(10.0)
        .py(8.0)
        .radius(6.0)
        .fill(bg_code())
        .border(1.0, border_subtle())
        .child(
            text(content.to_string())
                .font(inter_style(11.5, 400.0).lh(16.0))
                .color(color)
                .wrap(),
        )
}

pub(super) fn toggle_row(
    title: &str,
    subtitle: &str,
    checked: bool,
    key: &'static str,
    on_toggle: impl Fn(&mut CompanionState) + 'static,
    ground: &rusty_glass::components::Ground<'_>,
) -> El {
    row()
        .w_full()
        .py(4.0)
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
                    text(title.to_string())
                        .font(inter_style(13.0, 500.0).lh(16.0))
                        .color(text_primary()),
                )
                .child(
                    text(subtitle.to_string())
                        .font(inter_style(11.5, 400.0).lh(15.0))
                        .color(text_dim()),
                ),
        )
        .child(
            rusty_glass::components::LiquidToggle::new(ground.scheme(), key, title, checked)
                .on_press(on_toggle)
                .el(ground.stage()),
        )
}

pub(crate) fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!(
            "{}â€¦",
            s.chars().take(max.saturating_sub(1)).collect::<String>()
        )
    }
}

pub(crate) fn self_mic_matches(configured: &Option<String>, candidate: Option<&str>) -> bool {
    match (
        configured
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
        candidate,
    ) {
        (None, None) => true,
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

pub(crate) fn short_model(m: &str) -> String {
    m.replace("gemini-4-", "").replace("gemini-", "")
}
