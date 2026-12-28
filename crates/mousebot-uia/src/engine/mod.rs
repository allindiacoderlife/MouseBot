//! UIA engine: thread-safe handle to a dedicated accessibility worker.

pub mod windows;

pub use windows::UiaEngine;
