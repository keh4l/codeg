//! Write independent sessions that the target ACP client can resume. Only
//! conversation content is copied. Agent configuration, permissions, signed
//! reasoning and live tool state belong to the source session.

mod antigravity;

use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::STANDARD, Engine};
use chrono::{DateTime, Local, SecondsFormat, Utc};
use serde_json::{json, Value};
use tempfile::NamedTempFile;
use uuid::Uuid;

use crate::models::message::{ContentBlock, MessageTurn, TurnRole};
use crate::models::AgentType;
use crate::parsers::{self, AgentEnv};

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
    #[error("Could not write the Antigravity trajectory: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("The target agent's history parser could not read the new session: {0}")]
    History(#[from] parsers::ParseError),
}

pub fn supports_target(agent: AgentType) -> bool {
    matches!(
        agent,
        AgentType::ClaudeCode | AgentType::Codex | AgentType::Antigravity
    )
}

/// A freshly published native file. Keep it only once a Codeg conversation
/// refers to it. A failed database insert removes this file, never the source.
#[derive(Debug)]
pub struct NativeFork {
    session_id: String,
    path: PathBuf,
    message_count: u32,
    keep: bool,
}

impl NativeFork {
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn message_count(&self) -> u32 {
        self.message_count
    }

    pub fn keep(mut self) {
        self.keep = true;
    }
}

impl Drop for NativeFork {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub fn write_fork(
    target: AgentType,
    env: &AgentEnv,
    cwd: &Path,
    turns: &[MessageTurn],
) -> Result<NativeFork, NativeForkError> {
    if !supports_target(target) {
        return Err(NativeForkError::UnsupportedAgent);
    }
    if !cwd.is_absolute() || cwd.to_str().is_none() {
        return Err(NativeForkError::InvalidWorkspace);
    }
    let history = collect_messages(turns);
    if history.is_empty() {
        return Err(NativeForkError::Empty);
    }
    let id = Uuid::new_v4().to_string();
    let path = match target {
        AgentType::ClaudeCode => {
            let root = parsers::claude::resolve_claude_projects_dir_for_env(env);
            require_absolute(&root)?;
            write_claude(&root, cwd, &id, &history)?
        }
        AgentType::Codex => {
            let root = parsers::codex::resolve_codex_home_dir_for_env(env);
            require_absolute(&root)?;
            write_codex(&root, cwd, &id, &history)?
        }
        AgentType::Antigravity => {
            let root = parsers::antigravity::resolve_antigravity_sessions_dir_for_env(env);
            require_absolute(&root)?;
            antigravity::write_trajectory(&root, cwd, &id, &history)?
        }
        _ => return Err(NativeForkError::UnsupportedAgent),
    };
    let mut fork = NativeFork {
        session_id: id,
        path,
        message_count: 0,
        keep: false,
    };
    let converted = parsers::build_agent_parser(target, env).get_conversation(fork.session_id())?;
    fork.message_count = parsers::message_turn_count(&converted.turns);
    if fork.message_count == 0 {
        return Err(NativeForkError::Empty);
    }
    Ok(fork)
}

fn require_absolute(path: &Path) -> Result<(), NativeForkError> {
    if path.is_absolute() {
        Ok(())
    } else {
        Err(NativeForkError::InvalidHistoryRoot)
    }
}

#[derive(Debug)]
struct Message<'a> {
    user: bool,
    at: DateTime<Utc>,
    parts: Vec<Part<'a>>,
}

#[derive(Debug)]
enum Part<'a> {
    Text(std::borrow::Cow<'a, str>),
    Image { mime: &'a str, data: &'a str },
}

impl Message<'_> {
    fn text(&self) -> String {
        self.parts
            .iter()
            .filter_map(|part| match part {
                Part::Text(text) => Some(text.as_ref()),
                Part::Image { .. } => None,
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    fn role(&self) -> &'static str {
        if self.user {
            "user"
        } else {
            "assistant"
        }
    }
}

fn collect_messages(turns: &[MessageTurn]) -> Vec<Message<'_>> {
    let mut result: Vec<Message<'_>> = Vec::new();
    for turn in turns {
        let user = matches!(turn.role, TurnRole::User);
        let mut parts = Vec::new();
        for block in &turn.blocks {
            match block {
                ContentBlock::Text { text }
                    if !matches!(turn.role, TurnRole::System) && !text.trim().is_empty() =>
                {
                    parts.push(Part::Text(text.as_str().into()));
                }
                ContentBlock::Image {
                    data, mime_type, ..
                } if user
                    && !data.is_empty()
                    && matches!(
                        mime_type.as_str(),
                        "image/jpeg" | "image/png" | "image/gif" | "image/webp"
                    ) =>
                {
                    parts.push(Part::Image {
                        mime: mime_type,
                        data,
                    });
                }
                ContentBlock::ToolUse {
                    tool_name,
                    input_preview,
                    ..
                } => {
                    let mut record = format!("[Historical tool call: {tool_name}]");
                    if let Some(input) = input_preview {
                        record.push('\n');
                        record.push_str(input);
                    }
                    parts.push(Part::Text(record.into()));
                }
                ContentBlock::ToolResult {
                    output_preview: Some(output),
                    is_error,
                    ..
                } => {
                    let heading = if *is_error {
                        "Historical tool error"
                    } else {
                        "Historical tool result"
                    };
                    parts.push(Part::Text(format!("[{heading}]\n{output}").into()));
                }
                ContentBlock::DelegationResults { tasks, .. } => {
                    for task in tasks {
                        if let Some(preview) = &task.preview {
                            parts.push(Part::Text(
                                format!(
                                    "[Historical delegation result, session {}]\n{preview}",
                                    task.child_conversation_id
                                )
                                .into(),
                            ));
                        }
                    }
                }
                // Private reasoning and system diagnostics stay with the source.
                _ => {}
            }
        }
        if !parts.is_empty() {
            result.push(Message {
                user,
                at: turn.timestamp,
                parts,
            });
        }
    }
    result
}

fn timestamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn write_json_record(writer: &mut impl Write, value: &Value) -> Result<(), NativeForkError> {
    serde_json::to_writer(&mut *writer, value)?;
    writer.write_all(b"\n")?;
    Ok(())
}

fn write_jsonl(
    path: PathBuf,
    render: impl FnOnce(&mut BufWriter<&mut fs::File>) -> Result<(), NativeForkError>,
) -> Result<PathBuf, NativeForkError> {
    let dir = path.parent().ok_or(NativeForkError::InvalidHistoryRoot)?;
    fs::create_dir_all(dir)?;
    let mut file = NamedTempFile::new_in(dir)?;
    {
        let mut writer = BufWriter::new(file.as_file_mut());
        render(&mut writer)?;
        writer.flush()?;
    }
    file.as_file().sync_all()?;
    file.persist_noclobber(&path).map_err(|err| err.error)?;
    Ok(path)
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
    history: &[Message<'_>],
) -> Result<PathBuf, NativeForkError> {
    write_jsonl(
        root.join(claude_project(cwd)?).join(format!("{id}.jsonl")),
        |writer| {
            let mut parent = None;
            for message in history {
                let uuid = Uuid::new_v4().to_string();
                let content = message.parts.iter().map(|part| match part {
                Part::Text(text) => json!({"type":"text","text":text}),
                Part::Image { mime, data } => json!({
                    "type": "image", "source": {"type":"base64","media_type":mime,"data":data}
                }),
            }).collect::<Vec<_>>();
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
            Ok(())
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
    history: &[Message<'_>],
) -> Result<PathBuf, NativeForkError> {
    let provider = codex_provider(root)?;
    let now = Local::now();
    let session = root
        .join("sessions")
        .join(now.format("%Y/%m/%d").to_string())
        .join(format!(
            "rollout-{}-{id}.jsonl",
            now.format("%Y-%m-%dT%H-%M-%S")
        ));
    write_jsonl(session, |writer| {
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
            let mut images = Vec::new();
            let blocks = message
                .parts
                .iter()
                .map(|part| match part {
                    Part::Text(text) if message.user => json!({"type":"input_text","text":text}),
                    Part::Text(text) => json!({"type":"output_text","text":text}),
                    Part::Image { mime, data } => {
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
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
        ] {
            let fork =
                write_fork(agent, &env, &cwd, &history).unwrap_or_else(|e| panic!("{agent}: {e}"));
            assert_eq!(fork.message_count(), 4, "{agent}");
            let id = fork.session_id().to_owned();
            let native = fork.path.clone();
            fork.keep();
            assert!(native.is_file());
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
            if agent == AgentType::ClaudeCode {
                assert!(loaded.summary.model.is_none());
                assert!(loaded.turns.iter().all(|turn| turn.model.is_none()));
            }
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
}
