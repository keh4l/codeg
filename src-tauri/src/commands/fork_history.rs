//! Paged reads for native cross-agent forks. The archive is immutable, while
//! the target Agent continues appending to its own session.
use std::ops::Range;

use codeg_history::native_fork::{archive::Archive, source, NativeForkError};
use sea_orm::DatabaseConnection;

use crate::app_error::AppCommandError;
use crate::commands::turn_window::{self, TurnWindowReq, WindowBudget, WindowMeta};
use crate::db::service::{agent_setting_service, conversation_service};
use crate::models::{
    ConversationOutline, ConversationTurnsPage, DbConversationDetail, DbConversationSummary,
    MessageTurn, TurnRole,
};

const DEFAULT_BYTES: usize = 8 * 1024 * 1024;
const DEFAULT_TAIL: usize = 120;

pub(super) struct ForkView {
    summary: DbConversationSummary,
    archive: Archive,
    native_tail: Vec<MessageTurn>,
    watermark: Option<u64>,
    index: Vec<MessageTurn>,
    sizes: Vec<usize>,
}

fn archive_error(error: NativeForkError) -> AppCommandError {
    AppCommandError::task_execution_failed("Could not read the fork history")
        .with_detail(error.to_string())
}

pub(super) async fn load(
    conn: &DatabaseConnection,
    conversation_id: i32,
) -> Result<Option<ForkView>, AppCommandError> {
    if !tokio::fs::try_exists(conversation_service::fork_history_root())
        .await
        .map_err(AppCommandError::io)?
    {
        return Ok(None);
    }
    let summary = conversation_service::get_by_id(conn, conversation_id).await?;
    if summary.source.as_deref() != Some(crate::db::entities::conversation::SOURCE_CROSS_AGENT_FORK)
    {
        return Ok(None);
    }
    let path = conversation_service::fork_history_path(&summary);
    if !tokio::fs::try_exists(&path)
        .await
        .map_err(AppCommandError::io)?
    {
        return Ok(None);
    }
    let env = agent_setting_service::load_agent_env(conn, summary.agent_type).await;
    tokio::task::spawn_blocking(move || {
        let Some(archive) = Archive::open(&path)? else {
            return Ok(None);
        };
        let source::NativeTail {
            turns: native_tail,
            watermark,
        } = match summary.external_id.as_deref() {
            Some(id) => source::read_tail(summary.agent_type, &env, id, archive.seed())?,
            None => source::NativeTail::default(),
        };
        let (mut index, mut sizes): (Vec<_>, Vec<_>) = archive.index()?.into_iter().unzip();
        for turn in &native_tail {
            // Native tail turns are already local and do not contain the
            // imported seed. Keep their complete layout for live correlation.
            index.push(turn.clone());
            sizes.push(serde_json::to_vec(turn).map_or(0, |bytes| bytes.len()));
        }
        Ok::<_, NativeForkError>(Some(ForkView {
            summary,
            archive,
            native_tail,
            watermark,
            index,
            sizes,
        }))
    })
    .await
    .map_err(|err| AppCommandError::task_execution_failed(err.to_string()))?
    .map_err(archive_error)
}

impl ForkView {
    pub fn index(&self) -> &[MessageTurn] {
        &self.index
    }

    pub fn visit(&self, mut visit: impl FnMut(MessageTurn)) -> Result<(), AppCommandError> {
        self.archive
            .visit(0..self.archive.len(), |turn| {
                visit(turn);
                Ok(())
            })
            .map_err(archive_error)?;
        for turn in &self.native_tail {
            visit(turn.clone());
        }
        Ok(())
    }

    fn range(&self, range: Range<usize>) -> Result<Vec<MessageTurn>, AppCommandError> {
        let seed_count = self.archive.len();
        let mut turns = Vec::with_capacity(range.len());
        self.archive
            .visit(range.start..range.end.min(seed_count), |turn| {
                turns.push(turn);
                Ok(())
            })
            .map_err(archive_error)?;
        let live_start = range.start.saturating_sub(seed_count);
        let live_end = range.end.saturating_sub(seed_count);
        turns.extend_from_slice(&self.native_tail[live_start..live_end]);
        Ok(turns)
    }

    fn bounded_start(&self, end: usize, limit: usize, budget: Option<WindowBudget>) -> usize {
        let bytes = budget.map_or(DEFAULT_BYTES, |b| b.max_bytes.min(DEFAULT_BYTES));
        let max_users = budget.map_or(usize::MAX, |b| b.max_user_turns);
        let lower = end.saturating_sub(limit.clamp(1, turn_window::MAX_WINDOW_TURNS));
        let mut cursor = end;
        let mut sent = 0usize;
        let mut users = 0usize;
        while cursor > 0 {
            // At the count limit, align to a user boundary if it fits.
            if cursor <= lower
                && (matches!(self.index[cursor].role, TurnRole::User)
                    || lower - cursor >= turn_window::ROUND_ALIGN_CAP)
            {
                break;
            }
            let next = self.sizes[cursor - 1];
            if cursor < end && sent.saturating_add(next) > bytes {
                break;
            }
            cursor -= 1;
            sent = sent.saturating_add(next);
            if matches!(self.index[cursor].role, TurnRole::User) {
                users += 1;
                if users >= max_users {
                    break;
                }
            }
        }
        cursor
    }

    fn fits_in_memory_window(&self, range: Range<usize>) -> bool {
        self.sizes[range]
            .iter()
            .try_fold(0usize, |sum, &size| {
                let next = sum.saturating_add(size);
                (next <= DEFAULT_BYTES).then_some(next)
            })
            .is_some()
    }

    pub fn detail(
        self,
        req: Option<TurnWindowReq>,
    ) -> Result<DbConversationDetail, AppCommandError> {
        let end = self.index.len();
        let offset = match req {
            Some(TurnWindowReq::FromIndex(start)) => {
                let start = start.min(end);
                if self.fits_in_memory_window(start..end) {
                    start
                } else {
                    self.bounded_start(end, DEFAULT_TAIL, None)
                }
            }
            Some(TurnWindowReq::Tail(limit)) => self.bounded_start(end, limit, None),
            Some(TurnWindowReq::TailBudget(limit, budget)) => {
                self.bounded_start(end, limit, Some(budget))
            }
            None if self.fits_in_memory_window(0..end) => 0,
            None => self.bounded_start(end, DEFAULT_TAIL, None),
        };
        let meta = turn_window::window_meta(&self.index, offset);
        let turns = self.range(offset..end)?;
        let mut summary = self.summary;
        summary.message_count = crate::parsers::message_turn_count(&self.index);
        if let Some(model) = self
            .native_tail
            .iter()
            .rev()
            .find_map(|turn| turn.model.as_ref())
        {
            summary.model = Some(model.clone());
        }
        Ok(DbConversationDetail {
            summary,
            turns,
            session_stats: crate::parsers::compute_session_stats(&self.native_tail),
            transcript_watermark: self.watermark,
            in_flight_user_turn_id: None,
            turns_offset: Some(offset),
            turns_total: Some(end),
            assistant_turns_before_offset: Some(meta.assistant_before),
            user_turns_before_offset: Some(meta.user_before),
            prefix_hash: Some(meta.prefix_hash),
            uncovered_prefix_max_ts: meta.uncovered_prefix_max_ts,
        })
    }

    pub fn page(
        &self,
        before: usize,
        limit: usize,
        budget: Option<WindowBudget>,
    ) -> Result<ConversationTurnsPage, AppCommandError> {
        let end = before.min(self.index.len());
        let start = self.bounded_start(end, limit, budget);
        let WindowMeta {
            offset,
            total,
            assistant_before,
            user_before,
            prefix_hash,
            uncovered_prefix_max_ts,
        } = turn_window::window_meta(&self.index, start);
        Ok(ConversationTurnsPage {
            turns: self.range(start..end)?,
            turns_offset: offset,
            turns_total: total,
            assistant_turns_before_offset: assistant_before,
            user_turns_before_offset: user_before,
            prefix_hash,
            prefix_hash_before_index: turn_window::prefix_fingerprint(&self.index[..end]),
            uncovered_prefix_max_ts,
        })
    }

    pub fn outline(&self, before: usize) -> ConversationOutline {
        let end = before.min(self.index.len());
        ConversationOutline {
            turns: turn_window::nav_outline_turns(&self.index[..end]),
            turns_total: self.index.len(),
            prefix_hash: turn_window::prefix_fingerprint(&self.index[..end]),
        }
    }
}

pub(super) async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, AppCommandError> + Send + 'static,
) -> Result<T, AppCommandError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|err| AppCommandError::task_execution_failed(err.to_string()))?
}
