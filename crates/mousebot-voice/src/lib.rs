//! MouseBot voice capture, resampling, VAD, speaker verification, and live steering.

pub mod asr;
pub mod capture;
pub mod corrector;
pub mod ffi;
pub mod resampler;
pub mod ring;
pub mod silero;
pub mod speaker;
pub mod speech_out;
pub mod steerer;
pub mod vad;

pub use asr::{AsrEvent, TinyAsrModels, TinyAsrSession, words_to_text};
pub use capture::{VoiceUiState, list_input_devices, probe_microphone};
pub use corrector::{ContextSpeechCorrector, CorrectionContext, CorrectionOutcome};
pub use ffi::TranscribeEngine;
pub use resampler::Resampler16k;
pub use ring::{AudioRingBuffer, TimestampedFrame};
pub use silero::{SileroVad, VadEngine};
pub use speaker::{SpeakerProfile, SpeakerVerdict, SpeakerVerifier, extract_voice_embedding};
pub use speech_out::SpeechFeedbackGuard;
pub use steerer::{
    DormantWakeDecision, IncrementalWordSteerer, SteerDecision, classify_dormant_wake,
    classify_speech_signal,
};
pub use vad::{SimpleVad, rms_energy};
