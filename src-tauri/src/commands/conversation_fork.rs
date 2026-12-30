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

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use codeg_history::native_fork::{
    archive::{Archive, ArchiveWriter},
    source::Snapshot,
    NativeForkError,
};
use sea_orm::DatabaseConnection;
use serde::Serialize;
use tokio::sync::Semaphore;
use uuid::Uuid;

const MAX_QUEUED_JOBS: usize = 16;
const MAX_FINISHED_JOBS: usize = 128;
const FINISHED_TTL: Duration = Duration::from_secs(3600);

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ForkPhase {
    Queued,
    Preparing,
    Reading,
    Writing,
    Finalizing,
    Completed,
    Failed,
    Cancelled,
}

impl ForkPhase {
    fn terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForkJob {
    id: String,
    source_id: i32,
    target_agent: AgentType,
    phase: ForkPhase,
    processed: u64,
    total: u64,
    message_count: usize,
    used_compaction: bool,
    conversation: Option<DbConversationSummary>,
    error: Option<String>,
}

struct Job {
    data: ForkJob,
    changed: Instant,
    cancelled: bool,
}

static JOBS: LazyLock<Mutex<HashMap<String, Job>>> = LazyLock::new(Mutex::default);
static SLOT: Semaphore = Semaphore::const_new(1);

fn with_job<T>(id: &str, f: impl FnOnce(&mut Job) -> T) -> Option<T> {
    JOBS.lock()
        .unwrap_or_else(|err| err.into_inner())
        .get_mut(id)
        .map(f)
}

pub fn get_fork_job(id: &str) -> Result<ForkJob, AppCommandError> {
    with_job(id, |job| job.data.clone())
        .ok_or_else(|| AppCommandError::not_found("The fork job does not exist."))
}

pub fn cancel_fork_job(id: &str) -> Result<ForkJob, AppCommandError> {
    with_job(id, |job| {
        if !job.data.phase.terminal() && job.data.phase != ForkPhase::Finalizing {
            job.cancelled = true;
            job.changed = Instant::now();
            if job.data.phase == ForkPhase::Queued {
                job.data.phase = ForkPhase::Cancelled;
            }
        }
        job.data.clone()
    })
    .ok_or_else(|| AppCommandError::not_found("The fork job does not exist."))
}

fn update_job(
    id: &str,
    phase: ForkPhase,
    processed: u64,
    total: u64,
    messages: usize,
    compact: bool,
) -> Result<(), NativeForkError> {
    with_job(id, |job| {
        if job.cancelled {
            return Err(NativeForkError::Cancelled);
        }
        job.data.phase = phase;
        job.data.processed = processed;
        job.data.total = total;
        job.data.message_count = messages;
        job.data.used_compaction = compact;
        job.changed = Instant::now();
        Ok(())
    })
    .unwrap_or(Err(NativeForkError::Cancelled))
}

fn fork_error(err: NativeForkError) -> AppCommandError {
    AppCommandError::task_execution_failed(err.to_string())
}

/// Return the job ID immediately. The job remains alive when its Web request,
/// tab, or transport disconnects. At most one job scans or writes at a time.
pub fn start_fork(
    db: &AppDatabase,
    emitter: &EventEmitter,
    source_id: i32,
    target: AgentType,
) -> Result<ForkJob, AppCommandError> {
    let mut jobs = JOBS.lock().unwrap_or_else(|err| err.into_inner());
    jobs.retain(|_, job| !job.data.phase.terminal() || job.changed.elapsed() < FINISHED_TTL);
    if let Some(active) = jobs.values().find(|job| {
        !job.data.phase.terminal()
            && job.data.source_id == source_id
            && job.data.target_agent == target
    }) {
        return Ok(active.data.clone());
    }
    if jobs
        .values()
        .filter(|job| !job.data.phase.terminal())
        .count()
        >= MAX_QUEUED_JOBS
    {
        return Err(AppCommandError::task_execution_failed(
            "Too many conversation forks are queued.",
        ));
    }
    while jobs.len() >= MAX_FINISHED_JOBS {
        let oldest = jobs
            .iter()
            .filter(|(_, job)| job.data.phase.terminal())
            .min_by_key(|(_, job)| job.changed)
            .map(|(id, _)| id.to_owned());
        if let Some(oldest) = oldest {
            jobs.remove(&oldest);
        } else {
            break;
        }
    }
    let id = Uuid::new_v4().to_string();
    let data = ForkJob {
        id: id.clone(),
        source_id,
        target_agent: target,
        phase: ForkPhase::Queued,
        processed: 0,
        total: 0,
        message_count: 0,
        used_compaction: false,
        conversation: None,
        error: None,
    };
    jobs.insert(
        id.clone(),
        Job {
            data: data.clone(),
            changed: Instant::now(),
            cancelled: false,
        },
    );
    drop(jobs);

    let conn = db.conn.clone();
    let emitter = emitter.clone();
    let worker_id = id.clone();
    let worker = tokio::spawn(async move {
        let _permit = SLOT
            .acquire()
            .await
            .map_err(|error| AppCommandError::task_execution_failed(error.to_string()))?;
        update_job(&worker_id, ForkPhase::Preparing, 0, 0, 0, false).map_err(fork_error)?;
        run_fork(&conn, &emitter, source_id, target, &worker_id).await
    });
    tokio::spawn(async move {
        let result = worker
            .await
            .map_err(|err| AppCommandError::task_execution_failed(err.to_string()))
            .and_then(|result| result);
        with_job(&id, |job| {
            job.changed = Instant::now();
            match result {
                Ok(summary) => {
                    job.data.phase = ForkPhase::Completed;
                    job.data.conversation = Some(summary);
                }
                Err(_) if job.cancelled => job.data.phase = ForkPhase::Cancelled,
                Err(err) => {
                    job.data.phase = ForkPhase::Failed;
                    job.data.error = Some(err.to_string());
                }
            }
        });
    });
    Ok(data)
}

async fn run_fork(
    conn: &DatabaseConnection,
    emitter: &EventEmitter,
    source_id: i32,
    target: AgentType,
    job: &str,
) -> Result<DbConversationSummary, AppCommandError> {
    let source = conversation_service::get_by_id(conn, source_id).await?;
    if target == source.agent_type {
        return Err(AppCommandError::invalid_input("Choose a different agent."));
    }
    if !native_fork::supports_target(target) {
        return Err(AppCommandError::invalid_input(
            "This agent cannot import a native fork.",
        ));
    }
    if agent_setting_service::get_by_agent_type(conn, target)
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

    let folder = folder_service::get_folder_by_id(conn, source.folder_id)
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
    let source_env = agent_setting_service::load_agent_env(conn, source.agent_type).await;
    let env = agent_setting_service::load_agent_env(conn, target).await;
    let source_type = source.agent_type;
    let external_id = source
        .external_id
        .clone()
        .ok_or_else(|| fork_error(NativeForkError::Empty))?;
    let archive_path = conversation_service::fork_history_path(&source);
    let archived = source.source.as_deref()
        == Some(crate::db::entities::conversation::SOURCE_CROSS_AGENT_FORK)
        && tokio::fs::try_exists(&archive_path).await.unwrap_or(false);
    let snapshot = if archived {
        None
    } else {
        let source_env = source_env.clone();
        let id = external_id.clone();
        tokio::task::spawn_blocking(move || Snapshot::open(source_type, &source_env, &id))
            .await
            .map_err(|err| AppCommandError::task_execution_failed(err.to_string()))?
            .map_err(fork_error)?
    };
    let snapshot = snapshot.filter(|snapshot| {
        source_type == AgentType::Antigravity
            || snapshot.bytes() >= native_fork::source::STREAM_AT_BYTES
    });
    let fallback = if snapshot.is_none() && !archived {
        Some(conversation_ops::read_conversation_turns(conn, &source).await?)
    } else {
        None
    };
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
    let cwd = PathBuf::from(&folder.path);
    let job_id = job.to_owned();
    let (written, archive, message_count) = tokio::task::spawn_blocking(move || {
        let mut output = ArchiveWriter::new(&conversation_service::fork_history_root())?;
        let report = |processed, total, messages| {
            update_job(
                &job_id,
                ForkPhase::Reading,
                processed,
                total,
                messages,
                false,
            )
        };
        report(0, snapshot.as_ref().map_or(0, Snapshot::bytes), 0)?;
        if archived {
            let old = Archive::open(&archive_path)?.ok_or(NativeForkError::Empty)?;
            output.copy_from(&old, |count| report(count as u64, old.len() as u64, count))?;
            native_fork::source::visit_appended(
                source_type,
                &source_env,
                &external_id,
                old.seed(),
                |turns, processed, total| {
                    report(processed, total, output.len())?;
                    for turn in turns {
                        output.push(&turn)?;
                    }
                    report(processed, total, output.len())
                },
            )?;
        } else if let Some(snapshot) = snapshot {
            snapshot.visit(&source_env, |turns, processed, total| {
                report(processed, total, output.len())?;
                for turn in turns {
                    output.push(&turn)?;
                }
                report(processed, total, output.len())
            })?;
        } else if let Some(turns) = fallback {
            let total = turns.len() as u64;
            for (idx, turn) in turns.into_iter().enumerate() {
                output.push(&turn)?;
                report((idx + 1) as u64, total, output.len())?;
            }
        }
        let count = output.len();
        let mut used_compaction = false;
        let (written, archive) =
            output.finish(target, &env, &cwd, |processed, total, compact| {
                used_compaction = compact;
                update_job(
                    &job_id,
                    ForkPhase::Writing,
                    processed as u64,
                    total as u64,
                    count,
                    compact,
                )
            })?;
        update_job(&job_id, ForkPhase::Finalizing, 1, 1, count, used_compaction)?;
        Ok::<_, NativeForkError>((written, archive, u32::try_from(count).unwrap_or(u32::MAX)))
    })
    .await
    .map_err(|err| AppCommandError::task_execution_failed(err.to_string()))?
    .map_err(fork_error)?;
    let summary = conversation_service::create_cross_agent_fork(
        conn,
        NewCrossAgentFork {
            source_id,
            folder_id: folder.id,
            agent_type: target,
            title,
            git_branch,
            is_chat,
            external_id: written.session_id().to_owned(),
            message_count,
        },
        Some(archive),
    )
    .await?;
    written.keep();
    drop(ext_title);
    conversation_ops::emit_conversation_created(summary.id, origin);
    conversation_ops::emit_conversation_upsert(emitter, conn, summary.id).await;
    Ok(summary)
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
            None,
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
            &codeg_protocol::agent::AgentInstanceId::default_for(AgentType::ClaudeCode),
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
