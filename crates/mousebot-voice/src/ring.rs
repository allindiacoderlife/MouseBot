//! Ephemeral in-memory timestamped 16 kHz PCM ring buffer.

use std::collections::VecDeque;

/// A timestamped 16 kHz mono audio frame.
#[derive(Debug, Clone)]
pub struct TimestampedFrame {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub rms: f32,
    pub voiced: bool,
    pub samples: Vec<f32>,
}

/// Bounded ring buffer tracking `last_consumed_seq` across barge-in boundaries.
#[derive(Debug, Clone)]
pub struct AudioRingBuffer {
    frames: VecDeque<TimestampedFrame>,
    capacity: usize,
    next_seq: u64,
    last_consumed_seq: u64,
}

impl AudioRingBuffer {
    /// Creates a ring buffer holding at most `capacity_frames` (minimum 4).
    #[must_use]
    pub fn new(capacity_frames: usize) -> Self {
        let cap = capacity_frames.max(4);
        Self {
            frames: VecDeque::with_capacity(cap + 1),
            capacity: cap,
            next_seq: 1,
            last_consumed_seq: 0,
        }
    }

    /// Pushes a frame and returns its monotonic sequence number.
    pub fn push(&mut self, timestamp_ms: u64, rms: f32, voiced: bool, samples: Vec<f32>) -> u64 {
        let seq = self.next_seq;
        self.next_seq += 1;
        if self.frames.len() >= self.capacity {
            self.frames.pop_front();
        }
        self.frames.push_back(TimestampedFrame {
            seq,
            timestamp_ms,
            rms,
            voiced,
            samples,
        });
        seq
    }

    /// Returns all frames with `seq > last_consumed_seq` and advances `last_consumed_seq`.
    pub fn drain_unconsumed(&mut self) -> Vec<TimestampedFrame> {
        let out: Vec<TimestampedFrame> = self
            .frames
            .iter()
            .filter(|f| f.seq > self.last_consumed_seq)
            .cloned()
            .collect();
        if let Some(last) = out.last() {
            self.last_consumed_seq = last.seq;
        }
        out
    }

    /// Number of frames currently retained in the ring.
    #[must_use]
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    /// Returns `true` if no frames are buffered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_evicts_oldest_and_drains_unconsumed() {
        let mut ring = AudioRingBuffer::new(4);
        for i in 1..=6 {
            ring.push(i * 32, 0.05, true, vec![0.1; 16]);
        }
        assert_eq!(ring.len(), 4);
        let first = ring.drain_unconsumed();
        assert_eq!(first.len(), 4);
        assert_eq!(first[0].seq, 3);
        assert!(ring.drain_unconsumed().is_empty());
    }
}
