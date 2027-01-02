use rune::{Color, El, Icon, TextStyle, el};
use rune_kit::Kit;

// Crisp 16x16 minimal Lucide-style vector icons
pub(super) static ICON_TIMELINE: Icon = Icon {
    name: "mousebot-timeline",
    view: 16.0,
    body: r#"<path d="M3 4.5H13M3 8H10.5M3 11.5H12" stroke="currentColor" stroke-width="1.35" stroke-linecap="round"/>"#,
};
pub(super) static ICON_MODELS: Icon = Icon {
    name: "mousebot-models",
    view: 16.0,
    body: r#"<rect x="2.5" y="2.5" width="4.5" height="4.5" rx="1.2" stroke="currentColor" stroke-width="1.25" fill="none"/><rect x="9" y="2.5" width="4.5" height="4.5" rx="1.2" stroke="currentColor" stroke-width="1.25" fill="none"/><rect x="2.5" y="9" width="4.5" height="4.5" rx="1.2" stroke="currentColor" stroke-width="1.25" fill="none"/><rect x="9" y="9" width="4.5" height="4.5" rx="1.2" stroke="currentColor" stroke-width="1.25" fill="none"/>"#,
};
#[allow(dead_code)]
pub(super) static ICON_TESTS: Icon = Icon {
    name: "mousebot-tests",
    view: 16.0,
    body: r#"<path d="M5.5 3H10.5M6.5 3V6.5L3.4 11.6C2.9 12.4 3.5 13.4 4.4 13.4H11.6C12.5 13.4 13.1 12.4 12.6 11.6L9.5 6.5V3" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
pub(super) static ICON_MIC: Icon = Icon {
    name: "mousebot-mic",
    view: 16.0,
    body: r#"<rect x="6" y="2.2" width="4" height="6.8" rx="2" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M3.8 7.6A4.2 4.2 0 0 0 12.2 7.6M8 11.8V14M5.8 14H10.2" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" fill="none"/>"#,
};
pub(super) static ICON_COPY: Icon = Icon {
    name: "mousebot-copy",
    view: 16.0,
    body: r#"<rect x="5.5" y="5.5" width="7.5" height="7.5" rx="1.5" stroke="currentColor" stroke-width="1.25" fill="none"/><path d="M3.5 10.5H3A1.2 1.2 0 0 1 1.8 9.3V3A1.2 1.2 0 0 1 3 1.8H9.3A1.2 1.2 0 0 1 10.5 3V3.5" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" fill="none"/>"#,
};
pub(super) static ICON_STOP: Icon = Icon {
    name: "mousebot-stop",
    view: 16.0,
    body: r#"<rect x="4" y="4" width="8" height="8" rx="1.6" fill="currentColor"/>"#,
};
pub(super) static ICON_WIN_MIN: Icon = Icon {
    name: "mousebot-win-min",
    view: 16.0,
    body: r#"<path d="M3.5 8.5H12.5" stroke="currentColor" stroke-width="1.25" stroke-linecap="round"/>"#,
};
pub(super) static ICON_WIN_MAX: Icon = Icon {
    name: "mousebot-win-max",
    view: 16.0,
    body: r#"<rect x="4" y="4" width="8" height="8" rx="1.2" stroke="currentColor" stroke-width="1.2" fill="none"/>"#,
};
pub(super) static ICON_WIN_CLOSE: Icon = Icon {
    name: "mousebot-win-close",
    view: 16.0,
    body: r#"<path d="M4.2 4.2L11.8 11.8M11.8 4.2L4.2 11.8" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
};

// Extra-dark pure black canvas with a slightly lighter charcoal sidebar.
pub(super) fn bg_void() -> Color {
    Color::srgb(0x000000)
}
#[allow(dead_code)]
pub(super) fn bg_sidebar() -> Color {
    Color::srgb(0x0C0C0E)
}
pub(super) fn bg_surface() -> Color {
    Color::srgb(0x09090B)
}
pub(super) fn bg_elevated() -> Color {
    Color::srgb(0x141417)
}
pub(super) fn bg_hover() -> Color {
    Color::srgb(0x1E1E22)
}
pub(super) fn bg_code() -> Color {
    Color::srgb(0x050507)
}
pub(super) fn border_subtle() -> Color {
    Color::srgb(0x1B1B1F)
}
pub(super) fn border_strong() -> Color {
    Color::srgb(0x2C2C32)
}
pub(super) fn text_primary() -> Color {
    Color::srgb(0xFAFAFA)
}
pub(super) fn text_muted() -> Color {
    Color::srgb(0xA4A4AC)
}
pub(super) fn text_dim() -> Color {
    Color::srgb(0x73737C)
}

pub(super) fn logo(size: f32) -> El {
    static IMAGE: std::sync::OnceLock<rune::Pixels> = std::sync::OnceLock::new();
    let pixels = IMAGE.get_or_init(|| {
        rune::Pixels::from_rgba(
            256,
            256,
            include_bytes!(concat!(env!("OUT_DIR"), "/logo.rgba")).to_vec(),
        )
    });
    el().size(size, size).pixels(pixels)
}

pub(super) fn inter_style(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).tracking(size * mousebot_cursor::typography::TRACKING)
}

pub(super) fn glass_scheme() -> rusty_glass::material3::Scheme {
    rusty_glass::material3::Seed::new(Color::srgb(0x003B_82F6)).scheme(true)
}

pub(super) fn zinc_kit() -> Kit {
    let mut k = rune_theme_opencode::kit(true).clone();
    let ty = &mut k.ty;
    for style in [
        &mut ty.ui,
        &mut ty.ui_medium,
        &mut ty.ui_compact,
        &mut ty.small,
        &mut ty.small_medium,
        &mut ty.body,
        &mut ty.body_medium,
        &mut ty.text_small,
        &mut ty.text_small_medium,
        &mut ty.text_xsmall,
        &mut ty.text_xsmall_medium,
        &mut ty.mono,
    ] {
        *style = inter_style(style.size, style.weight).lh(style.line_height);
    }
    k.c.page = bg_void();
    k.c.bg_base = bg_surface();
    k.c.bg_deep = bg_code();
    k.c.layer_01 = bg_surface();
    k.c.layer_02 = bg_elevated();
    k.c.layer_03 = bg_hover();
    k.c.layer_04 = Color::srgb(0x303033);
    k.c.bg_button_neutral = bg_elevated();
    k.c.bg_contrast = Color::srgb(0xFAFAFA);
    k.c.text_contrast = Color::srgb(0x0A0A0A);
    k.c.icon_contrast = Color::srgb(0x0A0A0A);
    k.c.border_muted = Color::srgb(0x202022);
    k.c.border_base = border_subtle();
    k.c.border_strong = border_strong();
    k.c.border_focus = text_primary();
    k.c.text_base = text_primary();
    k.c.text_muted = text_muted();
    k.c.text_faint = text_dim();
    k.c.bg_accent = text_primary();
    k.c.text_accent = text_primary();
    k.c.icon_base = text_primary();
    k.c.icon_muted = text_muted();
    k.c.icon_accent = text_primary();
    k
}
