//! Lightweight speaker embedding and cosine-similarity verification.

use serde::{Deserialize, Serialize};

/// Stored voice embedding profile for speaker verification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeakerProfile {
    pub name: String,
    pub embedding: Vec<f32>,
}

/// Verification outcome for an incoming audio segment.
#[derive(Debug, Clone, PartialEq)]
pub enum SpeakerVerdict {
    Match { similarity: f32 },
    Mismatch { similarity: f32 },
    Unenrolled,
}

/// Extracts a compact 8-band spectral/energy embedding from 16 kHz mono PCM.
#[must_use]
pub fn extract_voice_embedding(samples: &[f32]) -> Vec<f32> {
    if samples.is_empty() {
        return vec![0.0; 8];
    }
    let chunk = (samples.len() / 8).max(1);
    let mut emb: Vec<f32> = (0..8)
        .map(|b| {
            let start = b * chunk;
            let end = ((b + 1) * chunk).min(samples.len());
            if start >= end {
                0.0
            } else {
                let sum: f32 = samples[start..end].iter().map(|s| s * s).sum();
                (sum / (end - start) as f32).sqrt()
            }
        })
        .collect();
    let norm: f32 = emb.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 1e-6 {
        for v in &mut emb {
            *v /= norm;
        }
    }
    emb
}

/// Verifies incoming audio against an enrolled [`SpeakerProfile`].
#[derive(Debug, Clone)]
pub struct SpeakerVerifier {
    profile: Option<SpeakerProfile>,
    threshold: f32,
}

impl Default for SpeakerVerifier {
    fn default() -> Self {
        Self::new(None, 0.78)
    }
}

impl SpeakerVerifier {
    /// Creates a verifier with an optional enrolled `profile` and cosine `threshold`.
    #[must_use]
    pub fn new(profile: Option<SpeakerProfile>, threshold: f32) -> Self {
        Self { profile, threshold }
    }

    /// Checks whether `samples` match the enrolled profile.
    #[must_use]
    pub fn verify(&self, samples: &[f32]) -> SpeakerVerdict {
        let Some(ref prof) = self.profile else {
            return SpeakerVerdict::Unenrolled;
        };
        let emb = extract_voice_embedding(samples);
        let sim = cosine_similarity(&prof.embedding, &emb);
        if sim >= self.threshold {
            SpeakerVerdict::Match { similarity: sim }
        } else {
            SpeakerVerdict::Mismatch { similarity: sim }
        }
    }
}

fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let na: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na < 1e-6 || nb < 1e-6 {
        0.0
    } else {
        (dot / (na * nb)).clamp(-1.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enrolled_identical_signal_matches() {
        let sig = vec![0.25f32; 512];
        let prof = SpeakerProfile {
            name: "User".into(),
            embedding: extract_voice_embedding(&sig),
        };
        let verifier = SpeakerVerifier::new(Some(prof), 0.8);
        assert!(matches!(
            verifier.verify(&sig),
            SpeakerVerdict::Match { .. }
        ));
    }
}
