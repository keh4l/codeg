//! keh4l build: native mid-turn steering beyond `_session/steering`.
//!
//! Upstream steers claude-agent-acp ≥ 0.65.0 and codex-acp ≥ 2.4.0 with the
//! `_session/steering` extension (`connection.rs::send_steer_request`). These
//! agents have a native way of their own, ported from T3 Code:
//!
//! - **Grok** — `_x.ai/interject {sessionId, text, content?}`. The running tool
//!   finishes; the model reads the message at its next step. Acceptance is the
//!   delivery. Images ride along as `content`.
//! - **Kiro** — `_session/steer {sessionId, message}` → `{queued: true,
//!   messageId}`. Text only. Once the model reads it Kiro reports
//!   `session_info_update._meta.kiro.kind = "steering_injected"`, and the reply
//!   then ends with a `[STEERING steer-…: …]` note meant for Kiro's own UI,
//!   which [`KiroSteerNoteFilter`] drops from the stream.
//!
//! Antigravity and Devin use the upstream mid-turn prompt implementation.

use agent_client_protocol::schema::v1::{ContentBlock, Implementation, SessionId, SessionUpdate};
use agent_client_protocol::{Agent, ConnectionTo, UntypedMessage};

use crate::acp::connection::SteerOutcome;
use crate::acp::error::AcpError;
use crate::acp::types::PromptInputBlock;
use crate::models::agent::AgentType;

pub(super) use crate::acp::feedback::ForkSteerWire as SteerWire;
use crate::acp::feedback::NativeSteering;

const GROK_INTERJECT_METHOD: &str = "_x.ai/interject";
const KIRO_STEER_METHOD: &str = "_session/steer";
/// What Kiro answers on `initialize` (`agentInfo.name`), checked against 2.24.1.
const KIRO_AGENT_NAME: &str = "Kiro CLI Agent";

/// The extra wire an agent steers with, from what it said at `initialize`.
pub(in crate::acp) fn wire_for(
    agent_type: AgentType,
    agent_info: Option<&Implementation>,
) -> Option<NativeSteering> {
    let wire = match agent_type {
        AgentType::Grok => SteerWire::GrokInterject,
        AgentType::Kiro => SteerWire::KiroSteer,
        AgentType::Custom(_) if agent_info.is_some_and(|info| info.name == KIRO_AGENT_NAME) => {
            SteerWire::KiroSteer
        }
        _ => return None,
    };
    Some(NativeSteering::ForkWire(wire))
}

/// Kiro's native wire is text-only; other channels take prompt blocks.
pub(in crate::acp) fn accepts(native: Option<NativeSteering>, blocks: &[PromptInputBlock]) -> bool {
    native != Some(NativeSteering::ForkWire(SteerWire::KiroSteer))
        || blocks.iter().all(|b| matches!(b, PromptInputBlock::Text { .. }))
}

/// The plain text of a steer: text blocks, then a line per linked or embedded
/// resource so a text-only wire still names the file.
pub fn steer_text(blocks: &[PromptInputBlock]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for block in blocks {
        match block {
            PromptInputBlock::Text { text } => parts.push(text.clone()),
            PromptInputBlock::ResourceLink { uri, .. } | PromptInputBlock::Resource { uri, .. } => {
                parts.push(uri.clone())
            }
            PromptInputBlock::Image { .. } => {}
        }
    }
    parts.join("\n\n")
}

pub(crate) fn grok_interject_params(
    session_id: &str,
    blocks: &[PromptInputBlock],
) -> serde_json::Value {
    let images: Vec<serde_json::Value> = crate::acp::connection::map_prompt_blocks(blocks.to_vec())
        .into_iter()
        .filter(|b| matches!(b, ContentBlock::Image(_)))
        .filter_map(|b| serde_json::to_value(b).ok())
        .collect();
    let mut params = serde_json::json!({
        "sessionId": session_id,
        "text": steer_text(blocks),
    });
    if !images.is_empty() {
        params["content"] = serde_json::Value::Array(images);
    }
    params
}

pub(crate) fn kiro_steer_params(
    session_id: &str,
    blocks: &[PromptInputBlock],
) -> serde_json::Value {
    serde_json::json!({ "sessionId": session_id, "message": steer_text(blocks) })
}

/// Grok answers `{status: "queued"}` (T3 reads it under `result`; both shapes
/// are accepted).
pub(crate) fn grok_accepted(raw: &serde_json::Value) -> bool {
    let status = |v: &serde_json::Value| {
        v.get("status").and_then(serde_json::Value::as_str) == Some("queued")
    };
    status(raw) || raw.get("result").is_some_and(status)
}

pub(crate) fn kiro_accepted(raw: &serde_json::Value) -> bool {
    raw.get("queued").and_then(serde_json::Value::as_bool) == Some(true)
}

/// Send a steer over a fork request wire (Grok / Kiro).
pub async fn send(
    cx: &ConnectionTo<Agent>,
    session_id: &SessionId,
    blocks: &[PromptInputBlock],
    wire: SteerWire,
) -> Result<SteerOutcome, AcpError> {
    let (method, params) = match wire {
        SteerWire::GrokInterject => (
            GROK_INTERJECT_METHOD,
            grok_interject_params(session_id.0.as_ref(), blocks),
        ),
        SteerWire::KiroSteer => (
            KIRO_STEER_METHOD,
            kiro_steer_params(session_id.0.as_ref(), blocks),
        ),
    };
    let request = UntypedMessage::new(method, params)
        .map_err(|e| AcpError::protocol(format!("Failed to build {method}: {e}")))?;
    let raw = cx
        .send_request_to(Agent, request)
        .block_task()
        .await
        .map_err(|e| AcpError::protocol(format!("{method} failed: {e}")))?;
    let accepted = match wire {
        SteerWire::GrokInterject => grok_accepted(&raw),
        SteerWire::KiroSteer => kiro_accepted(&raw),
    };
    if accepted {
        Ok(SteerOutcome::Injected)
    } else {
        Err(AcpError::protocol(format!(
            "{method} did not queue the message: {raw}"
        )))
    }
}

// ------------------------------------------------------------ Kiro's note

const KIRO_STEERING_NOTE: &str = "[STEERING steer-";

/// Drops Kiro's `[STEERING steer-…: …]` note from the streamed reply after an
/// injected steer, holding back a chunk end that may be the start of the note
/// until the next chunk shows otherwise (T3's `makeKiroSteeringNoteFilter`).
#[derive(Debug, Default)]
pub struct KiroSteerNoteFilter {
    active: bool,
    held: String,
    in_note: bool,
}

fn kiro_meta_kind(meta: Option<&serde_json::Map<String, serde_json::Value>>) -> Option<&str> {
    meta?.get("kiro")?.get("kind")?.as_str()
}

/// Length of the longest end of `text` that could still grow into the note.
fn note_prefix_len(text: &str) -> usize {
    let max = text.len().min(KIRO_STEERING_NOTE.len() - 1);
    for len in (1..=max).rev() {
        let start = text.len() - len;
        if !text.is_char_boundary(start) {
            continue;
        }
        if KIRO_STEERING_NOTE.starts_with(&text[start..]) {
            return len;
        }
    }
    0
}

impl KiroSteerNoteFilter {
    /// The visible part of one text chunk.
    pub fn filter_text(&mut self, chunk: &str) -> String {
        let mut pending = std::mem::take(&mut self.held) + chunk;
        let mut visible = String::new();
        while !pending.is_empty() {
            if self.in_note {
                match pending.find(']') {
                    Some(end) => {
                        pending = pending[end + 1..].to_string();
                        self.in_note = false;
                        continue;
                    }
                    None => {
                        pending.clear();
                        break;
                    }
                }
            }
            if let Some(start) = pending.find(KIRO_STEERING_NOTE) {
                visible.push_str(pending[..start].trim_end());
                pending = pending[start + KIRO_STEERING_NOTE.len()..].to_string();
                self.in_note = true;
                continue;
            }
            let held = note_prefix_len(&pending);
            let mut cut = pending.len() - held;
            // The space before a note that may be starting goes with it.
            if held > 0 {
                cut = pending[..cut].trim_end().len();
            }
            visible.push_str(&pending[..cut]);
            self.held = pending[cut..].to_string();
            pending.clear();
        }
        visible
    }
}

/// Apply the Kiro note filter to one session update. `None` drops it (a
/// chunk that was all note). Every other agent passes through untouched.
pub fn filter_update(
    agent_type: AgentType,
    mut update: SessionUpdate,
    filter: &mut KiroSteerNoteFilter,
) -> Option<SessionUpdate> {
    if agent_type != AgentType::Kiro {
        return Some(update);
    }
    match &mut update {
        SessionUpdate::SessionInfoUpdate(info) => {
            match kiro_meta_kind(info.meta.as_ref()) {
                Some("steering_injected") => {
                    *filter = KiroSteerNoteFilter {
                        active: true,
                        ..Default::default()
                    };
                }
                Some("steering_cleared") => *filter = KiroSteerNoteFilter::default(),
                _ => {}
            }
            Some(update)
        }
        SessionUpdate::AgentMessageChunk(chunk) if filter.active => {
            if let ContentBlock::Text(text) = &mut chunk.content {
                let visible = filter.filter_text(&text.text);
                if visible.is_empty() {
                    return None;
                }
                text.text = visible;
            }
            Some(update)
        }
        _ => Some(update),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(name: &str, version: &str) -> Implementation {
        Implementation::new(name, version)
    }

    #[test]
    fn wires_by_agent() {
        let kiro = Some(NativeSteering::ForkWire(SteerWire::KiroSteer));
        assert_eq!(
            wire_for(AgentType::Grok, None),
            Some(NativeSteering::ForkWire(SteerWire::GrokInterject))
        );
        assert_eq!(wire_for(AgentType::Kiro, None), kiro);
        assert_eq!(
            wire_for(AgentType::Custom("kiro-x"), Some(&info(KIRO_AGENT_NAME, "2.24.1"))),
            kiro
        );
        assert_eq!(wire_for(AgentType::Antigravity, None), None);
        assert_eq!(wire_for(AgentType::Gemini, None), None);
        assert_eq!(wire_for(AgentType::ClaudeCode, None), None);
    }

    #[test]
    fn kiro_takes_text_only() {
        let kiro = Some(NativeSteering::ForkWire(SteerWire::KiroSteer));
        let text = vec![PromptInputBlock::Text { text: "hi".into() }];
        let image = vec![PromptInputBlock::Image {
            data: "AAAA".into(),
            mime_type: "image/png".into(),
            uri: None,
        }];
        assert!(accepts(kiro, &text));
        assert!(!accepts(kiro, &image));
        assert!(accepts(Some(NativeSteering::SessionSteering), &image));
    }

    #[test]
    fn request_shapes() {
        let blocks = vec![
            PromptInputBlock::Text {
                text: "use env.ts".into(),
            },
            PromptInputBlock::Image {
                data: "AAAA".into(),
                mime_type: "image/png".into(),
                uri: None,
            },
        ];
        let grok = grok_interject_params("s1", &blocks);
        assert_eq!(grok["sessionId"], "s1");
        assert_eq!(grok["text"], "use env.ts");
        assert_eq!(grok["content"][0]["type"], "image");
        let text_only = grok_interject_params("s1", &blocks[..1]);
        assert!(text_only.get("content").is_none());
        let kiro = kiro_steer_params("s2", &blocks[..1]);
        assert_eq!(
            kiro,
            serde_json::json!({"sessionId": "s2", "message": "use env.ts"})
        );
    }

    #[test]
    fn acceptance() {
        assert!(grok_accepted(&serde_json::json!({"status": "queued"})));
        assert!(grok_accepted(
            &serde_json::json!({"result": {"status": "queued"}})
        ));
        assert!(!grok_accepted(&serde_json::json!({"status": "rejected"})));
        assert!(kiro_accepted(
            &serde_json::json!({"queued": true, "messageId": "m"})
        ));
        assert!(!kiro_accepted(&serde_json::json!({})));
    }

    #[test]
    fn kiro_note_is_dropped_across_chunks() {
        let mut f = KiroSteerNoteFilter {
            active: true,
            ..Default::default()
        };
        // The note closes the reply, split anywhere across chunks.
        let mut out = String::new();
        for chunk in ["Done.", " [STEER", "ING steer-12: use env.ts", "]"] {
            out.push_str(&f.filter_text(chunk));
        }
        assert_eq!(out, "Done.");
        // Text after it still shows.
        assert_eq!(f.filter_text("[STEERING steer-13: x] more"), " more");
        let mut f = KiroSteerNoteFilter {
            active: true,
            ..Default::default()
        };
        assert_eq!(f.filter_text("a [x]"), "a [x]");
        // A held prefix that turns out not to be the note comes back, with
        // the space held before it.
        assert_eq!(f.filter_text("value ["), "value");
        assert_eq!(f.filter_text("1, 2]"), " [1, 2]");
    }
}
