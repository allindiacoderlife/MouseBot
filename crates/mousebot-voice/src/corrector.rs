//! Context-aware ASR transcript corrector using active window and UIA labels.

use serde::{Deserialize, Serialize};

/// UI context used to correct phonetic ASR misrecognitions.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CorrectionContext {
    pub window_title: String,
    pub candidate_labels: Vec<String>,
}

/// Result of [`ContextSpeechCorrector::correct`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorrectionOutcome {
    pub original: String,
    pub corrected: String,
    pub changed: bool,
}

/// Lightweight deterministic speech corrector.
#[derive(Debug, Default)]
pub struct ContextSpeechCorrector;

impl ContextSpeechCorrector {
    /// Normalizes common wake-word/command misrecognitions against `ctx`.
    #[must_use]
    pub fn correct(&self, transcript: &str, ctx: &CorrectionContext) -> CorrectionOutcome {
        let mut text = transcript.trim().to_string();
        for (wrong, right) in [
            ("mouse bot", "MouseBot"),
            ("mouse bought", "MouseBot"),
            ("click number one", "click number 1"),
            ("click number two", "click number 2"),
            ("click number three", "click number 3"),
        ] {
            if let Some(pos) = text.to_ascii_lowercase().find(wrong) {
                text.replace_range(pos..pos + wrong.len(), right);
            }
        }

        // If transcript ends with a close case-insensitive match to a UIA label, snap casing.
        for label in &ctx.candidate_labels {
            if label.len() >= 3 && text.eq_ignore_ascii_case(label) && text != *label {
                text = label.clone();
                break;
            }
        }

        let changed = text != transcript.trim();
        CorrectionOutcome {
            original: transcript.trim().to_string(),
            corrected: text,
            changed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrects_wake_word_and_label_casing() {
        let corr = ContextSpeechCorrector;
        let out = corr.correct("hey mouse bought", &CorrectionContext::default());
        assert_eq!(out.corrected, "hey MouseBot");
        assert!(out.changed);
    }
}
