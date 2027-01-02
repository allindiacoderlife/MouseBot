//! Pure-Rust on-device streaming speech recognition backed by `vendor/tinyasr`.

use anyhow::{Result, anyhow};
use std::path::Path;

/// Events emitted by [`TinyAsrSession`].
#[derive(Debug, Clone, PartialEq)]
pub enum AsrEvent {
    Partial(String),
    Commit(String),
    Replace(String),
    Eou { at_secs: f32, prob: f32 },
}

/// Loaded `tinyasr` recognizer + Silero VAD models (read-only, shareable across sessions).
pub struct TinyAsrModels {
    inner: tinyasr::Models,
}

impl TinyAsrModels {
    /// Returns the `tinyasr` format/API version.
    #[must_use]
    pub fn library_version() -> u32 {
        tinyasr::version()
    }

    /// Loads an uncompressed `.tzf` recognizer and `silero_vad.onnx` from disk.
    pub fn load_files(asr_path: &Path, vad_path: &Path) -> Result<Self> {
        let inner = tinyasr::Models::load_file(asr_path, vad_path)
            .map_err(|e| anyhow!("tinyasr load_file failed: {e}"))?;
        Ok(Self { inner })
    }

    /// Lists the language codes supported by the loaded recognizer model.
    #[must_use]
    pub fn langs(&self) -> Vec<&str> {
        self.inner.langs()
    }
}

/// Streaming 16 kHz mono speech recognition session.
pub struct TinyAsrSession<'a> {
    inner: tinyasr::Session<'a>,
}

impl<'a> TinyAsrSession<'a> {
    /// Starts a new recognition session for `lang` (e.g. `"en"`).
    pub fn new(models: &'a TinyAsrModels, lang: &str) -> Result<Self> {
        let inner = tinyasr::Session::new(&models.inner, lang, Default::default())
            .map_err(|e| anyhow!("tinyasr session init failed: {e}"))?;
        Ok(Self { inner })
    }

    /// Feeds 16 kHz mono `f32` PCM samples (in `[-1.0, 1.0]`) and returns recognition events.
    pub fn push_samples(&mut self, samples_16k: &[f32]) -> Vec<AsrEvent> {
        self.inner
            .push(samples_16k)
            .into_iter()
            .filter_map(map_event)
            .collect()
    }

    /// Flushes any remaining open words at the end of an utterance or recording.
    pub fn finish(mut self) -> Vec<AsrEvent> {
        self.inner
            .finish()
            .into_iter()
            .filter_map(map_event)
            .collect()
    }
}

/// Joins `tinyasr::Word` tokens into a single string, respecting `word.join`.
#[must_use]
pub fn words_to_text(words: &[tinyasr::Word]) -> String {
    let mut out = String::new();
    for w in words {
        if !w.join && !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&w.text);
    }
    out
}

fn map_event(event: tinyasr::Event) -> Option<AsrEvent> {
    match event {
        tinyasr::Event::Commit(words) => {
            let text = words_to_text(&words);
            (!text.is_empty()).then_some(AsrEvent::Commit(text))
        }
        tinyasr::Event::Replace(words) => {
            let text = words_to_text(&words);
            (!text.is_empty()).then_some(AsrEvent::Replace(text))
        }
        tinyasr::Event::Partial { open, tail } => {
            let mut combined = open;
            combined.extend(tail);
            let text = words_to_text(&combined);
            (!text.is_empty()).then_some(AsrEvent::Partial(text))
        }
        tinyasr::Event::Eou { at, p } => Some(AsrEvent::Eou {
            at_secs: at,
            prob: p,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_version_is_nonzero() {
        assert!(TinyAsrModels::library_version() > 0);
    }

    #[test]
    fn words_to_text_respects_join_flag() {
        let words = vec![
            tinyasr::Word {
                text: "Mouse".into(),
                start: 0.0,
                end: 0.2,
                join: false,
            },
            tinyasr::Word {
                text: "Bot".into(),
                start: 0.2,
                end: 0.4,
                join: true,
            },
            tinyasr::Word {
                text: "rocks!".into(),
                start: 0.4,
                end: 0.7,
                join: false,
            },
        ];
        assert_eq!(words_to_text(&words), "MouseBot rocks!");
    }
}
