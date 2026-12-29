//! Screenshot capture functions.

use anyhow::{Context, Result, anyhow};
use base64::Engine;
use image::{ImageBuffer, Rgb};
use serde::{Deserialize, Serialize};
use std::io::Cursor;

#[cfg(windows)]
#[path = "screenshot/windows.rs"]
mod platform;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScreenResolution {
    P96,
    P144,
    P240,
    P360,
    P480,
    P720,
}

impl ScreenResolution {
    pub fn max_width(&self) -> u32 {
        match self {
            ScreenResolution::P96 => 170,
            ScreenResolution::P144 => 256,
            ScreenResolution::P240 => 426,
            ScreenResolution::P360 => 640,
            ScreenResolution::P480 => 854,
            ScreenResolution::P720 => 1280,
        }
    }

    pub fn max_height(&self) -> u32 {
        match self {
            ScreenResolution::P96 => 96,
            ScreenResolution::P144 => 144,
            ScreenResolution::P240 => 240,
            ScreenResolution::P360 => 360,
            ScreenResolution::P480 => 480,
            ScreenResolution::P720 => 720,
        }
    }

    pub fn jpeg_quality(&self) -> u8 {
        match self {
            ScreenResolution::P96 => 64,
            ScreenResolution::P144 => 68,
            ScreenResolution::P240 => 72,
            ScreenResolution::P360 => 75,
            ScreenResolution::P480 => 78,
            ScreenResolution::P720 => 84,
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "96p" | "96" => Self::P96,
            "144p" | "144" => Self::P144,
            "240p" | "240" => Self::P240,
            "360p" | "360" => Self::P360,
            "480p" | "480" => Self::P480,
            "720p" | "720" => Self::P720,
            _ => Self::P360,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScreenshotScope {
    Window,
    Screen,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawBgraFrame {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenshotResult {
    pub mime_type: String,
    pub base64_data: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnippetResult {
    pub mime_type: String,
    pub base64_data: String,
    pub width: u32,
    pub height: u32,
    pub save_path: Option<String>,
}

/// Scales `(src_w, src_h)` proportionally to fit inside `(max_w, max_h)` without upscaling.
fn fit_dimensions(src_w: u32, src_h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if src_w == 0 || src_h == 0 || max_w == 0 || max_h == 0 {
        return (1, 1);
    }
    let scale = (max_w as f64 / src_w as f64)
        .min(max_h as f64 / src_h as f64)
        .min(1.0);
    let out_w = ((src_w as f64 * scale).round() as u32).max(1);
    let out_h = ((src_h as f64 * scale).round() as u32).max(1);
    (out_w, out_h)
}

/// Converts top-down BGRA bytes into packed RGB bytes.
fn bgra_to_rgb(bgra: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity((bgra.len() / 4) * 3);
    for px in bgra.as_chunks::<4>().0 {
        rgb.push(px[2]);
        rgb.push(px[1]);
        rgb.push(px[0]);
    }
    rgb
}

fn encode_jpeg_base64(frame: &RawBgraFrame, quality: u8) -> Result<String> {
    let rgb = bgra_to_rgb(&frame.data);
    let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_raw(frame.width, frame.height, rgb)
        .ok_or_else(|| {
            anyhow!(
                "invalid BGRA frame dimensions {}x{}",
                frame.width,
                frame.height
            )
        })?;
    let mut buf = Cursor::new(Vec::new());
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality);
    encoder
        .encode_image(&img)
        .context("failed to encode screenshot as JPEG")?;
    Ok(base64::engine::general_purpose::STANDARD.encode(buf.into_inner()))
}

fn parse_crop(crop: &str) -> Result<(i32, i32, i32, i32)> {
    let parts: Vec<i32> = crop
        .split(',')
        .map(|p| p.trim().parse::<i32>())
        .collect::<std::result::Result<Vec<_>, _>>()
        .context("crop must be 'x,y,w,h'")?;
    if parts.len() != 4 || parts[2] <= 0 || parts[3] <= 0 {
        return Err(anyhow!("crop must be 'x,y,w,h' with positive width/height"));
    }
    Ok((parts[0], parts[1], parts[2], parts[3]))
}

#[cfg(windows)]
pub fn capture_raw_bgra_frame(
    scope: ScreenshotScope,
    resolution: ScreenResolution,
) -> Result<RawBgraFrame> {
    let (target_hwnd, (left, top, width, height)) = match scope {
        ScreenshotScope::Window => {
            let fg = platform::foreground_hwnd();
            let rect = fg
                .and_then(platform::window_rect)
                .unwrap_or_else(platform::primary_screen);
            (fg, rect)
        }
        ScreenshotScope::Screen => (None, platform::primary_screen()),
    };

    let (out_w, out_h) = fit_dimensions(
        width.max(1) as u32,
        height.max(1) as u32,
        resolution.max_width(),
        resolution.max_height(),
    );
    let data = platform::capture_scaled_bgra(
        target_hwnd,
        left,
        top,
        width,
        height,
        out_w as i32,
        out_h as i32,
    )?;
    Ok(RawBgraFrame {
        width: out_w,
        height: out_h,
        data,
    })
}

#[cfg(not(windows))]
pub fn capture_raw_bgra_frame(
    _scope: ScreenshotScope,
    _resolution: ScreenResolution,
) -> Result<RawBgraFrame> {
    Err(anyhow!(
        "screenshot capture not implemented on this platform"
    ))
}

#[cfg(windows)]
pub fn capture_screenshot(
    scope: ScreenshotScope,
    resolution: ScreenResolution,
) -> Result<ScreenshotResult> {
    let frame = capture_raw_bgra_frame(scope, resolution)?;
    let base64_data = encode_jpeg_base64(&frame, resolution.jpeg_quality())?;
    Ok(ScreenshotResult {
        mime_type: "image/jpeg".to_string(),
        base64_data,
        width: frame.width,
        height: frame.height,
    })
}

#[cfg(not(windows))]
pub fn capture_screenshot(
    _scope: ScreenshotScope,
    _resolution: ScreenResolution,
) -> Result<ScreenshotResult> {
    Err(anyhow!(
        "screenshot capture not implemented on this platform"
    ))
}

#[cfg(windows)]
pub fn capture_snippet(
    window: Option<&str>,
    crop: Option<&str>,
    max_width: u32,
    resolution: ScreenResolution,
    _copy_to_clipboard: bool,
    save_path: Option<&str>,
) -> Result<SnippetResult> {
    let target_hwnd = window
        .and_then(platform::find_window_by_title)
        .or_else(platform::foreground_hwnd);

    let (base_left, base_top, base_w, base_h) = target_hwnd
        .and_then(platform::window_rect)
        .unwrap_or_else(platform::primary_screen);

    let (left, top, width, height) = if let Some(crop_str) = crop {
        let (cx, cy, cw, ch) = parse_crop(crop_str)?;
        (base_left + cx, base_top + cy, cw, ch)
    } else {
        (base_left, base_top, base_w, base_h)
    };

    let effective_max_w = if max_width > 0 {
        max_width
    } else {
        resolution.max_width()
    };
    let (out_w, out_h) = fit_dimensions(
        width.max(1) as u32,
        height.max(1) as u32,
        effective_max_w,
        resolution.max_height(),
    );

    let data = platform::capture_scaled_bgra(
        if crop.is_some() { None } else { target_hwnd },
        left,
        top,
        width,
        height,
        out_w as i32,
        out_h as i32,
    )?;

    let frame = RawBgraFrame {
        width: out_w,
        height: out_h,
        data,
    };

    let saved_path = if let Some(path) = save_path {
        let rgb = bgra_to_rgb(&frame.data);
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> =
            ImageBuffer::from_raw(frame.width, frame.height, rgb)
                .ok_or_else(|| anyhow!("invalid frame buffer"))?;
        if let Some(parent) = std::path::Path::new(path).parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        img.save(path)
            .with_context(|| format!("failed to save snippet to {path}"))?;
        Some(path.to_string())
    } else {
        None
    };

    let base64_data = encode_jpeg_base64(&frame, resolution.jpeg_quality())?;
    Ok(SnippetResult {
        mime_type: "image/jpeg".to_string(),
        base64_data,
        width: frame.width,
        height: frame.height,
        save_path: saved_path,
    })
}

#[cfg(not(windows))]
pub fn capture_snippet(
    _window: Option<&str>,
    _crop: Option<&str>,
    _max_width: u32,
    _resolution: ScreenResolution,
    _copy_to_clipboard: bool,
    _save_path: Option<&str>,
) -> Result<SnippetResult> {
    Err(anyhow!(
        "screenshot capture not implemented on this platform"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_resolution_max_width() {
        assert_eq!(ScreenResolution::P96.max_width(), 170);
        assert_eq!(ScreenResolution::P360.max_width(), 640);
        assert_eq!(ScreenResolution::P720.max_width(), 1280);
    }

    #[test]
    fn screen_resolution_from_str_loose() {
        assert_eq!(
            ScreenResolution::from_str_loose("360p"),
            ScreenResolution::P360
        );
        assert_eq!(
            ScreenResolution::from_str_loose("720"),
            ScreenResolution::P720
        );
        assert_eq!(
            ScreenResolution::from_str_loose("unknown"),
            ScreenResolution::P360
        );
    }

    #[test]
    fn screenshot_scope_default() {
        assert_eq!(ScreenshotScope::Window, ScreenshotScope::Window);
        assert_eq!(ScreenshotScope::Screen, ScreenshotScope::Screen);
    }

    #[test]
    fn fit_dimensions_preserves_aspect_without_upscale() {
        assert_eq!(fit_dimensions(1920, 1080, 640, 360), (640, 360));
        assert_eq!(fit_dimensions(320, 180, 640, 360), (320, 180));
        assert_eq!(fit_dimensions(0, 100, 640, 360), (1, 1));
    }

    #[test]
    fn bgra_to_rgb_swaps_channels() {
        let bgra = vec![10, 20, 30, 255, 40, 50, 60, 128];
        assert_eq!(bgra_to_rgb(&bgra), vec![30, 20, 10, 60, 50, 40]);
    }

    #[test]
    fn parse_crop_validates_format() {
        assert_eq!(parse_crop("10, 20, 300, 200").unwrap(), (10, 20, 300, 200));
        assert!(parse_crop("10,20,0,200").is_err());
        assert!(parse_crop("10,20").is_err());
    }
}
