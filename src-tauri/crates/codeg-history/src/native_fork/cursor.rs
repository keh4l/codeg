//! A Cursor CLI ACP session: `acp-sessions/<id>/{store.db, meta.json}`.
//! Verified on cursor-agent 2026.12.04 against a local stand-in for Cursor's
//! servers: `session/load` replays the seeded turns, the next run request
//! carries the root, and the CLI keeps the seeded turns as the prefix of the
//! new root. Whether Cursor's own servers refresh the placeholder system and
//! context entries the way they refresh their own was not checked.
//!
//! `store.db` is a content-addressed blob store (id = SHA-256 of the data)
//! with protobuf messages (`agent.v1.*`) and the model history as JSON blobs.
//! The cursor for the agent's additions is the number of seeded turns.

use std::fs;
use std::path::Path;

use base64::{engine::general_purpose::STANDARD, Engine};
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::seed::{SeedMessage, STUB_PROMPT};
use super::{publish_dir, NativeForkError, Written};

/// `agent.v1.AgentMode.AGENT`.
const AGENT_MODE: u64 = 1;

fn varint(mut value: u64, out: &mut Vec<u8>) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn field_varint(no: u32, value: u64, out: &mut Vec<u8>) {
    varint(u64::from(no) << 3, out);
    varint(value, out);
}

fn field_bytes(no: u32, data: &[u8], out: &mut Vec<u8>) {
    varint((u64::from(no) << 3) | 2, out);
    varint(data.len() as u64, out);
    out.extend_from_slice(data);
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

struct Blobs<'c> {
    insert: rusqlite::Statement<'c>,
}

impl Blobs<'_> {
    fn put(&mut self, data: &[u8]) -> Result<[u8; 32], NativeForkError> {
        let id: [u8; 32] = Sha256::digest(data).into();
        self.insert.execute(params![hex(&id), data])?;
        Ok(id)
    }

    fn put_json(&mut self, value: &serde_json::Value) -> Result<[u8; 32], NativeForkError> {
        self.put(&serde_json::to_vec(value)?)
    }
}

fn millis(at: DateTime<Utc>) -> u64 {
    u64::try_from(at.timestamp_millis()).unwrap_or(0)
}

/// A prompt whose reply has not been seen yet.
struct OpenTurn {
    at: DateTime<Utc>,
    message_id: String,
    request_id: String,
    user_blob: [u8; 32],
}

/// The blob ids the root lists, in order.
#[derive(Default)]
struct Root {
    /// The model history (`root_prompt_messages_json`).
    prompts: Vec<[u8; 32]>,
    turns: Vec<[u8; 32]>,
    /// `(duration, start)` in milliseconds, one per turn.
    timings: Vec<(u64, u64)>,
}

impl Root {
    fn open(
        &mut self,
        blobs: &mut Blobs<'_>,
        message: &SeedMessage,
        text: &str,
    ) -> Result<OpenTurn, NativeForkError> {
        let message_id = Uuid::new_v4().to_string();
        let request_id = Uuid::new_v4().to_string();
        let at = millis(message.at);
        let mut context = Vec::new();
        let mut model_content = Vec::new();
        for (mime, data) in message.images() {
            let Ok(bytes) = STANDARD.decode(data) else {
                continue;
            };
            let mut image = Vec::new();
            field_bytes(1, &blobs.put(&bytes)?, &mut image);
            field_bytes(2, Uuid::new_v4().to_string().as_bytes(), &mut image);
            field_bytes(7, mime.as_bytes(), &mut image);
            field_bytes(1, &image, &mut context);
            model_content.push(json!({
                "type": "image",
                "image": {"__type": "Uint8Array", "hex": hex(&bytes)},
                "mimeType": mime,
            }));
        }
        model_content.push(json!({
            "type": "text",
            "text": format!(
                "<timestamp>{}</timestamp>\n<user_query>\n{text}\n</user_query>",
                message.at.format("%A, %b %-d, %Y, %-I:%M %p (UTC)")
            ),
        }));
        self.prompts.push(blobs.put_json(&json!({
            "role": "user",
            "content": model_content,
            "providerOptions": {"cursor": {"requestId": request_id}},
        }))?);
        let mut user = Vec::new();
        field_bytes(1, text.as_bytes(), &mut user);
        field_bytes(2, message_id.as_bytes(), &mut user);
        if !context.is_empty() {
            // `selected_context`, whose repeated field 1 holds the images.
            field_bytes(3, &context, &mut user);
        }
        field_varint(4, AGENT_MODE, &mut user);
        field_bytes(17, message_id.as_bytes(), &mut user);
        field_varint(25, at, &mut user);
        field_varint(26, at, &mut user);
        Ok(OpenTurn {
            at: message.at,
            message_id,
            request_id,
            user_blob: blobs.put(&user)?,
        })
    }

    fn close(
        &mut self,
        blobs: &mut Blobs<'_>,
        turn: OpenTurn,
        reply: Option<&SeedMessage>,
    ) -> Result<(), NativeForkError> {
        let start = millis(turn.at);
        let mut end = start;
        let mut agent_turn = Vec::new();
        field_bytes(1, &turn.user_blob, &mut agent_turn);
        if let Some(reply) = reply {
            end = end.max(millis(reply.at));
            let text = reply.text();
            let mut message = Vec::new();
            field_bytes(1, text.as_bytes(), &mut message);
            field_varint(2, millis(reply.at), &mut message);
            field_varint(3, end, &mut message);
            let mut step = Vec::new();
            field_bytes(1, &message, &mut step);
            field_bytes(2, &blobs.put(&step)?, &mut agent_turn);
            self.prompts.push(blobs.put_json(&json!({
                "role": "assistant",
                "content": [{"type": "text", "text": text}],
                "id": "1",
            }))?);
        }
        field_bytes(3, turn.request_id.as_bytes(), &mut agent_turn);
        field_bytes(10, turn.message_id.as_bytes(), &mut agent_turn);
        let mut wrapped = Vec::new();
        field_bytes(1, &agent_turn, &mut wrapped);
        self.turns.push(blobs.put(&wrapped)?);
        self.timings.push((end - start, start));
        Ok(())
    }
}

pub(super) fn write_session(
    config: &Path,
    cwd: &Path,
    id: &str,
    history: impl Iterator<Item = Result<SeedMessage, NativeForkError>>,
) -> Result<Written, NativeForkError> {
    let cwd_text = cwd.to_str().ok_or(NativeForkError::InvalidWorkspace)?;
    let sessions = config.join("acp-sessions");
    fs::create_dir_all(&sessions)?;
    let staged = tempfile::Builder::new()
        .prefix(".codeg-fork-")
        .tempdir_in(&sessions)?;
    let mut conn = Connection::open(staged.path().join("store.db"))?;
    conn.execute_batch(
        "PRAGMA user_version = 1;
         CREATE TABLE blobs (id TEXT PRIMARY KEY, data BLOB);
         CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);",
    )?;
    let txn = conn.transaction()?;
    let mut count = 0u32;
    let mut title = None;
    let mut created = None;
    let mut root = Root::default();
    {
        let mut blobs = Blobs {
            insert: txn.prepare("INSERT OR IGNORE INTO blobs (id, data) VALUES (?1, ?2)")?,
        };
        // The seed alternates, opening with a prompt: each prompt and the
        // reply after it make one Cursor turn.
        let mut open: Option<OpenTurn> = None;
        for message in history {
            let message = message?;
            count = count.saturating_add(1);
            created.get_or_insert(message.at);
            if !message.user {
                if let Some(turn) = open.take() {
                    root.close(&mut blobs, turn, Some(&message))?;
                }
                continue;
            }
            if let Some(turn) = open.take() {
                root.close(&mut blobs, turn, None)?;
            }
            let text = message.text();
            if title.is_none() && !text.is_empty() && text != STUB_PROMPT {
                title = Some(crate::parsers::title_from_user_text(&text));
            }
            open = Some(root.open(&mut blobs, &message, &text)?);
        }
        if let Some(turn) = open.take() {
            root.close(&mut blobs, turn, None)?;
        }
        let Root {
            prompts,
            turns,
            timings,
        } = &root;
        // Cursor's own roots open with a system entry and a context entry,
        // which its servers replace when their fingerprint or completeness
        // map no longer matches. Empty maps never match.
        let head = [
            blobs.put_json(&json!({
                "role": "system",
                "content": "You are a coding agent.",
                "providerOptions": {"cursor": {"systemPromptFingerprint": {}}},
            }))?,
            blobs.put_json(&json!({
                "role": "user",
                "content": format!("<user_info>\nWorkspace Path: {cwd_text}\n</user_info>"),
                "providerOptions": {"cursor": {"requestContextCompleteness": {}}},
            }))?,
        ];
        let created_ms = millis(created.unwrap_or_else(Utc::now));
        let mut state = Vec::new();
        for prompt in head.iter().chain(prompts) {
            field_bytes(1, prompt, &mut state);
        }
        for turn in turns {
            field_bytes(8, turn, &mut state);
        }
        let uri = url::Url::from_file_path(cwd).map_err(|_| NativeForkError::InvalidWorkspace)?;
        field_bytes(9, uri.as_str().as_bytes(), &mut state);
        field_varint(10, AGENT_MODE, &mut state);
        for (duration, start) in timings {
            let mut timing = Vec::new();
            if *duration > 0 {
                field_varint(1, *duration, &mut timing);
            }
            field_varint(2, *start, &mut timing);
            field_bytes(14, &timing, &mut state);
        }
        field_bytes(22, b"cli", &mut state);
        field_varint(26, created_ms, &mut state);
        let root_id = blobs.put(&state)?;
        let key = [Uuid::new_v4().into_bytes(), Uuid::new_v4().into_bytes()].concat();
        let meta = json!({
            // Cursor sends this as the conversation id; it must be the
            // directory name.
            "agentId": id,
            "latestRootBlobId": hex(&root_id),
            "name": title.clone().unwrap_or_else(|| "Forked conversation".into()),
            "mode": "default",
            "isRunEverything": false,
            "createdAt": created_ms,
            "blobEncryptionKey": hex(&key),
        });
        txn.execute(
            "INSERT INTO meta (key, value) VALUES ('0', ?1)",
            [hex(serde_json::to_string(&meta)?.as_bytes())],
        )?;
    }
    txn.commit()?;
    conn.close().map_err(|(_, err)| err)?;
    let mut sidecar = json!({"schemaVersion": 1, "cwd": cwd_text});
    if let Some(title) = &title {
        sidecar["title"] = json!(title);
    }
    fs::write(
        staged.path().join("meta.json"),
        serde_json::to_vec(&sidecar)?,
    )?;
    let path = sessions.join(id);
    publish_dir(staged, &path)?;
    Ok(Written {
        path,
        extra: Vec::new(),
        count,
        cursor: root.turns.len() as u64,
    })
}
