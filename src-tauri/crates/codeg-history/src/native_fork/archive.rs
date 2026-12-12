//! Immutable, seekable snapshot of the copied conversation. The target's
//! transcript can then hold just its active context after a saved compaction.
use std::borrow::Cow;
use std::fs;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use super::{portable_turn, write_fork_from, NativeFork, NativeForkError};
use crate::models::message::{ContentBlock, MessageTurn, TurnRole};
use crate::models::AgentType;
use crate::parsers::{AgentEnv, COMPACTION_SUMMARY_META_KEY};

const SCHEMA: &str = "
PRAGMA journal_mode=OFF;
PRAGMA cache_size=-8192;
CREATE TABLE turns (idx INTEGER PRIMARY KEY, header TEXT NOT NULL, bytes INTEGER NOT NULL, body BLOB NOT NULL);
CREATE TABLE seed (metadata TEXT NOT NULL);
";

// A byte heuristic for using an existing native snapshot. It avoids replacing
// a short conversation's detailed context just because it was manually compacted.
const FULL_CONTEXT_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Seed {
    pub session_id: String,
    pub cursor: u64,
    pub used_compaction: bool,
    #[serde(default)]
    compact: Option<(usize, MessageTurn)>,
}

pub struct ArchiveWriter {
    // Keep this order: an aborted fork closes SQLite before removing its
    // temporary file. Windows cannot unlink the file while SQLite has it open.
    conn: Connection,
    file: NamedTempFile,
    total: usize,
    bytes: u64,
    compact: Option<(usize, MessageTurn)>,
}

impl ArchiveWriter {
    pub fn new(root: &Path) -> Result<Self, NativeForkError> {
        let staging = root.join(".tmp");
        fs::create_dir_all(&staging)?;
        let file = NamedTempFile::new_in(staging)?;
        let conn = Connection::open_with_flags(file.path(), OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        conn.execute_batch(SCHEMA)?;
        conn.execute_batch("BEGIN IMMEDIATE")?;
        Ok(Self {
            conn,
            file,
            total: 0,
            bytes: 0,
            compact: None,
        })
    }

    pub fn len(&self) -> usize {
        self.total
    }

    pub fn is_empty(&self) -> bool {
        self.total == 0
    }

    pub fn push(&mut self, turn: &MessageTurn) -> Result<(), NativeForkError> {
        let compact_summary = compaction_summary(turn);
        let Some(portable) = portable_turn(turn, format!("fork-history-{}", self.total)) else {
            return Ok(());
        };
        let json = serde_json::to_vec(&portable)?;
        // Compact each row independently. Paging needs only the requested
        // records and neither SQLite nor the decompressor retains a large log.
        let body = zstd::bulk::compress(&json, 1)?;
        let header = MessageTurn {
            blocks: preview_blocks(&portable),
            ..portable
        };
        self.conn
            .prepare_cached("INSERT INTO turns VALUES (?1, ?2, ?3, ?4)")?
            .execute(params![
                self.total as i64,
                serde_json::to_string(&header)?,
                json.len() as i64,
                body
            ])?;
        self.total += 1;
        self.bytes = self.bytes.saturating_add(json.len() as u64);
        if let Some(summary) = compact_summary {
            let only_divider = turn.blocks.len() == 2
                && matches!(
                    turn.blocks.first(),
                    Some(ContentBlock::ToolUse { meta: Some(meta), .. })
                        if meta.get(COMPACTION_SUMMARY_META_KEY).is_some()
                );
            let cut = if matches!(turn.role, TurnRole::System) || only_divider {
                self.total
            } else {
                self.total - 1
            };
            self.compact = Some((cut, MessageTurn {
                id: String::new(),
                role: TurnRole::User,
                blocks: vec![ContentBlock::Text {
                    text: format!("Context summary from the source session's last compaction\n\n{summary}"),
                }],
                timestamp: turn.timestamp,
                usage: None, model: None, duration_ms: None, completed_at: None,
                agent_message_id: None, send_id: None, extension_appended: Vec::new(),
            }));
        }
        Ok(())
    }

    /// For a fork of a fork, copy the immutable part before reading the
    /// source agent's newly appended turns.
    pub fn copy_from(
        &mut self,
        other: &Archive,
        mut progress: impl FnMut(usize) -> Result<(), NativeForkError>,
    ) -> Result<(), NativeForkError> {
        let offset = self.total;
        other.visit(0..other.len(), |turn| {
            self.push(&turn)?;
            progress(self.total)
        })?;
        if let Some((at, summary)) = &other.seed.compact {
            self.compact = Some((offset + at, summary.clone()));
        }
        Ok(())
    }

    pub fn finish(
        mut self,
        target: AgentType,
        env: &AgentEnv,
        cwd: &Path,
        mut progress: impl FnMut(usize, usize, bool) -> Result<(), NativeForkError>,
    ) -> Result<(NativeFork, PreparedArchive), NativeForkError> {
        if self.total == 0 {
            return Err(NativeForkError::Empty);
        }
        let (from, context) = match self
            .compact
            .as_ref()
            .filter(|_| self.bytes > FULL_CONTEXT_BYTES)
        {
            Some((index, summary)) => (*index, Some(summary.clone())),
            None => (0, None),
        };
        let used_compaction = context.is_some();
        let native_total = self.total.saturating_sub(from) + usize::from(used_compaction);
        progress(0, native_total, used_compaction)?;
        let written = {
            let mut stmt = self
                .conn
                .prepare("SELECT body, bytes FROM turns WHERE idx >= ?1 ORDER BY idx")?;
            let mut rows = stmt.query([from as i64])?;
            let mut processed = 0usize;
            let records = context
                .into_iter()
                .map(Ok)
                .chain(std::iter::from_fn(move || {
                    rows.next()
                        .transpose()
                        .map(|r| r.map_err(NativeForkError::from).and_then(decode_turn))
                }))
                .map(|record| {
                    let record = record?;
                    processed += 1;
                    progress(processed, native_total, used_compaction)?;
                    Ok(Cow::Owned(record))
                });
            write_fork_from(target, env, cwd, records)?
        };
        let seed = Seed {
            session_id: written.session_id().to_owned(),
            cursor: written.cursor(target)?,
            used_compaction,
            compact: self.compact.take(),
        };
        self.conn.execute(
            "INSERT INTO seed VALUES (?1)",
            [serde_json::to_string(&seed)?],
        )?;
        self.conn.execute_batch("COMMIT")?;
        self.conn.close().map_err(|(_, err)| err)?;
        self.file.as_file().sync_all()?;
        Ok((written, PreparedArchive(self.file)))
    }
}

fn preview_blocks(turn: &MessageTurn) -> Vec<ContentBlock> {
    let mut text = turn.blocks.iter().filter_map(|b| match b {
        ContentBlock::Text { text } if !text.trim().is_empty() => Some(text),
        _ => None,
    });
    let value = if matches!(turn.role, TurnRole::Assistant) {
        text.next_back()
    } else {
        text.next()
    };
    value
        .map(|value| {
            vec![ContentBlock::Text {
                text: value.chars().take(400).collect(),
            }]
        })
        .unwrap_or_default()
}

fn compaction_summary(turn: &MessageTurn) -> Option<&str> {
    turn.blocks.iter().find_map(|block| {
        let ContentBlock::ToolUse {
            tool_use_id: Some(id),
            meta: Some(meta),
            ..
        } = block
        else {
            return None;
        };
        if meta
            .get(COMPACTION_SUMMARY_META_KEY)
            .and_then(serde_json::Value::as_bool)
            != Some(true)
        {
            return None;
        }
        turn.blocks.iter().find_map(|result| match result {
            ContentBlock::ToolResult {
                tool_use_id: Some(result_id),
                output_preview: Some(text),
                is_error: false,
                ..
            } if result_id == id && !text.trim().is_empty() => Some(text.as_str()),
            _ => None,
        })
    })
}

pub struct PreparedArchive(NamedTempFile);

impl PreparedArchive {
    pub fn publish(self, path: PathBuf) -> io::Result<PublishedArchive> {
        self.0.persist_noclobber(&path).map_err(|err| err.error)?;
        Ok(PublishedArchive(Some(path)))
    }
}

pub struct PublishedArchive(Option<PathBuf>);

impl PublishedArchive {
    pub fn keep(mut self) {
        self.0.take();
    }
}

impl Drop for PublishedArchive {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = fs::remove_file(path);
        }
    }
}

pub struct Archive {
    conn: Connection,
    seed: Seed,
    total: usize,
}

impl Archive {
    pub fn open(path: &Path) -> Result<Option<Self>, NativeForkError> {
        if !path.try_exists()? {
            return Ok(None);
        }
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        conn.execute_batch("PRAGMA query_only=ON; PRAGMA cache_size=-8192")?;
        let metadata: String = conn.query_row("SELECT metadata FROM seed", [], |row| row.get(0))?;
        let total: i64 =
            conn.query_row("SELECT COALESCE(MAX(idx)+1, 0) FROM turns", [], |row| {
                row.get(0)
            })?;
        Ok(Some(Self {
            conn,
            seed: serde_json::from_str(&metadata)?,
            total: total as usize,
        }))
    }

    pub fn seed(&self) -> &Seed {
        &self.seed
    }
    pub fn len(&self) -> usize {
        self.total
    }
    pub fn is_empty(&self) -> bool {
        self.total == 0
    }

    pub fn index(&self) -> Result<Vec<(MessageTurn, usize)>, NativeForkError> {
        let mut stmt = self
            .conn
            .prepare("SELECT header, bytes FROM turns ORDER BY idx")?;
        let mut rows = stmt.query([])?;
        let mut items = Vec::with_capacity(self.total);
        while let Some(row) = rows.next()? {
            let header: String = row.get(0)?;
            let size: i64 = row.get(1)?;
            items.push((serde_json::from_str(&header)?, size as usize));
        }
        Ok(items)
    }

    pub fn visit(
        &self,
        range: Range<usize>,
        mut visit: impl FnMut(MessageTurn) -> Result<(), NativeForkError>,
    ) -> Result<(), NativeForkError> {
        let mut stmt = self
            .conn
            .prepare("SELECT body, bytes FROM turns WHERE idx >= ?1 AND idx < ?2 ORDER BY idx")?;
        let mut rows = stmt.query(params![range.start as i64, range.end as i64])?;
        while let Some(row) = rows.next()? {
            visit(decode_turn(row)?)?;
        }
        Ok(())
    }
}

fn decode_turn(row: &rusqlite::Row<'_>) -> Result<MessageTurn, NativeForkError> {
    let bytes = row
        .get_ref(0)?
        .as_blob()
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    let size: i64 = row.get(1)?;
    let decoded = zstd::bulk::decompress(bytes, usize::try_from(size).map_err(io::Error::other)?)?;
    Ok(serde_json::from_slice(&decoded)?)
}
