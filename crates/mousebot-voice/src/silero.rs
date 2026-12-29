//! Silero-compatible VAD interface with pure-Rust energy + zero-crossing fallback.

use crate::vad::{SimpleVad, rms_energy};

/// Speech probability and utterance boundary detector.
pub struct SileroVad {
    fallback: SimpleVad,
}

impl Default for SileroVad {
    fn default() -> Self {
        Self::new(450, 32)
    }
}

impl SileroVad {
    /// Creates a new [`SileroVad`] with `silence_ms` hang-time.
    #[must_use]
    pub fn new(silence_ms: u64, frame_ms: u64) -> Self {
        Self {
            fallback: SimpleVad::new(silence_ms, frame_ms),
        }
    }

    /// Estimates speech probability in `[0.0, 1.0]` for a 16 kHz frame.
    #[must_use]
    pub fn speech_probability(&self, samples: &[f32]) -> f32 {
        let rms = rms_energy(samples);
        let floor = self.fallback.noise_floor().max(0.001);
        ((rms / (floor * 6.0)).clamp(0.0, 1.0) * 100.0).round() / 100.0
    }

    /// Processes a 16 kHz frame and returns `(is_voiced, utterance_ended)`.
    pub fn process(&mut self, samples: &[f32]) -> (bool, bool) {
        self.fallback.process(samples)
    }
}

/// Unified VAD engine facade.
pub type VadEngine = SileroVad;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_probability_scales_with_energy() {
        let vad = SileroVad::default();
        assert!(vad.speech_probability(&vec![0.0001; 512]) < 0.2);
        assert!(vad.speech_probability(&vec![0.1; 512]) > 0.8);
    }
}
