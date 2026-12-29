//! Stateful windowed-sinc resampler converting arbitrary-rate interleaved PCM
//! into 16 kHz mono `f32` PCM with an 80 Hz DC-blocking high-pass filter.

use std::f64::consts::PI;

/// Stateful 16 kHz mono resampler.
pub struct Resampler16k {
    src_rate: u32,
    channels: usize,
    step: f64,
    phase: f64,
    buf: Vec<f32>,
    half_taps: usize,
    cutoff_ratio: f64,
    hp_prev_x: f32,
    hp_prev_y: f32,
}

impl Resampler16k {
    /// Creates a new resampler from `src_rate` Hz and `channels` interleaved channels to 16 kHz mono.
    #[must_use]
    pub fn new(src_rate: u32, channels: usize) -> Self {
        let src_rate = src_rate.max(8000);
        let channels = channels.max(1);
        let step = src_rate as f64 / 16000.0;
        let cutoff_ratio = if src_rate > 16000 { 0.90 / step } else { 0.95 };
        let half_taps = 8usize;
        Self {
            src_rate,
            channels,
            step,
            phase: half_taps as f64,
            buf: vec![0.0f32; half_taps * 2],
            half_taps,
            cutoff_ratio,
            hp_prev_x: 0.0,
            hp_prev_y: 0.0,
        }
    }

    /// Returns the configured source sample rate.
    #[must_use]
    pub fn src_rate(&self) -> u32 {
        self.src_rate
    }

    /// Pushes interleaved PCM samples and returns newly resampled 16 kHz mono samples.
    pub fn push_interleaved(&mut self, input: &[f32]) -> Vec<f32> {
        let frames = input.len() / self.channels;
        if frames == 0 {
            return Vec::new();
        }

        for f in 0..frames {
            let base = f * self.channels;
            let mut sum = 0.0f32;
            for ch in 0..self.channels {
                sum += input[base + ch];
            }
            self.buf.push(sum / self.channels as f32);
        }

        let mut out = Vec::with_capacity(((frames as f64) / self.step) as usize + 2);
        let limit = self.buf.len().saturating_sub(self.half_taps) as f64;
        while self.phase < limit {
            let center = self.phase.floor() as isize;
            let frac = self.phase - center as f64;
            let mut acc = 0.0f64;
            let mut norm = 0.0f64;
            for k in -(self.half_taps as isize)..=(self.half_taps as isize) {
                let idx = (center + k) as usize;
                let x = k as f64 - frac;
                let sinc = if x.abs() < 1e-6 {
                    1.0
                } else {
                    let px = PI * self.cutoff_ratio * x;
                    px.sin() / px
                };
                let win = 0.5 * (1.0 + (PI * (x / self.half_taps as f64)).cos());
                let w = sinc * win;
                acc += (self.buf[idx] as f64) * w;
                norm += w;
            }
            let sample = if norm.abs() > 1e-9 {
                (acc / norm) as f32
            } else {
                0.0
            };
            // 1-pole 80 Hz DC-blocking high-pass filter @ 16 kHz
            let hp = sample - self.hp_prev_x + 0.969 * self.hp_prev_y;
            self.hp_prev_x = sample;
            self.hp_prev_y = hp;
            out.push(hp.clamp(-1.0, 1.0));
            self.phase += self.step;
        }

        let keep_from = (self.phase.floor() as usize).saturating_sub(self.half_taps);
        if keep_from > 0 && keep_from < self.buf.len() {
            self.buf.drain(..keep_from);
            self.phase -= keep_from as f64;
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downsamples_48khz_stereo_to_16khz_mono() {
        let mut r = Resampler16k::new(48_000, 2);
        let input = vec![0.25f32; 4800 * 2]; // 100ms @ 48kHz stereo
        let out = r.push_interleaved(&input);
        // ~1600 samples expected for 100ms @ 16kHz
        assert!((1550..=1650).contains(&out.len()), "got {}", out.len());
    }
}
