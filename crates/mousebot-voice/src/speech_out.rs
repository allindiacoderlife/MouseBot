//! TTS speech output feedback guard (prevents mic self-triggering during TTS playback).

use std::time::{Duration, Instant};

/// Tracks active TTS playback windows so microphone VAD can suppress speaker echo.
#[derive(Debug, Default)]
pub struct SpeechFeedbackGuard {
    speaking_until: Option<Instant>,
}

impl SpeechFeedbackGuard {
    /// Creates a new feedback guard.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks TTS output as active for `duration`.
    pub fn mark_speaking(&mut self, duration: Duration) {
        self.speaking_until = Some(Instant::now() + duration);
    }

    /// Clears the speaking state immediately (e.g. on user barge-in).
    pub fn clear(&mut self) {
        self.speaking_until = None;
    }

    /// Returns `true` if TTS is currently speaking.
    #[must_use]
    pub fn is_speaking(&self) -> bool {
        self.speaking_until
            .is_some_and(|until| Instant::now() < until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_tracks_active_tts_window() {
        let mut guard = SpeechFeedbackGuard::new();
        assert!(!guard.is_speaking());
        guard.mark_speaking(Duration::from_secs(2));
        assert!(guard.is_speaking());
        guard.clear();
        assert!(!guard.is_speaking());
    }
}
