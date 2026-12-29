//! Dynamic FFI loader for native speech-to-text libraries (`transcribe.dll`).

use anyhow::{Result, anyhow};
use std::path::Path;

/// Handle to a dynamically loaded native transcription engine.
pub struct TranscribeEngine {
    _lib: libloading::Library,
}

impl TranscribeEngine {
    /// Attempts to load a native transcription shared library from `path`.
    pub fn load(path: &Path) -> Result<Self> {
        if !path.is_file() {
            return Err(anyhow!(
                "native STT library not found at {}",
                path.display()
            ));
        }
        let lib = unsafe { libloading::Library::new(path) }
            .map_err(|e| anyhow!("failed to load {}: {e}", path.display()))?;
        Ok(Self { _lib: lib })
    }
}
