//! Merging adjacent streamed text into one wire envelope (fork).
//!
//! A model streams its reply as many small chunks and codeg emits one event
//! per chunk, each with its own `seq`. Sent as they are, that is one WebSocket
//! frame per ~18 characters — about 58 frames per 1000 characters, each
//! repeating the same ~150-byte envelope — and a reconnect's replay of a few
//! seconds of streaming is hundreds of envelopes the client applies one by one.
//!
//! Adjacent `content_delta`s (or `thinking`s) with the same parent are merged
//! into one envelope: the text concatenated, `seq` the LAST chunk's, and
//! `first_seq` the first one's. A client's cursor rule stays "highest applied
//! seq", so a client that does not know `first_seq` applies the merged text
//! once and advances to `seq` — exactly what it would have ended at applying
//! the chunks one by one. Everything else (tool calls, permissions, turn ends,
//! status) is never merged and never reordered: it flushes whatever text is
//! pending first.
//!
//! Only the WebSocket wire is affected: events, their `seq`s, the session
//! state, the recent-events ring, desktop IPC and in-process consumers all see
//! every chunk as before.

use std::sync::Arc;

use serde::{Serialize, Serializer};
use serde_json::Value;

use crate::acp::types::{AcpEvent, EventEnvelope};

/// Longest merged text; past it the envelope goes out and a new one starts.
pub const MAX_MERGED_TEXT: usize = 32 * 1024;

/// An envelope as written to the WebSocket: one event, or several adjacent
/// text chunks merged (boxed: an `EventEnvelope` is several hundred bytes).
#[derive(Debug, Clone)]
pub enum WireEnvelope {
    Single(Arc<EventEnvelope>),
    Merged(Box<MergedEnvelope>),
}

/// `{ first_seq, seq, connection_id, type, text, ... }` — the last chunk's
/// envelope with the merged text, plus the first chunk's seq.
#[derive(Debug, Clone, Serialize)]
pub struct MergedEnvelope {
    pub first_seq: u64,
    #[serde(flatten)]
    pub envelope: EventEnvelope,
}

impl Serialize for WireEnvelope {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            WireEnvelope::Single(envelope) => envelope.serialize(serializer),
            WireEnvelope::Merged(merged) => merged.serialize(serializer),
        }
    }
}

impl WireEnvelope {
    /// The highest seq this envelope covers.
    pub fn seq(&self) -> u64 {
        match self {
            WireEnvelope::Single(envelope) => envelope.seq,
            WireEnvelope::Merged(merged) => merged.envelope.seq,
        }
    }

    /// Upper-bound estimate of the serialized size.
    pub fn estimated_size(&self) -> usize {
        match self {
            WireEnvelope::Single(envelope) => {
                crate::acp::event_stream::estimate_envelope_size(envelope)
            }
            WireEnvelope::Merged(merged) => {
                crate::acp::event_stream::estimate_envelope_size(&merged.envelope) + 32
            }
        }
    }
}

/// Text, parent and message id of a mergeable event; `None` for everything
/// else. Chunks of different messages never merge: the merged envelope keeps
/// the last chunk's message id, and the transcript mapper names an item after
/// it.
fn text_part(event: &AcpEvent) -> Option<(bool, &str, &Option<String>, &Option<String>)> {
    match event {
        AcpEvent::ContentDelta {
            text,
            parent_tool_use_id,
            message_id,
        } => Some((false, text, parent_tool_use_id, message_id)),
        AcpEvent::Thinking {
            text,
            parent_tool_use_id,
            message_id,
        } => Some((true, text, parent_tool_use_id, message_id)),
        _ => None,
    }
}

/// Whether an event can ever take part in a merge.
pub fn is_mergeable(event: &AcpEvent) -> bool {
    text_part(event).is_some()
}

/// Builds one wire envelope out of a run of adjacent mergeable events.
#[derive(Debug)]
pub struct Run {
    first: Arc<EventEnvelope>,
    merged: Option<EventEnvelope>,
    text_len: usize,
}

impl Run {
    /// Start a run. `envelope` must be mergeable (callers check
    /// [`is_mergeable`]); a non-mergeable one makes a run of one.
    pub fn new(envelope: Arc<EventEnvelope>) -> Self {
        let text_len = text_part(&envelope.payload).map_or(0, |(_, t, _, _)| t.len());
        Run {
            first: envelope,
            merged: None,
            text_len,
        }
    }

    fn last_seq(&self) -> u64 {
        self.merged.as_ref().map_or(self.first.seq, |m| m.seq)
    }

    /// Append `next` if it continues this run: the very next seq, the same
    /// kind (text or thinking) and the same parent, and the merged text stays
    /// under [`MAX_MERGED_TEXT`]. Returns whether it was taken.
    pub fn try_push(&mut self, next: &EventEnvelope) -> bool {
        if next.seq != self.last_seq() + 1 || next.connection_id != self.first.connection_id {
            return false;
        }
        let Some((thinking, _, parent, message)) = text_part(&self.first.payload) else {
            return false;
        };
        let Some((next_thinking, next_text, next_parent, next_message)) =
            text_part(&next.payload)
        else {
            return false;
        };
        if thinking != next_thinking || parent != next_parent || message != next_message {
            return false;
        }
        if self.text_len + next_text.len() > MAX_MERGED_TEXT {
            return false;
        }
        let merged = self.merged.get_or_insert_with(|| (*self.first).clone());
        match &mut merged.payload {
            AcpEvent::ContentDelta { text, .. } | AcpEvent::Thinking { text, .. } => {
                text.push_str(next_text);
            }
            _ => unreachable!("a run only holds text"),
        }
        merged.seq = next.seq;
        self.text_len += next_text.len();
        true
    }

    pub fn finish(self) -> WireEnvelope {
        match self.merged {
            None => WireEnvelope::Single(self.first),
            Some(envelope) => WireEnvelope::Merged(Box::new(MergedEnvelope {
                first_seq: self.first.seq,
                envelope,
            })),
        }
    }
}

/// Merge a contiguous run of envelopes (a replay) into wire envelopes,
/// preserving order.
pub fn coalesce(events: Vec<Arc<EventEnvelope>>) -> Vec<WireEnvelope> {
    let mut out = Vec::new();
    let mut run: Option<Run> = None;
    for envelope in events {
        if let Some(current) = run.as_mut() {
            if current.try_push(&envelope) {
                continue;
            }
        }
        if let Some(done) = run.take() {
            out.push(done.finish());
        }
        if is_mergeable(&envelope.payload) {
            run = Some(Run::new(envelope));
        } else {
            out.push(WireEnvelope::Single(envelope));
        }
    }
    if let Some(done) = run {
        out.push(done.finish());
    }
    out
}

// ── Transcript events (`agent://event`, protocol 0.61+) ──────────────────────
//
// The published transcript sends each streamed chunk as its own
// `item.append_text` envelope on the global `agent://event` channel. This is
// the same merge as above, on the JSON payload as it is broadcast: adjacent
// appends to one channel of one item whose `from` continues are one envelope
// with the last `seq`, `first_seq` of the first, and the texts joined.

/// Whether `payload` is a transcript `item.append_text` envelope.
pub fn is_text_append(payload: &Value) -> bool {
    payload.get("type").and_then(Value::as_str) == Some("item.append_text")
}

/// Builds one wire payload out of a run of adjacent `item.append_text`
/// envelopes of one item channel.
#[derive(Debug, Clone)]
pub struct AppendRun {
    payload: Value,
    first_seq: u64,
    last_seq: u64,
    connection_id: String,
    item_id: String,
    channel: String,
    from: u64,
    text_bytes: usize,
}

impl AppendRun {
    /// Start a run from an `item.append_text` envelope's payload.
    pub fn new(payload: &Value) -> Option<Self> {
        if !is_text_append(payload) {
            return None;
        }
        let field = |name: &str| payload.get(name).and_then(Value::as_str);
        let seq = payload.get("seq").and_then(Value::as_u64)?;
        let from = payload.get("from").and_then(Value::as_u64)?;
        let connection_id = field("connection_id")?.to_string();
        let item_id = field("item_id")?.to_string();
        let channel = field("channel")?.to_string();
        let text = payload.get("text").and_then(Value::as_str).unwrap_or("");
        Some(AppendRun {
            payload: payload.clone(),
            first_seq: seq,
            last_seq: seq,
            connection_id,
            item_id,
            channel,
            from,
            text_bytes: text.len(),
        })
    }

    /// Append `next` if it continues this run: the very next seq, the same
    /// connection, item and channel, `from` where this run ends, and the
    /// merged text stays under [`MAX_MERGED_TEXT`]. Returns whether it was
    /// taken.
    pub fn try_push(&mut self, next: &Value) -> bool {
        if !is_text_append(next) {
            return false;
        }
        let seq = next.get("seq").and_then(Value::as_u64);
        if seq != Some(self.last_seq + 1) {
            return false;
        }
        if next.get("connection_id").and_then(Value::as_str) != Some(&self.connection_id)
            || next.get("item_id").and_then(Value::as_str) != Some(&self.item_id)
            || next.get("channel").and_then(Value::as_str) != Some(&self.channel)
        {
            return false;
        }
        let from = next.get("from").and_then(Value::as_u64);
        if from != Some(self.from + self.text_bytes as u64) {
            return false;
        }
        let Some(text) = next.get("text").and_then(Value::as_str) else {
            return false;
        };
        if self.text_bytes + text.len() > MAX_MERGED_TEXT {
            return false;
        }
        let Some(map) = self.payload.as_object_mut() else {
            return false;
        };
        let merged = match map.get("text").and_then(Value::as_str) {
            Some(existing) => {
                let mut merged = String::with_capacity(existing.len() + text.len());
                merged.push_str(existing);
                merged.push_str(text);
                merged
            }
            None => text.to_string(),
        };
        map.insert("text".into(), Value::String(merged));
        self.last_seq = seq.expect("checked");
        self.text_bytes += text.len();
        true
    }

    /// The merged envelope: the last `seq`, `first_seq` of the first, the
    /// joined text and the first `from`.
    pub fn finish(self) -> Value {
        let mut payload = self.payload;
        if self.first_seq != self.last_seq {
            if let Some(map) = payload.as_object_mut() {
                map.insert("seq".into(), Value::Number(self.last_seq.into()));
                map.insert("first_seq".into(), Value::Number(self.first_seq.into()));
                map.insert("from".into(), Value::Number(self.from.into()));
            }
        }
        payload
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn env(seq: u64, payload: AcpEvent) -> Arc<EventEnvelope> {
        Arc::new(EventEnvelope {
            seq,
            connection_id: "c".into(),
            payload,
        })
    }

    fn text(seq: u64, t: &str) -> Arc<EventEnvelope> {
        env(
            seq,
            AcpEvent::ContentDelta {
                text: t.into(),
                parent_tool_use_id: None,
                message_id: None,
            },
        )
    }

    fn thought(seq: u64, t: &str) -> Arc<EventEnvelope> {
        env(
            seq,
            AcpEvent::Thinking {
                text: t.into(),
                parent_tool_use_id: None,
                message_id: None,
            },
        )
    }

    fn json(w: &WireEnvelope) -> Value {
        serde_json::to_value(w).unwrap()
    }

    #[test]
    fn adjacent_text_merges_into_one_envelope_with_the_last_seq() {
        let out = coalesce(vec![text(1, "a"), text(2, "b"), text(3, "c")]);
        assert_eq!(out.len(), 1);
        let v = json(&out[0]);
        assert_eq!(v["type"], "content_delta");
        assert_eq!(v["text"], "abc");
        assert_eq!(v["seq"], 3);
        assert_eq!(v["first_seq"], 1);
        assert_eq!(v["connection_id"], "c");
    }

    #[test]
    fn a_single_chunk_keeps_its_exact_shape() {
        let out = coalesce(vec![text(7, "solo")]);
        let v = json(&out[0]);
        assert!(v.get("first_seq").is_none(), "{v}");
        assert_eq!(
            v,
            serde_json::to_value(&*text(7, "solo")).unwrap(),
            "an unmerged envelope serializes exactly as before"
        );
    }

    #[test]
    fn other_events_are_barriers_and_keep_their_order() {
        let tool = env(3, AcpEvent::UsageUpdate { used: 1, size: 2 });
        let out = coalesce(vec![
            text(1, "a"),
            text(2, "b"),
            tool,
            text(4, "c"),
            text(5, "d"),
        ]);
        let types: Vec<Value> = out.iter().map(|w| json(w)["type"].clone()).collect();
        assert_eq!(types, ["content_delta", "usage_update", "content_delta"]);
        assert_eq!(json(&out[0])["text"], "ab");
        assert_eq!(json(&out[2])["text"], "cd");
        assert_eq!(json(&out[2])["first_seq"], 4);
    }

    #[test]
    fn text_and_thinking_and_different_parents_do_not_mix() {
        let child = env(
            3,
            AcpEvent::ContentDelta {
                text: "x".into(),
                parent_tool_use_id: Some("tool-1".into()),
                message_id: None,
            },
        );
        let out = coalesce(vec![
            thought(1, "t1"),
            thought(2, "t2"),
            child,
            text(4, "y"),
        ]);
        assert_eq!(out.len(), 3);
        assert_eq!(json(&out[0])["text"], "t1t2");
        assert_eq!(json(&out[1])["parent_tool_use_id"], "tool-1");
        assert_eq!(json(&out[2])["text"], "y");
    }

    #[test]
    fn a_gap_in_seq_ends_the_run() {
        let out = coalesce(vec![text(1, "a"), text(3, "b")]);
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn a_run_stops_at_the_size_cap() {
        let big = "x".repeat(MAX_MERGED_TEXT / 2 + 1);
        let out = coalesce(vec![text(1, &big), text(2, &big), text(3, "z")]);
        assert_eq!(out.len(), 2, "the second chunk would pass the cap");
        assert_eq!(json(&out[1])["text"], format!("{big}z"));
    }

    #[test]
    fn merged_text_is_what_applying_every_chunk_gives() {
        let chunks: Vec<Arc<EventEnvelope>> =
            (1..=50).map(|i| text(i, &format!("<{i}>"))).collect();
        let expected: String = (1..=50).map(|i| format!("<{i}>")).collect();
        let out = coalesce(chunks);
        let got: String = out
            .iter()
            .map(|w| json(w)["text"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(got, expected);
        assert_eq!(out.last().unwrap().seq(), 50);
    }

    fn append(
        seq: u64,
        conn: &str,
        item: &str,
        channel: &str,
        from: u64,
        text: &str,
    ) -> Value {
        serde_json::json!({
            "seq": seq,
            "connection_id": conn,
            "type": "item.append_text",
            "item_id": item,
            "channel": channel,
            "from": from,
            "text": text,
        })
    }

    #[test]
    fn transcript_appends_merge_and_keep_the_first_from() {
        let first = append(1, "c", "i", "text", 0, "a");
        let mut run = AppendRun::new(&first).unwrap();
        assert!(run.try_push(&append(2, "c", "i", "text", 1, "bc")));
        assert!(run.try_push(&append(3, "c", "i", "text", 3, "d")));
        let v = run.finish();
        assert_eq!(v["type"], "item.append_text");
        assert_eq!(v["seq"], 3);
        assert_eq!(v["first_seq"], 1);
        assert_eq!(v["from"], 0);
        assert_eq!(v["text"], "abcd");
        assert_eq!(v["item_id"], "i");
        assert_eq!(v["channel"], "text");
    }

    #[test]
    fn a_single_transcript_append_keeps_its_exact_shape() {
        let only = append(7, "c", "i", "text", 12, "solo");
        let run = AppendRun::new(&only).unwrap();
        assert_eq!(run.finish(), only);
    }

    #[test]
    fn transcript_appends_do_not_merge_across_items_channels_gaps_or_offsets() {
        let first = append(1, "c", "i", "text", 0, "a");
        for next in [
            append(2, "c", "j", "text", 1, "b"),
            append(2, "other", "i", "text", 1, "b"),
            append(2, "c", "i", "input", 1, "b"),
            append(3, "c", "i", "text", 1, "b"),
            append(2, "c", "i", "text", 2, "b"),
        ] {
            let mut run = AppendRun::new(&first).unwrap();
            assert!(!run.try_push(&next), "{next}");
            assert_eq!(run.finish(), first);
        }
        let not_append = serde_json::json!({
            "seq": 2, "connection_id": "c", "type": "item.close",
            "item_id": "i", "status": "completed",
        });
        assert!(AppendRun::new(&not_append).is_none());
    }

    #[test]
    fn a_transcript_run_stops_at_the_size_cap() {
        let big = "x".repeat(MAX_MERGED_TEXT / 2);
        let first = append(1, "c", "i", "text", 0, &big);
        let mut run = AppendRun::new(&first).unwrap();
        assert!(run.try_push(&append(2, "c", "i", "text", big.len() as u64, &big)));
        assert!(!run.try_push(&append(3, "c", "i", "text", 2 * big.len() as u64, "z")));
        let v = run.finish();
        assert_eq!(v["seq"], 2);
        assert_eq!(v["text"].as_str().unwrap().len(), MAX_MERGED_TEXT);
    }
}
