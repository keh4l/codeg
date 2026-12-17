//! Kiro CLI's `sessions/cli` pair, written by its v2 engine. Verified on
//! 2.24.1 and 3.11.1 with `session/load` and the model request of the next
//! prompt. Kiro 3.x opens it with `--agent-engine v2`, which the fork's
//! connection passes; its v3 engine would copy the session into a store the
//! history parser does not read.
//!
//! `<id>.jsonl` is the event log the model context is rebuilt from, append-only
//! afterwards. `<id>.json` holds the metadata Kiro rewrites at every turn end.
//! The log has to alternate prompt and reply, starting with a prompt and
//! ending with a reply, or the first prompt after the load fails.

use std::fs;
use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use uuid::Uuid;

use super::seed::SeedMessage;
use super::{
    publish, stage_file, timestamp, write_file, write_json_record, NativeForkError, Written,
};

fn image_format(mime: &str) -> Option<&'static str> {
    Some(match mime {
        "image/png" => "png",
        "image/jpeg" => "jpeg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => return None,
    })
}

/// A `user_turn_metadatas` entry with every field Kiro writes itself: Kiro
/// drops all seeded entries on its next rewrite when one is incomplete.
fn turn_metadata(message_ids: &[String], end: &str) -> Value {
    json!({
        "loop_id": {
            "agent_id": {"name": "kiro_default", "parent_id": null, "rand": null},
            "rand": rand_u32(),
        },
        "result": null,
        "message_ids": message_ids,
        "total_request_count": 0,
        "number_of_cycles": 0,
        "builtin_tool_uses": 0,
        "turn_duration": null,
        "end_reason": "UserTurnEnd",
        "end_timestamp": end,
        "input_token_count": 0,
        "output_token_count": 0,
        "cache_read_input_token_count": 0,
        "cache_write_input_token_count": 0,
        "model": null,
        "assistant_response_length": 0,
        "request_attempts": null,
        "context_usage_percentage": null,
        "final_context_usage_percentage": null,
        "metering_usage": [],
        "user_prompt_length": 0,
    })
}

fn rand_u32() -> u32 {
    let bytes = Uuid::new_v4().into_bytes();
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// Removes the metadata file when the fork is abandoned before the log is
/// published; [`super::NativeFork`] owns both files after that.
struct MetaGuard(Option<PathBuf>);

impl Drop for MetaGuard {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = fs::remove_file(path);
        }
    }
}

pub(super) fn write_session(
    root: &Path,
    cwd: &Path,
    id: &str,
    history: impl Iterator<Item = Result<SeedMessage, NativeForkError>>,
) -> Result<Written, NativeForkError> {
    let dir = root.join("sessions").join("cli");
    let cwd_text = cwd.to_str().ok_or(NativeForkError::InvalidWorkspace)?;
    let mut count = 0u32;
    let mut turns: Vec<(Vec<String>, String)> = Vec::new();
    let mut title: Option<String> = None;
    let mut first_at = None;
    let mut last_at = None;
    let log = dir.join(format!("{id}.jsonl"));
    let meta = dir.join(format!("{id}.json"));
    // The log is staged first and published last: a session id resolves only
    // once both files exist.
    let staged = stage_file(&log, |writer| {
        for message in history {
            let message = message?;
            count = count.saturating_add(1);
            first_at.get_or_insert(message.at);
            last_at = Some(message.at);
            let message_id = Uuid::new_v4().to_string();
            let text = message.text();
            let mut content = Vec::new();
            if !text.is_empty() {
                content.push(json!({"kind": "text", "data": text}));
            }
            let record = if message.user {
                for (mime, data) in message.images() {
                    let (Some(format), Ok(bytes)) = (image_format(mime), STANDARD.decode(data))
                    else {
                        continue;
                    };
                    // Kiro stores the bytes as a number array; a base64
                    // string would be read as the image's bytes themselves.
                    content.push(json!({
                        "kind": "image",
                        "data": {"format": format, "source": {"kind": "bytes", "data": bytes}},
                    }));
                }
                if title.is_none() && text != super::seed::STUB_PROMPT && !text.is_empty() {
                    title = Some(crate::parsers::title_from_user_text(&text));
                }
                turns.push((vec![message_id.clone()], timestamp(message.at)));
                json!({
                    "version": "v1", "kind": "Prompt",
                    "data": {
                        "message_id": message_id, "content": content,
                        "meta": {"timestamp": message.at.timestamp()},
                    },
                })
            } else {
                if let Some((ids, end)) = turns.last_mut() {
                    ids.push(message_id.clone());
                    *end = timestamp(message.at);
                }
                json!({
                    "version": "v1", "kind": "AssistantMessage",
                    "data": {"message_id": message_id, "content": content},
                })
            };
            write_json_record(writer, &record)?;
        }
        Ok(())
    })?;
    let now = chrono::Utc::now();
    let metadata = json!({
        "session_id": id,
        "cwd": cwd_text,
        "created_at": timestamp(first_at.unwrap_or(now)),
        "updated_at": timestamp(last_at.unwrap_or(now)),
        "title": title,
        "session_created_reason": "subagent",
        "session_state": {
            "version": "v1",
            "conversation_metadata": {
                "user_turn_metadatas": turns
                    .iter()
                    .map(|(ids, end)| turn_metadata(ids, end))
                    .collect::<Vec<_>>(),
                "last_context_usage": null,
                "user_turn_start_request": null,
                "last_request": null,
            },
            "rts_model_state": {
                "conversation_id": id, "model_info": null, "context_usage_percentage": null,
            },
            "permissions": {
                "filesystem": {
                    "allowed_read_paths": [cwd_text], "allowed_write_paths": [],
                    "denied_read_paths": [], "denied_write_paths": [],
                },
                "trusted_tools": [], "denied_tools": [], "allowed_commands": [],
            },
            "agent_name": null,
            "goal": null,
        },
    });
    let meta = write_file(meta, |writer| {
        serde_json::to_writer_pretty(&mut *writer, &metadata)?;
        Ok(())
    })?;
    let mut guard = MetaGuard(Some(meta));
    let cursor = staged.as_file().metadata()?.len();
    let log = publish(staged, log)?;
    Ok(Written {
        path: log,
        extra: guard.0.take().into_iter().collect(),
        count,
        cursor,
    })
}
