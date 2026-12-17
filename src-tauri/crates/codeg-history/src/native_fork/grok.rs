//! A Grok Build session directory. Verified on grok 1.0.106: `session/resume`
//! and `session/load` reopen it, and the next prompt sends the seeded
//! messages, images included, to the model.
//!
//! `chat_history.jsonl` is what the model reads. `updates.jsonl` is the ACP
//! stream Grok replays and Codeg's parser reads; Grok only appends to it, so
//! its length is the cursor for what the agent adds later. `summary.json` is
//! required to resume.

use std::fs;
use std::io::Write;
use std::path::Path;

use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde_json::{json, Value};
use uuid::Uuid;

use super::seed::{SeedMessage, STUB_PROMPT};
use super::{publish_dir, timestamp, write_json_record, NativeForkError, Written};

/// RFC 3986 unreserved characters stay; everything else, `/` included, is
/// percent-encoded with upper-case hex.
const GROUP: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');
const MAX_GROUP_NAME: usize = 255;

/// The `sessions/<group>` folder Grok itself picks for `cwd`, and whether it
/// wants a `.cwd` file beside it. Grok resolves a session only in this folder,
/// computed from the exact cwd string the client sends.
fn group_name(cwd: &str) -> (String, bool) {
    let encoded = utf8_percent_encode(cwd, GROUP).to_string();
    if encoded.len() <= MAX_GROUP_NAME {
        return (encoded, false);
    }
    let last = cwd
        .rsplit(['/', '\\'])
        .find(|segment| !segment.is_empty())
        .unwrap_or("");
    let mut slug = String::new();
    let mut dash = false;
    for ch in last.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            dash = false;
        } else if !dash {
            slug.push('-');
            dash = true;
        }
    }
    let mut slug: String = slug.trim_matches('-').chars().take(40).collect();
    if slug.is_empty() {
        slug = "workspace".into();
    }
    let hash = blake3::hash(cwd.as_bytes());
    (format!("{slug}-{}", &hash.to_hex()[..16]), true)
}

/// The model the forked session runs: Grok's `[models].default`, else the
/// default its cached server settings name, else Grok's own fallback. An
/// unknown model resumes but fails the next prompt; Codeg then applies the
/// user's model choice for Grok over the ACP config options.
fn default_model(home: &Path) -> String {
    let configured = fs::read_to_string(home.join("config.toml"))
        .ok()
        .and_then(|raw| raw.parse::<toml_edit::Document>().ok())
        .and_then(|doc| {
            doc.get("models")?
                .get("default")?
                .as_str()
                .map(str::to_owned)
        });
    let cached = || {
        let raw = fs::read_to_string(home.join("settings_cache.json")).ok()?;
        let outer: Value = serde_json::from_str(&raw).ok()?;
        let payload: Value = serde_json::from_str(outer.get("payload")?.as_str()?).ok()?;
        payload
            .pointer("/settings/default_model")?
            .as_str()
            .map(str::to_owned)
    };
    configured
        .or_else(cached)
        .filter(|model| !model.trim().is_empty())
        .unwrap_or_else(|| "grok-4.6".into())
}

pub(super) fn write_session(
    home: &Path,
    cwd: &Path,
    id: &str,
    history: impl Iterator<Item = Result<SeedMessage, NativeForkError>>,
) -> Result<Written, NativeForkError> {
    let cwd_text = cwd.to_str().ok_or(NativeForkError::InvalidWorkspace)?;
    let (group, needs_cwd_file) = group_name(cwd_text);
    let group_dir = home.join("sessions").join(group);
    fs::create_dir_all(&group_dir)?;
    if needs_cwd_file {
        let marker = group_dir.join(".cwd");
        if !marker.exists() {
            let _ = fs::write(marker, cwd_text);
        }
    }
    let model = default_model(home);
    let staged = tempfile::Builder::new()
        .prefix(".codeg-fork-")
        .tempdir_in(&group_dir)?;
    let mut updates =
        std::io::BufWriter::new(fs::File::create(staged.path().join("updates.jsonl"))?);
    let mut chat =
        std::io::BufWriter::new(fs::File::create(staged.path().join("chat_history.jsonl"))?);
    let mut count = 0u32;
    let mut event = 1u64;
    let mut prompt_index = -1i64;
    let mut title = None;
    let mut first_at = None;
    let mut last_at = None;
    let mut line = |writer: &mut dyn Write,
                    at: chrono::DateTime<chrono::Utc>,
                    method: &str,
                    update: Value|
     -> Result<(), NativeForkError> {
        event += 1;
        let mut out = Vec::new();
        write_json_record(
            &mut out,
            &json!({
                "timestamp": at.timestamp(),
                "timestamp_us": at.timestamp_micros(),
                "method": method,
                "params": {
                    "sessionId": id,
                    "update": update,
                    "_meta": {"eventId": format!("{id}-{event}"), "agentTimestampMs": at.timestamp_millis()},
                },
            }),
        )?;
        writer.write_all(&out)?;
        Ok(())
    };
    for message in history {
        let message = message?;
        count = count.saturating_add(1);
        first_at.get_or_insert(message.at);
        last_at = Some(message.at);
        let text = message.text();
        if message.user {
            prompt_index += 1;
            if title.is_none() && !text.is_empty() && text != STUB_PROMPT {
                title = Some(crate::parsers::title_from_user_text(&text));
            }
            let meta = json!({"promptIndex": prompt_index, "modelId": model});
            if !text.is_empty() {
                line(
                    &mut updates,
                    message.at,
                    "session/update",
                    json!({
                        "sessionUpdate": "user_message_chunk",
                        "content": {"type": "text", "text": text},
                        "_meta": meta,
                    }),
                )?;
            }
            let mut content = vec![json!({
                "type": "text",
                "text": format!("<user_query>\n{text}\n</user_query>"),
            })];
            for (mime, data) in message.images() {
                line(
                    &mut updates,
                    message.at,
                    "session/update",
                    json!({
                        "sessionUpdate": "user_message_chunk",
                        "content": {"type": "image", "data": data, "mimeType": mime},
                        "_meta": meta,
                    }),
                )?;
                content.push(json!({"type": "image", "url": format!("data:{mime};base64,{data}")}));
            }
            write_json_record(
                &mut chat,
                &json!({"type": "user", "content": content, "prompt_index": prompt_index}),
            )?;
        } else {
            line(
                &mut updates,
                message.at,
                "session/update",
                json!({
                    "sessionUpdate": "agent_message_chunk",
                    "content": {"type": "text", "text": text},
                }),
            )?;
            // The seed alternates, so each reply closes its prompt's turn.
            line(
                &mut updates,
                message.at,
                "_x.ai/session/update",
                json!({
                    "sessionUpdate": "turn_completed",
                    "prompt_id": Uuid::new_v4().to_string(),
                    "stop_reason": "end_turn",
                }),
            )?;
            write_json_record(
                &mut chat,
                &json!({"type": "assistant", "content": text, "model_id": model}),
            )?;
        }
    }
    let updates = updates.into_inner().map_err(|err| err.into_error())?;
    updates.sync_all()?;
    let cursor = updates.metadata()?.len();
    let chat = chat.into_inner().map_err(|err| err.into_error())?;
    chat.sync_all()?;
    let now = chrono::Utc::now();
    let title = title.unwrap_or_else(|| "Forked conversation".into());
    let summary = json!({
        "info": {"id": id, "cwd": cwd_text},
        "session_summary": title,
        "generated_title": title,
        "created_at": timestamp(first_at.unwrap_or(now)),
        "updated_at": timestamp(last_at.unwrap_or(now)),
        "last_active_at": timestamp(now),
        "num_messages": event.saturating_sub(1),
        "num_chat_messages": count,
        "current_model_id": model,
        "chat_format_version": 1,
        "session_kind": "primary",
    });
    let file = fs::File::create(staged.path().join("summary.json"))?;
    serde_json::to_writer_pretty(&file, &summary)?;
    file.sync_all()?;
    // Windows refuses to rename a directory while files in it are open.
    drop((updates, chat, file));
    let path = group_dir.join(id);
    publish_dir(staged, &path)?;
    Ok(Written {
        path,
        extra: Vec::new(),
        count,
        cursor,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_names_match_grok() {
        assert_eq!(
            group_name("/tmp/a b/项目").0,
            "%2Ftmp%2Fa%20b%2F%E9%A1%B9%E7%9B%AE"
        );
        let long = format!("/tmp/{}/My Project!", "x".repeat(300));
        let (name, cwd_file) = group_name(&long);
        assert!(cwd_file);
        assert!(name.starts_with("my-project-"), "{name}");
        assert_eq!(name.len(), "my-project-".len() + 16);
    }

    #[test]
    fn blake3_matches_the_reference_vector() {
        assert_eq!(&blake3::hash(b"").to_hex()[..16], "af1349b9f5f9a1a6");
    }

    #[test]
    fn the_default_model_follows_grok_config() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(default_model(home.path()), "grok-4.6");
        fs::write(
            home.path().join("settings_cache.json"),
            serde_json::to_string(&json!({
                "payload": serde_json::to_string(&json!({"settings": {"default_model": "grok-4.7"}})).unwrap()
            }))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(default_model(home.path()), "grok-4.7");
        fs::write(
            home.path().join("config.toml"),
            "[models]\ndefault = \"company-grok\"\n",
        )
        .unwrap();
        assert_eq!(default_model(home.path()), "company-grok");
    }
}
