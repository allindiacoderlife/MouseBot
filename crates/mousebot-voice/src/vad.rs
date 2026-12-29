//! Adaptive, non-poisoning Voice Activity Detector (VAD).

/// Computes the root-mean-square energy of `samples`.
#[must_use]
pub fn rms_energy(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = samples.iter().map(|&s| s * s).sum();
    (sum_sq / samples.len() as f32).sqrt()
}

/// Adaptive VAD tracking the ambient noise floor asymmetrically.
#[derive(Debug, Clone)]
pub struct SimpleVad {
    noise_floor: f32,
    speech_frames: usize,
    silence_frames: usize,
    in_speech: bool,
    silence_limit_frames: usize,
}

impl SimpleVad {
    /// Creates a new [`SimpleVad`] where `silence_ms` of quiet ends an utterance.
    #[must_use]
    pub fn new(silence_ms: u64, frame_ms: u64) -> Self {
        let silence_limit_frames = ((silence_ms / frame_ms.max(1)).max(8)) as usize;
        Self {
            noise_floor: 0.0012,
            speech_frames: 0,
            silence_frames: 0,
            in_speech: false,
            silence_limit_frames,
        }
    }

    /// Resets per-utterance counters while preserving the learned `noise_floor`.
    pub fn reset_utterance(&mut self) {
        self.speech_frames = 0;
        self.silence_frames = 0;
        self.in_speech = false;
    }

    /// Returns `true` if currently inside a voiced utterance.
    #[must_use]
    pub fn is_in_speech(&self) -> bool {
        self.in_speech
    }

    /// Returns the current learned ambient noise floor.
    #[must_use]
    pub fn noise_floor(&self) -> f32 {
        self.noise_floor
    }

    /// Processes a single audio frame and returns `(voiced, utterance_ended)`.
    pub fn process(&mut self, samples: &[f32]) -> (bool, bool) {
        let rms = rms_energy(samples);
        let threshold = (self.noise_floor * 3.2).max(0.004);
        let voiced = rms >= threshold;

        if voiced {
            self.speech_frames += 1;
            self.silence_frames = 0;
            if self.speech_frames >= 2 {
                self.in_speech = true;
            }
            (true, false)
        } else {
            if rms < self.noise_floor {
                self.noise_floor = 0.85 * self.noise_floor + 0.15 * rms;
            } else if !self.in_speech {
                self.noise_floor = 0.99 * self.noise_floor + 0.01 * rms;
            }

            if self.in_speech {
                self.silence_frames += 1;
                if self.silence_frames >= self.silence_limit_frames {
                    self.reset_utterance();
                    return (false, true);
                }
            }
            (false, false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_speech_start_and_end() {
        let mut vad = SimpleVad::new(256, 32); // 8 frames silence limit
        let loud = vec![0.1f32; 512];
        let quiet = vec![0.0002f32; 512];

        assert_eq!(vad.process(&loud), (true, false));
        assert_eq!(vad.process(&loud), (true, false));
        assert!(vad.is_in_speech());

        let mut ended = false;
        for _ in 0..10 {
            if vad.process(&quiet).1 {
                ended = true;
                break;
            }
        }
        assert!(ended);
        assert!(!vad.is_in_speech());
    }
}
