//! WASAPI / `cpal` microphone enumeration and readiness probing.

use anyhow::{Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait};
use serde::{Deserialize, Serialize};

/// Live voice subsystem UI state.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VoiceUiState {
    pub ready: bool,
    pub listening: bool,
    pub mic_name: String,
    pub partial_transcript: String,
    pub last_heard: String,
    pub rms_level: f32,
    pub last_error: Option<String>,
}

/// Lists available audio input device names (system default first).
#[must_use]
pub fn list_input_devices() -> Vec<String> {
    let host = cpal::default_host();
    let default_name = host.default_input_device().and_then(|d| d.name().ok());
    let mut names = Vec::new();
    if let Some(ref def) = default_name {
        names.push(def.clone());
    }
    if let Ok(devs) = host.input_devices() {
        for dev in devs {
            if let Ok(name) = dev.name()
                && !names.contains(&name)
            {
                names.push(name);
            }
        }
    }
    names
}

/// Probes the default (or named) input device and returns `(device_name, sample_rate, channels)`.
pub fn probe_microphone(preferred_name: Option<&str>) -> Result<(String, u32, u16)> {
    let host = cpal::default_host();
    let device = if let Some(name) = preferred_name {
        let mut found = None;
        if let Ok(devs) = host.input_devices() {
            for dev in devs {
                if dev.name().ok().as_deref() == Some(name) {
                    found = Some(dev);
                    break;
                }
            }
        }
        found.ok_or_else(|| anyhow!("input device '{name}' not found"))?
    } else {
        host.default_input_device()
            .ok_or_else(|| anyhow!("no default input microphone found"))?
    };

    let name = device.name().unwrap_or_else(|_| "Microphone".to_string());
    let cfg = device.default_input_config()?;
    Ok((name, cfg.sample_rate().0, cfg.channels()))
}
