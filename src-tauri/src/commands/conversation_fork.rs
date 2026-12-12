//! Cross-agent forks use independently resumable native session files.

use std::path::PathBuf;

use codeg_core::commands::ext_workspace;
use codeg_extension::hooks::Origin;
use codeg_history::native_fork;

use crate::app_error::AppCommandError;
use crate::commands::{acp::verify_agent_installed, conversation_ops};
use crate::db::entities::folder::FolderKind;
use crate::db::service::{
    agent_setting_service,
    conversation_service::{self, NewCrossAgentFork},
    folder_service,
};
use crate::db::AppDatabase;
use crate::models::{AgentType, DbConversationSummary};
use crate::web::event_bridge::EventEmitter;

/// Make a new native history file and register its external session ID in
/// Codeg. Opening the new row uses the target agent's ordinary resume flow.
pub async fn fork_conversation_with_agent_core(
    db: &AppDatabase,
    emitter: &EventEmitter,
    source_id: i32,
    target: AgentType,
) -> Result<DbConversationSummary, AppCommandError> {
    let source = conversation_service::get_by_id(&db.conn, source_id).await?;
    if target == source.agent_type {
        return Err(AppCommandError::invalid_input("Choose a different agent."));
    }
    if !native_fork::supports_target(target) {
        return Err(AppCommandError::invalid_input(
            "This agent cannot import a native fork.",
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
    if !tokio::fs::metadata(&folder.path)
        .await
        .is_ok_and(|metadata| metadata.is_dir())
    {
        return Err(AppCommandError::not_found(
            "The source working directory is unavailable.",
        ));
    }
    let turns = conversation_ops::read_conversation_turns(&db.conn, &source).await?;
    let env = agent_setting_service::load_agent_env(&db.conn, target).await;
    let is_chat = folder.kind == FolderKind::Chat;
    let git_branch = if is_chat {
        None
    } else {
        conversation_ops::detect_git_branch(&folder.path).await
    };
    let title = fork_title(source.title.as_deref());
    let origin = Some(Origin::User);
    let ext_title = ext_workspace::new_conversation_title(
        target,
        Some(folder.id),
        title.as_deref(),
        origin.clone(),
    )
    .await;
    let title = ext_workspace::title_to_write(ext_title.as_ref(), title);
    let conn = db.conn.clone();
    let emitter = emitter.clone();
    let cwd = PathBuf::from(&folder.path);
    // Once writing starts, a lost client must not cancel between committing
    // the DB row and telling the native file's guard to keep it.
    tokio::spawn(async move {
        let written = tokio::task::spawn_blocking(move || {
            native_fork::write_fork(target, &env, &cwd, &turns)
        })
        .await
        .map_err(|err| AppCommandError::task_execution_failed(err.to_string()))?
        .map_err(|err| AppCommandError::task_execution_failed(err.to_string()))?;
        let summary = conversation_service::create_cross_agent_fork(
            &conn,
            NewCrossAgentFork {
                source_id,
                folder_id: folder.id,
                agent_type: target,
                title,
                git_branch,
                is_chat,
                external_id: written.session_id().to_owned(),
                message_count: written.message_count(),
            },
        )
        .await?;
        written.keep();
        drop(ext_title);
        conversation_ops::emit_conversation_created(summary.id, origin);
        conversation_ops::emit_conversation_upsert(&emitter, &conn, summary.id).await;
        Ok(summary)
    })
    .await
    .map_err(|err| AppCommandError::task_execution_failed(err.to_string()))?
}

fn fork_title(title: Option<&str>) -> Option<String> {
    let mut title = title?.trim();
    while let Some(rest) = title.strip_prefix("[Fork]") {
        title = rest.trim_start();
    }
    (!title.is_empty()).then(|| format!("[Fork] {title}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::entities::conversation::SOURCE_CROSS_AGENT_FORK;
    use crate::db::test_helpers::fresh_in_memory_db;

    #[test]
    fn fork_titles_do_not_stack() {
        assert_eq!(
            fork_title(Some("[Fork][Fork] Existing work")).as_deref(),
            Some("[Fork] Existing work")
        );
        assert_eq!(fork_title(Some("[Fork] ")), None);
    }

    #[tokio::test]
    async fn native_id_is_committed_on_a_separate_row_and_resolves_for_connect() {
        use crate::acp::manager::ConnectionManager;
        use crate::commands::acp::resolve_connect_selection;
        use crate::db::service::conversation_tag_service;

        let db = fresh_in_memory_db().await;
        let dir = tempfile::tempdir().unwrap();
        let folder = folder_service::add_folder(&db.conn, dir.path().to_str().unwrap())
            .await
            .unwrap();
        let source = conversation_service::create(
            &db.conn,
            folder.id,
            AgentType::Codex,
            Some("Fix tests".into()),
            None,
        )
        .await
        .unwrap();
        conversation_service::bind_external_id(&db.conn, source.id, "original-session", &[])
            .await
            .unwrap();
        let before = conversation_service::get_by_id(&db.conn, source.id)
            .await
            .unwrap();
        let fork = conversation_service::create_cross_agent_fork(
            &db.conn,
            NewCrossAgentFork {
                source_id: source.id,
                folder_id: folder.id,
                agent_type: AgentType::ClaudeCode,
                title: fork_title(before.title.as_deref()),
                git_branch: None,
                is_chat: false,
                external_id: "new-native-session".into(),
                message_count: 9,
            },
        )
        .await
        .unwrap();
        assert_ne!(fork.id, source.id);
        assert_eq!(fork.agent_type, AgentType::ClaudeCode);
        assert_eq!(fork.folder_id, folder.id);
        assert_eq!(fork.external_id.as_deref(), Some("new-native-session"));
        assert_eq!(fork.message_count, 9);
        assert_eq!(fork.source.as_deref(), Some(SOURCE_CROSS_AGENT_FORK));
        let after = conversation_service::get_by_id(&db.conn, source.id)
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_value(before).unwrap(),
            serde_json::to_value(after).unwrap()
        );
        assert!(
            conversation_tag_service::tag_ids_by_conversation(&db.conn, &[fork.id])
                .await
                .unwrap()
                .is_empty()
        );
        let manager = ConnectionManager::new();
        let connect = resolve_connect_selection(
            &db.conn,
            &manager,
            AgentType::ClaudeCode,
            Some(fork.id),
            None,
            None,
            Default::default(),
        )
        .await;
        assert_eq!(
            connect.native_fork_session_id.as_deref(),
            Some("new-native-session")
        );
    }
}
