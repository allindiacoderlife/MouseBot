//! Live incremental word steerer (roughly every 3 words) and wake-word classifier.

/// Decision emitted by [`IncrementalWordSteerer::push_partial`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SteerDecision {
    WaitForMore,
    SteerPartial { words: String },
    CancelImmediate,
}

/// Decision for dormant wake-word detection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DormantWakeDecision {
    Ignore,
    Wake { command: String },
}

/// Classifies whether a transcript contains a MouseBot wake phrase.
#[must_use]
pub fn classify_dormant_wake(transcript: &str) -> DormantWakeDecision {
    let trimmed = transcript.trim();
    let lower = trimmed.to_ascii_lowercase();
    for wake in ["hey mousebot", "mousebot"] {
        if let Some(pos) = lower.find(wake) {
            let tail = trimmed[pos + wake.len()..]
                .trim_start_matches([' ', ',', ':', ';', '.', '!', '?'])
                .to_string();
            return DormantWakeDecision::Wake { command: tail };
        }
    }
    DormantWakeDecision::Ignore
}

/// Classifies an immediate speech signal (`CancelImmediate` on stop/cancel).
#[must_use]
pub fn classify_speech_signal(transcript: &str) -> SteerDecision {
    let lower = transcript.trim().to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "stop" | "cancel" | "abort" | "halt" | "never mind"
    ) {
        return SteerDecision::CancelImmediate;
    }
    SteerDecision::SteerPartial {
        words: transcript.trim().to_string(),
    }
}

/// Emits live steering checkpoints every ~3 newly spoken words.
#[derive(Debug, Default)]
pub struct IncrementalWordSteerer {
    last_steered_words: usize,
}

impl IncrementalWordSteerer {
    /// Creates a new steerer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets word counter for a new utterance.
    pub fn reset(&mut self) {
        self.last_steered_words = 0;
    }

    /// Evaluates a partial transcript and emits `SteerPartial` every 3 new words.
    pub fn push_partial(&mut self, partial: &str) -> SteerDecision {
        if matches!(
            classify_speech_signal(partial),
            SteerDecision::CancelImmediate
        ) {
            return SteerDecision::CancelImmediate;
        }
        let word_count = partial.split_whitespace().count();
        if word_count >= self.last_steered_words + 3 {
            self.last_steered_words = word_count;
            SteerDecision::SteerPartial {
                words: partial.trim().to_string(),
            }
        } else {
            SteerDecision::WaitForMore
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steers_every_three_words_and_cancels_on_stop() {
        let mut s = IncrementalWordSteerer::new();
        assert_eq!(s.push_partial("open"), SteerDecision::WaitForMore);
        assert_eq!(s.push_partial("open notepad"), SteerDecision::WaitForMore);
        assert!(matches!(
            s.push_partial("open notepad now"),
            SteerDecision::SteerPartial { .. }
        ));
        assert_eq!(s.push_partial("stop"), SteerDecision::CancelImmediate);
    }

    #[test]
    fn detects_dormant_wake_phrase() {
        assert_eq!(
            classify_dormant_wake("hey mousebot, open calc"),
            DormantWakeDecision::Wake {
                command: "open calc".into()
            }
        );
        assert_eq!(
            classify_dormant_wake("random background chatter"),
            DormantWakeDecision::Ignore
        );
    }
}
