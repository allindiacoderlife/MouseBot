//! Incremental streaming action parser for NDJSON lines and balanced-brace objects.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Maximum buffered bytes before rejecting an oversized stream record.
pub const MAX_STREAM_RECORD_BYTES: usize = 64 * 1024;

/// A validated action emitted from a provider stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamedAction {
    pub seq: u64,
    pub kind: String,
    pub payload: Value,
    pub is_consequential: bool,
    pub invalidates_elements: bool,
}

/// Events emitted by [`StreamingActionParser::push_chunk`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamParseEvent {
    Thought(String),
    Action(StreamedAction),
    Done { seq: u64, summary: String },
    Rejected { reason: String },
}

/// Returns `true` if `kind` changes state in a way that requires user confirmation.
#[must_use]
pub fn is_consequential_kind(kind: &str) -> bool {
    matches!(
        kind.trim().to_ascii_lowercase().as_str(),
        "open" | "send" | "post" | "buy" | "delete" | "submit_payment"
    )
}

/// Returns `true` if `kind` can navigate/change foreground windows and invalidate UIA IDs.
#[must_use]
pub fn is_navigation_kind(kind: &str) -> bool {
    matches!(
        kind.trim().to_ascii_lowercase().as_str(),
        "open" | "open_url" | "switch_tab" | "navigate"
    )
}

/// Incremental streaming parser supporting NDJSON lines (`{"kind":"click",...}`)
/// and balanced-brace JSON objects.
pub struct StreamingActionParser {
    buffer: String,
    last_seq: u64,
    terminal_seen: bool,
    failed: bool,
}

impl Default for StreamingActionParser {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamingActionParser {
    /// Creates a fresh streaming parser.
    #[must_use]
    pub fn new() -> Self {
        Self {
            buffer: String::new(),
            last_seq: 0,
            terminal_seen: false,
            failed: false,
        }
    }

    /// Returns `true` if a terminal or fatal parse error occurred.
    #[must_use]
    pub fn has_failed(&self) -> bool {
        self.failed
    }

    /// Feeds a streamed text chunk and returns any complete, validated events.
    pub fn push_chunk(&mut self, chunk: &str) -> Vec<StreamParseEvent> {
        if self.failed {
            return Vec::new();
        }
        self.buffer.push_str(chunk);
        if self.buffer.len() > MAX_STREAM_RECORD_BYTES {
            self.failed = true;
            return vec![StreamParseEvent::Rejected {
                reason: "stream record exceeded MAX_STREAM_RECORD_BYTES".to_string(),
            }];
        }

        let mut events = Vec::new();
        loop {
            let trimmed_start = self
                .buffer
                .find(|c: char| !c.is_whitespace())
                .unwrap_or(self.buffer.len());
            if trimmed_start > 0 {
                self.buffer.drain(..trimmed_start);
            }
            if self.buffer.is_empty() {
                break;
            }
            if !self.buffer.starts_with('{') {
                // Skip non-JSON line prefix (e.g. markdown fence ```json).
                if let Some(nl) = self.buffer.find('\n') {
                    self.buffer.drain(..=nl);
                    continue;
                }
                break;
            }

            let Some(end_idx) = find_balanced_object_end(&self.buffer) else {
                break;
            };
            let raw_obj: String = self.buffer.drain(..=end_idx).collect();
            let val: Value = match serde_json::from_str(&raw_obj) {
                Ok(v) => v,
                Err(e) => {
                    self.failed = true;
                    events.push(StreamParseEvent::Rejected {
                        reason: format!("invalid JSON object: {e}"),
                    });
                    break;
                }
            };

            if let Some(thought) = val.get("thought").and_then(Value::as_str)
                && !thought.trim().is_empty()
            {
                events.push(StreamParseEvent::Thought(thought.to_string()));
            }

            if let Some(kind) = val
                .get("kind")
                .or_else(|| val.get("op"))
                .or_else(|| val.get("tool"))
                .and_then(Value::as_str)
            {
                if self.terminal_seen {
                    self.failed = true;
                    events.push(StreamParseEvent::Rejected {
                        reason: "unexpected action after done".to_string(),
                    });
                    break;
                }
                let seq = val
                    .get("seq")
                    .and_then(Value::as_u64)
                    .unwrap_or(self.last_seq + 1);
                if seq <= self.last_seq {
                    self.failed = true;
                    events.push(StreamParseEvent::Rejected {
                        reason: format!("non-monotonic seq {seq} <= {}", self.last_seq),
                    });
                    break;
                }
                self.last_seq = seq;

                if kind.eq_ignore_ascii_case("done") {
                    self.terminal_seen = true;
                    let summary = val
                        .get("summary")
                        .and_then(Value::as_str)
                        .unwrap_or("done")
                        .to_string();
                    events.push(StreamParseEvent::Done { seq, summary });
                } else {
                    events.push(StreamParseEvent::Action(StreamedAction {
                        seq,
                        kind: kind.to_string(),
                        is_consequential: is_consequential_kind(kind),
                        invalidates_elements: is_navigation_kind(kind),
                        payload: val,
                    }));
                }
            }
        }
        events
    }
}

fn find_balanced_object_end(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escape = false;

    for (idx, ch) in s.char_indices() {
        if in_string {
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chunked_ndjson_actions_and_done() {
        let mut parser = StreamingActionParser::new();
        let e1 = parser.push_chunk("{\"seq\":1,\"kind\":\"click\",\"target\":");
        assert!(e1.is_empty());

        let e2 = parser.push_chunk("\"Submit\"}\n{\"seq\":2,\"kind\":\"done\",\"summary\":\"ok\"}");
        assert_eq!(e2.len(), 2);
        assert!(
            matches!(e2[0], StreamParseEvent::Action(ref a) if a.seq == 1 && a.kind == "click")
        );
        assert!(matches!(e2[1], StreamParseEvent::Done { seq: 2, .. }));
    }

    #[test]
    fn rejects_non_monotonic_sequence() {
        let mut parser = StreamingActionParser::new();
        let e1 = parser.push_chunk("{\"seq\":2,\"kind\":\"click\",\"target\":\"A\"}\n");
        assert_eq!(e1.len(), 1);
        let e2 = parser.push_chunk("{\"seq\":1,\"kind\":\"click\",\"target\":\"B\"}\n");
        assert!(matches!(e2[0], StreamParseEvent::Rejected { .. }));
        assert!(parser.has_failed());
    }
}
