//! Write independent sessions that the target ACP client can resume. Only
//! conversation content is copied. Agent configuration, permissions, signed
//! reasoning and live tool state belong to the source session.
//!
//! Two copies are made. The archive (`archive`) keeps the turns for Codeg's
//! own timeline, tool cards included. The native session gets a seed
//! (`seed`): alternating prompts and replies, with tool calls as text, sized
//! to fit the target's context window.

mod antigravity;
pub mod archive;
mod cursor;
mod grok;
mod kiro;
mod seed;
pub mod source;

use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, SecondsFormat, Utc};
use serde_json::{json, Value};
use tempfile::NamedTempFile;
use uuid::Uuid;

use crate::models::message::MessageTurn;
use crate::models::AgentType;
use crate::parsers::{self, AgentEnv};
use seed::{SeedMessage, SeedPart, SeedStream, ToolPlan};

#[derive(Debug, thiserror::Error)]
pub enum NativeForkError {
    #[error("This agent cannot import a native fork.")]
    UnsupportedAgent,
    #[error("The conversation has no saved messages to fork.")]
    Empty,
    #[error("The agent's history directory must be an absolute path.")]
    InvalidHistoryRoot,
    #[error("The workspace path cannot be represented in an agent session.")]
    InvalidWorkspace,
    #[error("Claude Code uses a hashed session directory for this long workspace path.")]
    LongClaudeWorkspace,
    #[error("Could not write the target agent's session: {0}")]
    Io(#[from] io::Error),
    #[error("Could not serialize the target agent's session: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Could not access the fork history: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("The fork was cancelled.")]
    Cancelled,
    #[error("Could not read the session history: {0}")]
    History(#[from] parsers::ParseError),
}

pub fn supports_target(agent: AgentType) -> bool {
    matches!(
        agent,
        AgentType::ClaudeCode
            | AgentType::Codex
            | AgentType::Antigravity
            | AgentType::Kiro
            | AgentType::Cursor
            | AgentType::Grok
    )
}

/// A freshly published native session. Keep it only once a Codeg conversation
/// refers to it. A failed database insert removes it, never the source.
#[derive(Debug)]
pub struct NativeFork {
    session_id: String,
    /// The session file, or the session directory (Cursor, Grok).
    path: PathBuf,
    /// Other files of the session (Kiro's metadata).
    extra: Vec<PathBuf>,
    message_count: u32,
    cursor: u64,
    keep: bool,
}

impl NativeFork {
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn message_count(&self) -> u32 {
        self.message_count
    }

    /// Where the agent's own additions start: a byte offset into the session
    /// log, an Antigravity step index or a Cursor turn index.
    pub fn cursor(&self) -> u64 {
        self.cursor
    }

    pub fn keep(mut self) {
        self.keep = true;
    }
}

impl Drop for NativeFork {
    fn drop(&mut self) {
        if self.keep {
            return;
        }
        if self.path.is_dir() {
            let _ = fs::remove_dir_all(&self.path);
        } else {
            let _ = fs::remove_file(&self.path);
        }
        for path in &self.extra {
            let _ = fs::remove_file(path);
        }
    }
}

/// What a writer published.
struct Written {
    path: PathBuf,
    extra: Vec<PathBuf>,
    count: u32,
    cursor: u64,
}

pub fn write_fork(
    target: AgentType,
    env: &AgentEnv,
    cwd: &Path,
    turns: &[MessageTurn],
) -> Result<NativeFork, NativeForkError> {
    let plan = ToolPlan::for_turns(turns);
    write_fork_from(
        target,
        env,
        cwd,
        SeedStream::new(turns.iter().map(Ok::<_, NativeForkError>), plan),
    )
}

/// The input is pulled one message at a time. A native session is published
/// only after its records have been encoded and flushed.
fn write_fork_from(
    target: AgentType,
    env: &AgentEnv,
    cwd: &Path,
    messages: impl Iterator<Item = Result<SeedMessage, NativeForkError>>,
) -> Result<NativeFork, NativeForkError> {
    if !supports_target(target) {
        return Err(NativeForkError::UnsupportedAgent);
    }
    if !cwd.is_absolute() || cwd.to_str().is_none() {
        return Err(NativeForkError::InvalidWorkspace);
    }
    // Find the first message before creating any target files.
    let mut messages = messages;
    let first = messages.next().ok_or(NativeForkError::Empty)??;
    let history = std::iter::once(Ok(first)).chain(messages);
    let id = Uuid::new_v4().to_string();
    let root = match target {
        AgentType::ClaudeCode => parsers::claude::resolve_claude_projects_dir_for_env(env),
        AgentType::Codex => parsers::codex::resolve_codex_home_dir_for_env(env),
        AgentType::Antigravity => {
            parsers::antigravity::resolve_antigravity_sessions_dir_for_env(env)
        }
        AgentType::Kiro => parsers::kiro::resolve_kiro_home_dir_for_env(env),
        AgentType::Cursor => parsers::cursor::resolve_cursor_config_dir_for_env(env),
        AgentType::Grok => parsers::grok::resolve_grok_home_dir_for_env(env),
        _ => return Err(NativeForkError::UnsupportedAgent),
    };
    if !root.is_absolute() {
        return Err(NativeForkError::InvalidHistoryRoot);
    }
    let written = match target {
        AgentType::ClaudeCode => write_claude(&root, cwd, &id, history)?,
        AgentType::Codex => write_codex(&root, cwd, &id, history)?,
        AgentType::Antigravity => antigravity::write_trajectory(&root, cwd, &id, history)?,
        AgentType::Kiro => kiro::write_session(&root, cwd, &id, history)?,
        AgentType::Cursor => cursor::write_session(&root, cwd, &id, history)?,
        AgentType::Grok => grok::write_session(&root, cwd, &id, history)?,
        _ => return Err(NativeForkError::UnsupportedAgent),
    };
    let fork = NativeFork {
        session_id: id,
        path: written.path,
        extra: written.extra,
        message_count: written.count,
        cursor: written.cursor,
        keep: false,
    };
    if fork.message_count == 0 {
        return Err(NativeForkError::Empty);
    }
    Ok(fork)
}

fn timestamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn write_json_record(writer: &mut impl Write, value: &Value) -> Result<(), NativeForkError> {
    serde_json::to_writer(&mut *writer, value)?;
    writer.write_all(b"\n")?;
    Ok(())
}

/// Write a temporary file beside `path` and flush it to disk.
fn stage_file(
    path: &Path,
    render: impl FnOnce(&mut BufWriter<&mut fs::File>) -> Result<(), NativeForkError>,
) -> Result<NamedTempFile, NativeForkError> {
    let dir = path.parent().ok_or(NativeForkError::InvalidHistoryRoot)?;
    fs::create_dir_all(dir)?;
    let mut file = NamedTempFile::new_in(dir)?;
    {
        let mut writer = BufWriter::new(file.as_file_mut());
        render(&mut writer)?;
        writer.flush()?;
    }
    file.as_file().sync_all()?;
    Ok(file)
}

/// Move a staged file into place, never over an existing one.
fn publish(file: NamedTempFile, path: PathBuf) -> Result<PathBuf, NativeForkError> {
    file.persist_noclobber(&path).map_err(|err| err.error)?;
    Ok(path)
}

fn write_file(
    path: PathBuf,
    render: impl FnOnce(&mut BufWriter<&mut fs::File>) -> Result<(), NativeForkError>,
) -> Result<PathBuf, NativeForkError> {
    let file = stage_file(&path, render)?;
    publish(file, path)
}

/// Stage and publish an append-only session log. Its length is measured
/// before publishing, so nothing can fail between publishing and handing the
/// file to a [`NativeFork`] that cleans it up.
fn write_log(
    path: PathBuf,
    render: impl FnOnce(&mut BufWriter<&mut fs::File>) -> Result<u32, NativeForkError>,
) -> Result<Written, NativeForkError> {
    let mut count = 0;
    let file = stage_file(&path, |writer| {
        count = render(writer)?;
        Ok(())
    })?;
    let cursor = file.as_file().metadata()?.len();
    let path = publish(file, path)?;
    Ok(Written {
        path,
        extra: Vec::new(),
        count,
        cursor,
    })
}

/// Publish a directory built in a temporary sibling, so the agent never sees
/// a half-written session.
fn publish_dir(staged: tempfile::TempDir, path: &Path) -> Result<(), NativeForkError> {
    if path.try_exists()? {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists).into());
    }
    fs::rename(staged.path(), path)?;
    let _ = staged.keep();
    Ok(())
}

fn claude_project(cwd: &Path) -> Result<String, NativeForkError> {
    let name = cwd
        .to_str()
        .ok_or(NativeForkError::InvalidWorkspace)?
        .encode_utf16()
        .map(|ch| {
            if ch <= 127 && (ch as u8).is_ascii_alphanumeric() {
                ch as u8 as char
            } else {
                '-'
            }
        })
        .collect::<String>();
    if name.len() > 200 {
        // Long paths add a runtime-specific hash to the project directory.
        return Err(NativeForkError::LongClaudeWorkspace);
    }
    Ok(name)
}

fn write_claude(
    root: &Path,
    cwd: &Path,
    id: &str,
    history: impl Iterator<Item = Result<SeedMessage, NativeForkError>>,
) -> Result<Written, NativeForkError> {
    write_log(
        root.join(claude_project(cwd)?).join(format!("{id}.jsonl")),
        |writer| {
            let mut count = 0u32;
            let mut parent = None;
            for message in history {
                let message = message?;
                count = count.saturating_add(1);
                let uuid = Uuid::new_v4().to_string();
                let content = message
                    .parts
                    .iter()
                    .map(|part| match part {
                        SeedPart::Text(text) => json!({"type":"text","text":text}),
                        SeedPart::Image { mime, data } => json!({
                            "type": "image", "source": {"type":"base64","media_type":mime,"data":data}
                        }),
                    })
                    .collect::<Vec<_>>();
                let mut body = json!({"role":message.role(),"content":content});
                if !message.user {
                    body["id"] = json!(format!("msg_{}", Uuid::new_v4().simple()));
                    body["type"] = json!("message");
                    body["model"] = json!("<synthetic>");
                    body["stop_reason"] = json!("end_turn");
                    body["stop_sequence"] = Value::Null;
                    body["usage"] = json!({"input_tokens":0,"output_tokens":0});
                }
                write_json_record(
                    writer,
                    &json!({
                        "type":message.role(),"uuid":uuid,"parentUuid":parent,"isSidechain":false,
                        "codegCrossAgentFork": !message.user,
                        "userType":"external","entrypoint":"cli","version":"2.1.341","cwd":cwd,"sessionId":id,
                        "timestamp":timestamp(message.at),"message":body,
                    }),
                )?;
                parent = Some(uuid);
            }
            Ok(count)
        },
    )
}

fn codex_provider(root: &Path) -> Result<String, NativeForkError> {
    let config = match fs::read_to_string(root.join("config.toml")) {
        Ok(config) => config,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok("openai".into()),
        Err(err) => return Err(err.into()),
    };
    let doc = config
        .parse::<toml_edit::Document>()
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    Ok(doc
        .get("model_provider")
        .and_then(toml_edit::Item::as_str)
        .unwrap_or("openai")
        .to_owned())
}

fn write_codex(
    root: &Path,
    cwd: &Path,
    id: &str,
    history: impl Iterator<Item = Result<SeedMessage, NativeForkError>>,
) -> Result<Written, NativeForkError> {
    let provider = codex_provider(root)?;
    let now = Local::now();
    let session = root
        .join("sessions")
        .join(now.format("%Y/%m/%d").to_string())
        .join(format!(
            "rollout-{}-{id}.jsonl",
            now.format("%Y-%m-%dT%H-%M-%S")
        ));
    write_log(session, |writer| {
        let mut count = 0u32;
        let created = timestamp(now.to_utc());
        write_json_record(
            writer,
            &json!({
                "timestamp":created,"type":"session_meta","payload":{
                    "id":id,"session_id":id,"timestamp":created,"cwd":cwd,
                    "originator":"codex_cli_rs","cli_version":"0.0.0","source":"cli",
                    "model_provider":provider,
                }
            }),
        )?;
        for message in history {
            let message = message?;
            count = count.saturating_add(1);
            let mut images = Vec::new();
            let blocks = message
                .parts
                .iter()
                .map(|part| match part {
                    SeedPart::Text(text) if message.user => {
                        json!({"type":"input_text","text":text})
                    }
                    SeedPart::Text(text) => json!({"type":"output_text","text":text}),
                    SeedPart::Image { mime, data } => {
                        let image = format!("data:{mime};base64,{data}");
                        images.push(image.clone());
                        json!({"type":"input_image","image_url":image})
                    }
                })
                .collect::<Vec<_>>();
            let at = timestamp(message.at);
            write_json_record(
                writer,
                &json!({
                    "timestamp":at,"type":"response_item","payload":{
                        "type":"message","role":message.role(),"content":blocks,
                    }
                }),
            )?;
            let event = if message.user {
                json!({"type":"user_message","message":message.text(),"images":images,"local_images":[],"text_elements":[]})
            } else {
                json!({"type":"agent_message","message":message.text()})
            };
            write_json_record(
                writer,
                &json!({"timestamp":at,"type":"event_msg","payload":event}),
            )?;
        }
        Ok(count)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::message::{ContentBlock, TurnRole};

    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP438AAAAQBAYDFKhhdAAAAAElFTkSuQmCC";

    fn turn(role: TurnRole, blocks: Vec<ContentBlock>) -> MessageTurn {
        MessageTurn {
            id: String::new(),
            role,
            blocks,
            timestamp: Utc::now(),
            usage: None,
            duration_ms: None,
            model: None,
            completed_at: None,
            agent_message_id: None,
            send_id: None,
            extension_appended: Vec::new(),
        }
    }

    fn text(value: &str) -> ContentBlock {
        ContentBlock::Text { text: value.into() }
    }

    fn fixture() -> Vec<MessageTurn> {
        vec![
            turn(
                TurnRole::User,
                vec![
                    text("First user prompt"),
                    ContentBlock::Image {
                        data: PNG.into(),
                        mime_type: "image/png".into(),
                        uri: None,
                    },
                ],
            ),
            turn(
                TurnRole::Assistant,
                vec![
                    text("First assistant reply"),
                    ContentBlock::Thinking {
                        text: "private signed reasoning".into(),
                    },
                    ContentBlock::ToolUse {
                        tool_use_id: Some("old-call".into()),
                        tool_name: "read_file".into(),
                        input_preview: Some("runner.rs".into()),
                        status: None,
                        meta: None,
                    },
                    ContentBlock::ToolResult {
                        tool_use_id: Some("old-call".into()),
                        output_preview: Some("unexpected EOF".into()),
                        is_error: true,
                        agent_stats: None,
                        images: vec![],
                        exit_code: Some(1),
                    },
                ],
            ),
            turn(TurnRole::User, vec![text("第二条用户指令")]),
            turn(TurnRole::Assistant, vec![text("Last assistant reply")]),
        ]
    }

    fn env_for(root: &Path) -> AgentEnv {
        AgentEnv::from_overrides(
            [
                (
                    "CODEX_HOME".into(),
                    root.join("codex-home").to_string_lossy().into_owned(),
                ),
                (
                    "CLAUDE_CONFIG_DIR".into(),
                    root.join("claude-config").to_string_lossy().into_owned(),
                ),
                (
                    "GEMINI_HOME".into(),
                    root.join("gemini-home").to_string_lossy().into_owned(),
                ),
                (
                    "KIRO_HOME".into(),
                    root.join("kiro-home").to_string_lossy().into_owned(),
                ),
                (
                    "CURSOR_CONFIG_DIR".into(),
                    root.join("cursor-config").to_string_lossy().into_owned(),
                ),
                (
                    "GROK_HOME".into(),
                    root.join("grok-home").to_string_lossy().into_owned(),
                ),
            ]
            .into(),
        )
    }

    #[test]
    fn all_targets_reopen_the_copied_history_by_their_native_ids() {
        let temp = tempfile::tempdir().unwrap();
        let env = env_for(temp.path());
        let cwd = temp.path().join("workspace");
        fs::create_dir(&cwd).unwrap();
        let history = fixture();
        for agent in [
            AgentType::ClaudeCode,
            AgentType::Codex,
            AgentType::Antigravity,
            AgentType::Kiro,
            AgentType::Cursor,
            AgentType::Grok,
        ] {
            let fork =
                write_fork(agent, &env, &cwd, &history).unwrap_or_else(|e| panic!("{agent}: {e}"));
            assert_eq!(fork.message_count(), 4, "{agent}");
            let id = fork.session_id().to_owned();
            let native = fork.path.clone();
            fork.keep();
            assert!(native.exists());
            let loaded = parsers::build_agent_parser(agent, &env)
                .get_conversation(&id)
                .unwrap();
            assert_eq!(loaded.summary.id, id);
            assert_eq!(loaded.summary.agent_type, agent);
            assert_eq!(loaded.turns.len(), 4, "{agent}: {:?}", loaded.turns);
            assert!(matches!(loaded.turns[0].role, TurnRole::User));
            assert!(matches!(loaded.turns[1].role, TurnRole::Assistant));
            assert!(matches!(loaded.turns[2].role, TurnRole::User));
            assert!(matches!(loaded.turns[3].role, TurnRole::Assistant));
            assert_eq!(
                loaded.turns[0]
                    .blocks
                    .iter()
                    .filter(|part| matches!(
                        part, ContentBlock::Image { data, mime_type, .. }
                        if data == PNG && mime_type == "image/png"
                    ))
                    .count(),
                1,
                "{agent}: expected the imported image once"
            );
            assert!(loaded.turns.iter().all(|turn| turn.usage.is_none()));
            if matches!(agent, AgentType::ClaudeCode | AgentType::Kiro) {
                assert!(loaded.summary.model.is_none());
                assert!(loaded.turns.iter().all(|turn| turn.model.is_none()));
            }
            assert_eq!(
                loaded.summary.folder_path.as_deref(),
                Some(cwd.to_str().unwrap()),
                "{agent}"
            );
            // The new session is the target's own: nothing after the seed yet.
            let seed = archive::test_seed(&id, fork_cursor(agent, &env, &id));
            assert!(
                source::read_tail(agent, &env, &id, &seed)
                    .unwrap()
                    .turns
                    .is_empty(),
                "{agent}"
            );
            let json = serde_json::to_string(&loaded.turns).unwrap();
            for want in [
                "First user prompt",
                "First assistant reply",
                "runner.rs",
                "unexpected EOF",
                "第二条用户指令",
                "Last assistant reply",
            ] {
                assert!(json.contains(want), "{agent}: {want}: {json}");
            }
            assert!(!json.contains("old-call") && !json.contains("private signed reasoning"));
        }
    }

    #[test]
    fn abandoned_fork_removes_only_the_new_file() {
        let temp = tempfile::tempdir().unwrap();
        let env = env_for(temp.path());
        let cwd = temp.path().join("workspace");
        fs::create_dir(&cwd).unwrap();
        let history = fixture();
        let original = write_fork(AgentType::ClaudeCode, &env, &cwd, &history).unwrap();
        let before = fs::read(&original.path).unwrap();
        let path = original.path.clone();
        original.keep();
        let fork = write_fork(AgentType::ClaudeCode, &env, &cwd, &history).unwrap();
        let discarded = fork.path.clone();
        assert_ne!(path, discarded);
        drop(fork);
        assert!(!discarded.exists());
        assert_eq!(fs::read(path).unwrap(), before);
    }

    #[test]
    fn unsupported_or_empty_conversations_do_not_write_agent_files() {
        let temp = tempfile::tempdir().unwrap();
        let env = env_for(temp.path());
        let cwd = temp.path();
        assert!(matches!(
            write_fork(AgentType::OpenCode, &env, cwd, &fixture()),
            Err(NativeForkError::UnsupportedAgent)
        ));
        assert!(matches!(
            write_fork(AgentType::Antigravity, &env, cwd, &[]),
            Err(NativeForkError::Empty)
        ));
        assert_eq!(fs::read_dir(cwd).unwrap().count(), 0);
    }
    #[test]
    fn saved_compaction_changes_only_the_resumed_context_of_a_large_fork() {
        use crate::parsers::attach_compaction_summary;

        let root = tempfile::tempdir().unwrap();
        let env = env_for(root.path());
        let cwd = root.path().join("work");
        fs::create_dir(&cwd).unwrap();
        let mut archive = archive::ArchiveWriter::new(root.path()).unwrap();
        let first = "full old reply ".repeat(96 * 1024);
        let checkpoint = |summary: &str| {
            let mut content = parsers::antigravity::compaction_blocks("checkpoint".into());
            assert!(attach_compaction_summary(&mut content, summary.into()));
            turn(TurnRole::System, content)
        };
        archive
            .push(&turn(TurnRole::User, vec![text(&first)]))
            .unwrap();
        archive.push(&checkpoint("older summary")).unwrap();
        archive
            .push(&turn(
                TurnRole::Assistant,
                vec![text("Between checkpoints")],
            ))
            .unwrap();
        archive.push(&checkpoint("latest saved summary")).unwrap();
        archive
            .push(&turn(
                TurnRole::User,
                vec![text("A post-compaction prompt")],
            ))
            .unwrap();
        archive
            .push(&turn(
                TurnRole::Assistant,
                vec![text("A post-compaction reply")],
            ))
            .unwrap();

        let (native, pending) = archive
            .finish(AgentType::ClaudeCode, &env, &cwd, |_, _, _| Ok(()))
            .unwrap();
        let archive_path = root.path().join("history.db");
        let file = pending.publish(archive_path.clone()).unwrap();
        let archive = archive::Archive::open(&archive_path).unwrap().unwrap();
        assert!(archive.seed().used_compaction);
        assert_eq!(archive.len(), 6);
        let index = archive.index().unwrap();
        assert_eq!(index.len(), 6);
        assert!(index[0].1 > 1024 * 1024);
        let mut copied_first = None;
        archive
            .visit(0..1, |turn| {
                copied_first = Some(turn);
                Ok(())
            })
            .unwrap();
        let copy = copied_first.unwrap();
        assert!(matches!(&copy.blocks[..], [ContentBlock::Text { text }] if text == &first));
        let seed = parsers::build_agent_parser(AgentType::ClaudeCode, &env)
            .get_conversation(native.session_id())
            .unwrap();
        let visible = serde_json::to_string(&seed.turns).unwrap();
        // The summary and the prompt after it are one user message.
        assert_eq!(seed.turns.len(), 2, "{visible}");
        assert!(visible.contains("latest saved summary"));
        assert!(visible.contains("A post-compaction reply"));
        assert!(!visible.contains("Between checkpoints"));
        assert!(!visible.contains("older summary"));
        assert!(!visible.contains("full old reply"));
        assert!(source::read_tail(
            AgentType::ClaudeCode,
            &env,
            native.session_id(),
            archive.seed()
        )
        .unwrap()
        .turns
        .is_empty());
        drop(archive);
        drop(file);
        assert!(!archive_path.exists());
    }

    #[test]
    fn streamed_codex_batches_preserve_user_and_assistant_twins_once() {
        let root = tempfile::tempdir().unwrap();
        let env = env_for(root.path());
        let cwd = root.path().join("work");
        fs::create_dir(&cwd).unwrap();
        let mut history = Vec::new();
        for n in 0..96 {
            history.push(turn(
                TurnRole::User,
                vec![text(&format!("User {n} {}", "a".repeat(100_000)))],
            ));
            history.push(turn(
                TurnRole::Assistant,
                vec![text(&format!("Assistant {n} {}", "b".repeat(100_000)))],
            ));
        }
        let native = write_fork(AgentType::Codex, &env, &cwd, &history).unwrap();
        let snapshot = source::Snapshot::open(AgentType::Codex, &env, native.session_id())
            .unwrap()
            .unwrap();
        assert!(snapshot.bytes() > source::STREAM_AT_BYTES);
        let mut total = 0;
        let mut batches = 0;
        snapshot
            .visit(&env, |turns, _, _| {
                batches += usize::from(!turns.is_empty());
                for t in turns {
                    assert_eq!(
                        serde_json::to_string(&t.role)?,
                        serde_json::to_string(&history[total].role)?
                    );
                    assert_eq!(
                        serde_json::to_string(&t.blocks)?,
                        serde_json::to_string(&history[total].blocks)?
                    );
                    total += 1;
                }
                Ok(())
            })
            .unwrap();
        assert_eq!(total, history.len());
        assert!(batches > 1);
    }
    #[test]
    fn cancelling_native_write_removes_temporary_history() {
        for cancel_at in [0, 2] {
            let root = tempfile::tempdir().unwrap();
            let env = env_for(root.path());
            let cwd = root.path().join("work");
            fs::create_dir(&cwd).unwrap();
            let mut archive = archive::ArchiveWriter::new(root.path()).unwrap();
            for turn in fixture() {
                archive.push(&turn).unwrap();
            }
            assert!(matches!(
                archive.finish(AgentType::ClaudeCode, &env, &cwd, |written, _, _| {
                    if written >= cancel_at {
                        Err(NativeForkError::Cancelled)
                    } else {
                        Ok(())
                    }
                }),
                Err(NativeForkError::Cancelled)
            ));
            let paths: Vec<_> = walkdir::WalkDir::new(root.path())
                .into_iter()
                .map(Result::unwrap)
                .filter(|entry| entry.file_type().is_file())
                .map(|entry| entry.into_path())
                .collect();
            assert!(
                paths.is_empty(),
                "cancelling at turn {cancel_at} left files: {paths:?}"
            );
        }
    }
    #[test]
    fn antigravity_fork_reads_full_message_bodies() {
        let root = tempfile::tempdir().unwrap();
        let env = env_for(root.path());
        let cwd = root.path().join("work");
        fs::create_dir(&cwd).unwrap();
        let prompt = "question ".repeat(30_000) + "end";
        let answer = "answer ".repeat(40_000) + "end";
        let history = [
            turn(TurnRole::User, vec![text(&prompt)]),
            turn(TurnRole::Assistant, vec![text(&answer)]),
        ];
        let fork = write_fork(AgentType::Antigravity, &env, &cwd, &history).unwrap();
        let snapshot = source::Snapshot::open(AgentType::Antigravity, &env, fork.session_id())
            .unwrap()
            .unwrap();
        let mut read = Vec::new();
        snapshot
            .visit(&env, |turns, _, _| {
                read.extend(turns);
                Ok(())
            })
            .unwrap();
        assert_eq!(read.len(), 2);
        for (i, expected) in [prompt.as_str(), answer.as_str()].into_iter().enumerate() {
            let got = read[i]
                .blocks
                .iter()
                .find_map(|block| match block {
                    ContentBlock::Text { text } => Some(text.as_str()),
                    _ => None,
                })
                .unwrap();
            assert_eq!(got.len(), expected.len());
            assert_eq!(got, expected);
        }
    }

    /// The cursor `write_fork` reported, recomputed from the published files.
    fn fork_cursor(agent: AgentType, env: &AgentEnv, id: &str) -> u64 {
        match agent {
            AgentType::Antigravity => 4,
            AgentType::Cursor => 2,
            AgentType::Kiro => fs::metadata(
                parsers::kiro::resolve_kiro_home_dir_for_env(env)
                    .join("sessions/cli")
                    .join(format!("{id}.jsonl")),
            )
            .unwrap()
            .len(),
            AgentType::Grok => {
                walkdir::WalkDir::new(parsers::grok::resolve_grok_home_dir_for_env(env))
                    .into_iter()
                    .map(Result::unwrap)
                    .find(|e| {
                        e.file_name() == "updates.jsonl" && e.path().parent().unwrap().ends_with(id)
                    })
                    .map(|e| e.metadata().unwrap().len())
                    .unwrap()
            }
            _ => {
                let path = walkdir::WalkDir::new(env.var_os("CLAUDE_CONFIG_DIR").unwrap())
                    .into_iter()
                    .chain(walkdir::WalkDir::new(env.var_os("CODEX_HOME").unwrap()))
                    .map(Result::unwrap)
                    .find(|e| e.file_name().to_string_lossy().contains(id))
                    .unwrap();
                path.metadata().unwrap().len()
            }
        }
    }

    #[test]
    fn new_targets_keep_their_seed_as_a_prefix_and_read_what_follows() {
        let temp = tempfile::tempdir().unwrap();
        let env = env_for(temp.path());
        let cwd = temp.path().join("workspace");
        fs::create_dir(&cwd).unwrap();
        for agent in [AgentType::Kiro, AgentType::Grok] {
            let fork = write_fork(agent, &env, &cwd, &fixture()).unwrap();
            let id = fork.session_id().to_owned();
            let seed = archive::test_seed(&id, fork.cursor());
            let log = if agent == AgentType::Kiro {
                fork.path.clone()
            } else {
                fork.path.join("updates.jsonl")
            };
            fork.keep();
            let appended = match agent {
                AgentType::Kiro => concat!(
                    r#"{"version":"v1","kind":"Prompt","data":{"message_id":"p9","content":[{"kind":"text","data":"Next question"}],"meta":{"timestamp":1797500000}}}"#,
                    "\n",
                    r#"{"version":"v1","kind":"AssistantMessage","data":{"message_id":"a9","content":[{"kind":"text","data":"Next answer"}]}}"#,
                    "\n",
                ),
                _ => concat!(
                    r#"{"timestamp":1797500000,"method":"session/update","params":{"sessionId":"x","update":{"sessionUpdate":"user_message_chunk","content":{"type":"text","text":"Next question"},"_meta":{"promptIndex":2}}}}"#,
                    "\n",
                    r#"{"timestamp":1797500001,"method":"session/update","params":{"sessionId":"x","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Next answer"}}}}"#,
                    "\n",
                ),
            };
            let mut file = fs::OpenOptions::new().append(true).open(&log).unwrap();
            file.write_all(appended.as_bytes()).unwrap();
            let tail = source::read_tail(agent, &env, &id, &seed).unwrap().turns;
            let json = serde_json::to_string(&tail).unwrap();
            assert_eq!(tail.len(), 2, "{agent}: {json}");
            assert!(
                json.contains("Next question") && json.contains("Next answer"),
                "{agent}"
            );
            assert!(!json.contains("First user prompt"), "{agent}");
        }
    }

    #[test]
    fn abandoned_directory_forks_leave_nothing_behind() {
        let temp = tempfile::tempdir().unwrap();
        let env = env_for(temp.path());
        let cwd = temp.path().join("workspace");
        fs::create_dir(&cwd).unwrap();
        for agent in [AgentType::Kiro, AgentType::Cursor, AgentType::Grok] {
            let fork = write_fork(agent, &env, &cwd, &fixture()).unwrap();
            let id = fork.session_id().to_owned();
            drop(fork);
            let left: Vec<_> = walkdir::WalkDir::new(temp.path())
                .into_iter()
                .map(Result::unwrap)
                .filter(|e| e.file_name().to_string_lossy().contains(&id))
                .map(|e| e.into_path())
                .collect();
            assert!(left.is_empty(), "{agent}: {left:?}");
        }
    }

    #[test]
    fn kiro_and_cursor_histories_alternate_from_a_prompt() {
        let temp = tempfile::tempdir().unwrap();
        let env = env_for(temp.path());
        let cwd = temp.path().join("workspace");
        fs::create_dir(&cwd).unwrap();
        let history = vec![
            turn(TurnRole::Assistant, vec![text("A reply with no prompt")]),
            turn(TurnRole::User, vec![text("one")]),
            turn(TurnRole::User, vec![text("two")]),
        ];
        let fork = write_fork(AgentType::Kiro, &env, &cwd, &history).unwrap();
        let log = fs::read_to_string(&fork.path).unwrap();
        let kinds: Vec<String> = log
            .lines()
            .map(|line| {
                serde_json::from_str::<Value>(line).unwrap()["kind"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(
            kinds,
            ["Prompt", "AssistantMessage", "Prompt", "AssistantMessage"]
        );
        assert!(log.contains("one\\n\\ntwo"), "{log}");
        assert!(log.contains(seed::STUB_REPLY));
    }
}
