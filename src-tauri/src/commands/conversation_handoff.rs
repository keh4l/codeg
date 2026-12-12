//! Prepare a continuation in another ACP agent from the recorded history.

use serde::Serialize;

use crate::acp::registry;
use crate::app_error::AppCommandError;
use crate::commands::{acp::verify_agent_installed, conversation_ops};
use crate::db::entities::folder::FolderKind;
use crate::db::service::{agent_setting_service, conversation_service, folder_service};
use crate::db::AppDatabase;
use crate::models::{
    AgentType, ContentBlock, DbConversationSummary, FolderDetail, MessageTurn, TurnRole,
};
use crate::web::event_bridge::EventEmitter;
use codeg_core::commands::ext_workspace;
use codeg_extension::hooks::Origin;

const HISTORY_BYTES: usize = 32_000;
const TURN_BYTES: usize = 4_000;
const TOOL_BYTES: usize = 768;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationHandoff {
    pub conversation: DbConversationSummary,
    pub transcript: String,
    pub truncated: bool,
}

/// Create a fresh conversation in the same workspace and return the text for a
/// draft. The caller presents the draft to the user before any prompt is sent.
pub async fn continue_conversation_with_agent_core(
    db: &AppDatabase,
    emitter: &EventEmitter,
    source_id: i32,
    target: AgentType,
) -> Result<ConversationHandoff, AppCommandError> {
    let source = conversation_service::get_by_id(&db.conn, source_id).await?;
    if target == source.agent_type {
        return Err(AppCommandError::invalid_input("Choose a different agent."));
    }
    if !target.is_extension_agent() && !registry::all_acp_agents().contains(&target) {
        return Err(AppCommandError::invalid_input(
            "The selected agent is unavailable.",
        ));
    }
    if agent_setting_service::get_by_agent_type(&db.conn, target)
        .await?
        .is_some_and(|setting| !setting.enabled)
    {
        return Err(AppCommandError::invalid_input(
            "The selected agent is disabled.",
        ));
    }
    verify_agent_installed(target)
        .await
        .map_err(|err| AppCommandError::task_execution_failed(err.to_string()))?;

    let folder = folder_service::get_folder_by_id(&db.conn, source.folder_id)
        .await?
        .ok_or_else(|| AppCommandError::not_found("The source workspace no longer exists."))?;
    if folder.kind == FolderKind::Personal {
        return Err(AppCommandError::invalid_input(
            "This conversation belongs to a personal assistant's private workspace.",
        ));
    }
    let metadata = tokio::fs::metadata(&folder.path).await;
    if !metadata.is_ok_and(|metadata| metadata.is_dir()) {
        return Err(AppCommandError::not_found(
            "The source working directory is unavailable.",
        ));
    }
    let turns = conversation_ops::read_conversation_turns(&db.conn, &source).await?;
    create_handoff(db, emitter, &source, &folder, target, &turns).await
}

async fn create_handoff(
    db: &AppDatabase,
    emitter: &EventEmitter,
    source: &DbConversationSummary,
    folder: &FolderDetail,
    target: AgentType,
    turns: &[MessageTurn],
) -> Result<ConversationHandoff, AppCommandError> {
    let excerpt = history_excerpt(turns).ok_or_else(|| {
        AppCommandError::invalid_input("The source conversation has no readable history yet.")
    })?;
    let title = source
        .title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(|title| format!("[Fork] {}", title.chars().take(160).collect::<String>()));
    let origin = Some(Origin::User);
    let is_chat = folder.kind == FolderKind::Chat;
    let git_branch = if is_chat {
        None
    } else {
        conversation_ops::detect_git_branch(&folder.path).await
    };
    let ext_title = ext_workspace::new_conversation_title(
        target,
        Some(folder.id),
        title.as_deref(),
        origin.clone(),
    )
    .await;
    let title = ext_workspace::title_to_write(ext_title.as_ref(), title);
    let row = conversation_service::create_continuation(
        &db.conn, folder.id, target, title, git_branch, is_chat,
    )
    .await?;
    drop(ext_title);
    let id = row.id;
    conversation_ops::emit_conversation_created(id, origin);
    let conversation = conversation_service::get_by_id(&db.conn, id).await?;
    conversation_ops::emit_conversation_upsert(emitter, &db.conn, id).await;

    Ok(ConversationHandoff {
        conversation,
        transcript: excerpt.text,
        truncated: excerpt.truncated,
    })
}

struct Excerpt {
    text: String,
    truncated: bool,
}

/// Keep the initial request and spend the remaining budget newest-first.
/// Restore order for the reader after choosing the entries to carry.
fn history_excerpt(turns: &[MessageTurn]) -> Option<Excerpt> {
    let first_request = turns.iter().position(|turn| {
        matches!(turn.role, TurnRole::User)
            && turn.blocks.iter().any(
                |block| matches!(block, ContentBlock::Text { text } if !text.trim().is_empty()),
            )
    });
    let first = first_request.and_then(|index| render_turn(&turns[index]));
    let mut remaining =
        HISTORY_BYTES.saturating_sub(first.as_ref().map_or(0, |entry| entry.text.len() + 2));
    let mut entries = Vec::new();
    let mut truncated = first.as_ref().is_some_and(|entry| entry.truncated);
    for (index, turn) in turns.iter().enumerate().rev() {
        if first_request == Some(index) {
            continue;
        }
        let Some(entry) = render_turn(turn) else {
            continue;
        };
        let len = entry.text.len() + 2;
        if len > remaining {
            truncated = true;
            break;
        }
        remaining -= len;
        truncated |= entry.truncated;
        entries.push((index, entry.text));
    }
    if let Some((index, first)) = first_request.zip(first) {
        entries.push((index, first.text));
    }
    if entries.is_empty() {
        return None;
    }
    entries.sort_unstable_by_key(|(index, _)| *index);
    Some(Excerpt {
        text: entries
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join("\n\n"),
        truncated,
    })
}

fn render_turn(turn: &MessageTurn) -> Option<Excerpt> {
    let heading = match turn.role {
        TurnRole::User => "User",
        TurnRole::Assistant => "Agent",
        TurnRole::System => "Session",
    };
    let mut entry = Excerpt {
        text: heading.to_owned(),
        truncated: false,
    };
    // Give the actual messages priority when a round also made many tool calls.
    if !matches!(turn.role, TurnRole::System) {
        for block in &turn.blocks {
            if let ContentBlock::Text { text } = block {
                append(&mut entry, "", text, TURN_BYTES);
            }
        }
    }
    for block in &turn.blocks {
        match block {
            ContentBlock::ToolUse {
                tool_name,
                input_preview,
                ..
            } => {
                append(&mut entry, "Tool: ", tool_name, 128);
                if let Some(input) = input_preview {
                    append(&mut entry, "Input: ", input, TOOL_BYTES);
                }
            }
            ContentBlock::ToolResult {
                output_preview: Some(output),
                is_error,
                ..
            } => {
                let label = if *is_error {
                    "Tool error: "
                } else {
                    "Result: "
                };
                append(&mut entry, label, output, TOOL_BYTES);
            }
            ContentBlock::TurnError { message } => {
                append(&mut entry, "Session error: ", message, TOOL_BYTES);
            }
            _ => {}
        }
    }
    (entry.text.len() > heading.len()).then_some(entry)
}

fn append(entry: &mut Excerpt, prefix: &str, text: &str, max_bytes: usize) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    let available = TURN_BYTES
        .saturating_sub(entry.text.len() + prefix.len() + 1)
        .min(max_bytes);
    if available < '…'.len_utf8() {
        entry.truncated = true;
        return;
    }
    entry.text.push('\n');
    entry.text.push_str(prefix);
    if text.len() > available {
        let end = text.floor_char_boundary(available - '…'.len_utf8());
        entry.text.push_str(&text[..end]);
        entry.text.push('…');
        entry.truncated = true;
    } else {
        entry.text.push_str(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::entities::conversation::ConversationKind;
    use crate::db::test_helpers::fresh_in_memory_db;

    fn turn(role: TurnRole, blocks: Vec<ContentBlock>) -> MessageTurn {
        MessageTurn {
            id: String::new(),
            role,
            blocks,
            timestamp: chrono::Utc::now(),
            usage: None,
            duration_ms: None,
            model: None,
            completed_at: None,
            agent_message_id: None,
            send_id: None,
            extension_appended: Vec::new(),
        }
    }

    fn text_turn(role: TurnRole, text: &str) -> MessageTurn {
        turn(role, vec![ContentBlock::Text { text: text.into() }])
    }

    #[test]
    fn excerpt_carries_progress_and_failure_without_reasoning_or_image_bytes() {
        let turns = vec![
            text_turn(TurnRole::User, "Fix the test runner"),
            turn(
                TurnRole::Assistant,
                vec![
                    ContentBlock::Text {
                        text: "Updated runner.rs".into(),
                    },
                    ContentBlock::Thinking {
                        text: "private reasoning".into(),
                    },
                    ContentBlock::Image {
                        data: "base64 image contents".into(),
                        mime_type: "image/png".into(),
                        uri: None,
                    },
                    ContentBlock::ToolUse {
                        tool_use_id: Some("tool".into()),
                        tool_name: "test".into(),
                        input_preview: Some("cargo test runner".into()),
                        status: None,
                        meta: None,
                    },
                    ContentBlock::ToolResult {
                        tool_use_id: Some("tool".into()),
                        output_preview: Some("one assertion remains".into()),
                        is_error: true,
                        agent_stats: None,
                        images: vec![],
                        exit_code: Some(1),
                    },
                ],
            ),
            turn(
                TurnRole::System,
                vec![ContentBlock::TurnError {
                    message: "Rate limit reached".into(),
                }],
            ),
        ];
        let excerpt = history_excerpt(&turns).unwrap();
        assert!(!excerpt.truncated);
        assert_eq!(
            excerpt.text,
            "User\nFix the test runner\n\nAgent\nUpdated runner.rs\nTool: test\nInput: cargo test runner\nTool error: one assertion remains\n\nSession\nSession error: Rate limit reached",
        );
    }

    #[test]
    fn long_history_keeps_the_first_request_and_most_recent_progress() {
        let long_reply = "中".repeat(TURN_BYTES * 2);
        let mut turns = vec![
            text_turn(TurnRole::User, "First request"),
            text_turn(TurnRole::Assistant, "Old progress"),
        ];
        for _ in 0..20 {
            turns.push(text_turn(TurnRole::Assistant, &long_reply));
        }
        turns.push(text_turn(TurnRole::User, "Latest correction"));
        let excerpt = history_excerpt(&turns).unwrap();
        assert!(excerpt.text.starts_with("User\nFirst request"));
        assert!(excerpt.text.ends_with("User\nLatest correction"));
        assert!(!excerpt.text.contains("Old progress"));
        assert!(excerpt.text.contains('…'));
        assert!(excerpt.text.len() <= HISTORY_BYTES);
        assert!(excerpt.truncated);
    }

    #[tokio::test]
    async fn recorded_codex_session_can_seed_a_claude_code_conversation() {
        use agent_setting_service::AgentDefaultInput;
        use serde_json::json;

        let db = fresh_in_memory_db().await;
        let workspace = tempfile::tempdir().unwrap();
        let codex_home = tempfile::tempdir().unwrap();
        let cwd = workspace.path().to_str().unwrap();
        let folder = folder_service::add_folder(&db.conn, cwd).await.unwrap();
        let folder = folder_service::get_folder_by_id(&db.conn, folder.id)
            .await
            .unwrap()
            .unwrap();
        agent_setting_service::ensure_defaults(
            &db.conn,
            &[AgentDefaultInput {
                agent_type: AgentType::Codex,
                registry_id: "codex-acp".into(),
                default_sort_order: 0,
            }],
        )
        .await
        .unwrap();
        agent_setting_service::update_preferences(
            &db.conn,
            AgentType::Codex,
            true,
            Some(json!({"CODEX_HOME": codex_home.path()}).to_string()),
        )
        .await
        .unwrap();
        let session = "01a06222-7b39-7521-8ad1-e3d114374095";
        let rollout_dir = codex_home.path().join("sessions/2026/09/02");
        std::fs::create_dir_all(&rollout_dir).unwrap();
        let now = "2026-09-02T12:40:22Z";
        let records = [
            json!({"timestamp": now, "type": "session_meta", "payload": {"id": session, "cwd": cwd}}),
            json!({"timestamp": now, "type": "event_msg", "payload": {"type": "user_message", "message": "Fix the runner"}}),
            json!({"timestamp": now, "type": "event_msg", "payload": {"type": "agent_message", "message": "Updated runner.rs"}}),
        ];
        std::fs::write(
            rollout_dir.join(format!("rollout-2026-09-02T20-40-22-{session}.jsonl")),
            records
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .unwrap();
        let original =
            conversation_service::create(&db.conn, folder.id, AgentType::Codex, None, None)
                .await
                .unwrap();
        conversation_service::bind_external_id(&db.conn, original.id, session, &[])
            .await
            .unwrap();

        let source = conversation_service::get_by_id(&db.conn, original.id)
            .await
            .unwrap();
        let turns = conversation_ops::read_conversation_turns(&db.conn, &source)
            .await
            .unwrap();
        let handoff = create_handoff(
            &db,
            &EventEmitter::Noop,
            &source,
            &folder,
            AgentType::ClaudeCode,
            &turns,
        )
        .await
        .unwrap();
        assert_eq!(handoff.conversation.agent_type, AgentType::ClaudeCode);
        assert_eq!(handoff.conversation.folder_id, folder.id);
        assert_eq!(handoff.conversation.kind, ConversationKind::Regular);
        assert!(handoff.transcript.contains("User\nFix the runner"));
        assert!(handoff.transcript.contains("Agent\nUpdated runner.rs"));
    }

    #[tokio::test]
    async fn new_branch_leaves_the_original_binding_and_workspace_in_place() {
        let db = fresh_in_memory_db().await;
        let dir = tempfile::tempdir().unwrap();
        let folder = folder_service::add_chat_folder(&db.conn, dir.path().to_str().unwrap())
            .await
            .unwrap();
        let original = conversation_service::create_chat(
            &db.conn,
            folder.id,
            AgentType::Codex,
            Some("Runner".into()),
            None,
        )
        .await
        .unwrap();
        conversation_service::bind_external_id(&db.conn, original.id, "original-session", &[])
            .await
            .unwrap();
        let source = conversation_service::get_by_id(&db.conn, original.id)
            .await
            .unwrap();
        let handoff = create_handoff(
            &db,
            &EventEmitter::Noop,
            &source,
            &folder,
            AgentType::Antigravity,
            &[text_turn(TurnRole::User, "resume the runner fix")],
        )
        .await
        .unwrap();

        assert_ne!(handoff.conversation.id, original.id);
        assert_eq!(handoff.conversation.folder_id, folder.id);
        assert_eq!(handoff.conversation.agent_type, AgentType::Antigravity);
        assert_eq!(handoff.conversation.kind, ConversationKind::Chat);
        assert_eq!(handoff.conversation.external_id, None);
        assert_eq!(handoff.conversation.parent_id, None);
        assert_eq!(handoff.conversation.status, "pending_review");
        assert!(handoff.conversation.title_locked);
        assert_eq!(handoff.transcript, "User\nresume the runner fix");
        let preserved = conversation_service::get_by_id(&db.conn, original.id)
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_value(preserved).unwrap(),
            serde_json::to_value(source).unwrap(),
        );
    }

    #[tokio::test]
    async fn same_agent_and_empty_history_do_not_create_a_conversation() {
        let db = fresh_in_memory_db().await;
        let dir = tempfile::tempdir().unwrap();
        let folder = folder_service::add_chat_folder(&db.conn, dir.path().to_str().unwrap())
            .await
            .unwrap();
        let original =
            conversation_service::create_chat(&db.conn, folder.id, AgentType::Codex, None, None)
                .await
                .unwrap();
        let invalid = continue_conversation_with_agent_core(
            &db,
            &EventEmitter::Noop,
            original.id,
            AgentType::Codex,
        )
        .await
        .unwrap_err();
        assert_eq!(invalid.message, "Choose a different agent.");
        let source = conversation_service::get_by_id(&db.conn, original.id)
            .await
            .unwrap();
        let turns = conversation_ops::read_conversation_turns(&db.conn, &source)
            .await
            .unwrap();
        let invalid = create_handoff(
            &db,
            &EventEmitter::Noop,
            &source,
            &folder,
            AgentType::ClaudeCode,
            &turns,
        )
        .await
        .unwrap_err();
        assert_eq!(
            invalid.message,
            "The source conversation has no readable history yet."
        );
        assert!(conversation_service::get_by_id(&db.conn, original.id + 1)
            .await
            .is_err());
    }
}
