//! Immutable, seekable snapshot of the copied conversation. Codeg's timeline
//! reads the fork's earlier turns from here, with their tool cards. The
//! target's transcript can then hold just its active context after a saved
//! compaction, with tool calls as shortened text.
use std::fs;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use super::seed::{self, SeedStream, ToolPlan};
use super::{write_fork_from, NativeFork, NativeForkError};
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

/// Archives written before tool cards were kept hold tool calls as
/// `[Historical tool …]` text. They are read back as cards.
const FORMAT_STRUCTURED: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Seed {
    pub session_id: String,
    pub cursor: u64,
    pub used_compaction: bool,
    #[serde(default)]
    compact: Option<(usize, MessageTurn)>,
    #[serde(default)]
    format: u32,
}

/// A seed record for tests that check what a native session added.
#[cfg(test)]
pub(crate) fn test_seed(session_id: &str, cursor: u64) -> Seed {
    Seed {
        session_id: session_id.to_owned(),
        cursor,
        used_compaction: false,
        compact: None,
        format: FORMAT_STRUCTURED,
    }
}

pub struct ArchiveWriter {
    // Keep this order: an aborted fork closes SQLite before removing its
    // temporary file. Windows cannot unlink the file while SQLite has it open.
    conn: Connection,
    file: NamedTempFile,
    total: usize,
    bytes: u64,
    compact: Option<(usize, MessageTurn)>,
    /// Each row's tool text sizes, for sizing the native seed.
    tools: Vec<Vec<(bool, usize)>>,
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
            tools: Vec::new(),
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
        let Some(portable) = archived_turn(turn, format!("fork-history-{}", self.total)) else {
            return Ok(());
        };
        let json = serde_json::to_vec(&portable)?;
        // Compact each row independently. Paging needs only the requested
        // records and neither SQLite nor the decompressor retains a large log.
        let body = zstd::bulk::compress(&json, 1)?;
        let header = MessageTurn {
            blocks: preview_blocks(&portable),
            ..portable.clone()
        };
        let header_source = portable;
        self.conn
            .prepare_cached("INSERT INTO turns VALUES (?1, ?2, ?3, ?4)")?
            .execute(params![
                self.total as i64,
                serde_json::to_string(&header)?,
                json.len() as i64,
                body
            ])?;
        self.tools.push(seed::tool_sizes(&header_source));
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
        let plan = ToolPlan::from_sizes(
            self.tools
                .get(from..)
                .unwrap_or_default()
                .iter()
                .flatten()
                .copied(),
        );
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
                    rows.next().transpose().map(|r| {
                        r.map_err(NativeForkError::from)
                            .and_then(|row| decode_turn(row, FORMAT_STRUCTURED))
                    })
                }))
                .map(|record| {
                    let record = record?;
                    processed += 1;
                    progress(processed, native_total, used_compaction)?;
                    Ok(Box::new(record))
                });
            write_fork_from(target, env, cwd, SeedStream::new(records, plan))?
        };
        let seed = Seed {
            session_id: written.session_id().to_owned(),
            cursor: written.cursor(),
            used_compaction,
            compact: self.compact.take(),
            format: FORMAT_STRUCTURED,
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
            let mut header: MessageTurn = serde_json::from_str(&header)?;
            if self.seed.format < FORMAT_STRUCTURED {
                // The preview is a cut-off copy of one text block. A flattened
                // tool call there is neither prose nor a usable card.
                header.blocks.retain(|block| {
                    !matches!(block, ContentBlock::Text { text } if text.starts_with("[Historical tool"))
                });
            }
            items.push((header, size as usize));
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
            visit(decode_turn(row, self.seed.format)?)?;
        }
        Ok(())
    }
}

fn decode_turn(row: &rusqlite::Row<'_>, format: u32) -> Result<MessageTurn, NativeForkError> {
    let bytes = row
        .get_ref(0)?
        .as_blob()
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    let size: i64 = row.get(1)?;
    let decoded = zstd::bulk::decompress(bytes, usize::try_from(size).map_err(io::Error::other)?)?;
    let mut turn: MessageTurn = serde_json::from_slice(&decoded)?;
    if format < FORMAT_STRUCTURED {
        restore_tool_cards(&mut turn);
    }
    Ok(turn)
}

/// The turn as the fork's timeline shows it: the source's blocks without
/// reasoning, usage or the source model, and tool metadata only for
/// compaction markers. `None` when nothing is left.
fn archived_turn(turn: &MessageTurn, id: String) -> Option<MessageTurn> {
    let user = matches!(turn.role, TurnRole::User);
    let blocks: Vec<ContentBlock> = turn
        .blocks
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Thinking { .. } => None,
            ContentBlock::Text { text } if text.trim().is_empty() => None,
            ContentBlock::Image { data, .. } if data.is_empty() || !user => None,
            ContentBlock::ToolUse {
                tool_use_id,
                tool_name,
                input_preview,
                status,
                meta,
            } => Some(ContentBlock::ToolUse {
                tool_use_id: tool_use_id.clone(),
                tool_name: tool_name.clone(),
                input_preview: input_preview.clone(),
                status: status.clone(),
                meta: meta.as_ref().and_then(display_meta),
            }),
            ContentBlock::ToolResult { .. } => Some(block.clone()),
            other => Some(other.clone()),
        })
        .collect();
    (!blocks.is_empty()).then(|| MessageTurn {
        id,
        role: turn.role.clone(),
        blocks,
        timestamp: turn.timestamp,
        usage: None,
        model: None,
        duration_ms: turn.duration_ms,
        completed_at: turn.completed_at,
        agent_message_id: None,
        send_id: None,
        extension_appended: Vec::new(),
    })
}

/// Keys of a tool call's metadata that bind it to the source conversation's
/// live state: a delegation's child connection, an approval waiting for an
/// answer, the call that launched it. A fork is a different conversation, so
/// these stay behind; what renders the card (exit codes, compaction, script
/// calls, sub-agent links) is kept.
const LIVE_META_KEYS: [&str; 4] = [
    "codeg.delegation",
    "codeg.approval",
    "codeg.parentToolCallId",
    "codeg.opencodeChildStatus",
];

fn display_meta(meta: &serde_json::Value) -> Option<serde_json::Value> {
    let source = meta.as_object()?;
    let kept: serde_json::Map<_, _> = source
        .iter()
        .filter(|(key, _)| !LIVE_META_KEYS.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    (!kept.is_empty()).then_some(serde_json::Value::Object(kept))
}

/// Read flattened `[Historical tool call: …]` / `[Historical tool result]`
/// text back as tool cards. A turn's calls and results pair up in order only
/// when there are as many of each; otherwise a result stays text, since a
/// call whose output was never recorded would shift every later pair onto
/// the wrong card.
fn restore_tool_cards(turn: &mut MessageTurn) {
    enum Flat<'a> {
        Call(&'a str, &'a str),
        Output(&'a str, bool),
    }
    fn flat(text: &str) -> Option<Flat<'_>> {
        if let Some(rest) = text.strip_prefix("[Historical tool call: ") {
            let (name, input) = rest.split_once(']')?;
            return Some(Flat::Call(name, input.strip_prefix('\n').unwrap_or(input)));
        }
        let (output, is_error) = if let Some(rest) = text.strip_prefix("[Historical tool result]") {
            (rest, false)
        } else {
            (text.strip_prefix("[Historical tool error]")?, true)
        };
        Some(Flat::Output(
            output.strip_prefix('\n').unwrap_or(output),
            is_error,
        ))
    }
    let (mut calls, mut outputs) = (0usize, 0usize);
    for block in &turn.blocks {
        if let ContentBlock::Text { text } = block {
            match flat(text) {
                Some(Flat::Call(..)) => calls += 1,
                Some(Flat::Output(..)) => outputs += 1,
                None => {}
            }
        }
    }
    let pair = calls == outputs;
    let (mut call, mut output) = (0usize, 0usize);
    let id = |n: usize| format!("{}-call-{n}", turn.id);
    let blocks = std::mem::take(&mut turn.blocks);
    turn.blocks = blocks
        .into_iter()
        .map(|block| {
            let ContentBlock::Text { text } = &block else {
                return block;
            };
            match flat(text) {
                Some(Flat::Call(name, input)) => {
                    call += 1;
                    ContentBlock::ToolUse {
                        tool_use_id: Some(id(call - 1)),
                        tool_name: name.to_owned(),
                        input_preview: (!input.is_empty()).then(|| input.to_owned()),
                        status: None,
                        meta: None,
                    }
                }
                Some(Flat::Output(text, is_error)) if pair && output < call => {
                    output += 1;
                    ContentBlock::ToolResult {
                        tool_use_id: Some(id(output - 1)),
                        output_preview: Some(text.to_owned()),
                        is_error,
                        agent_stats: None,
                        images: Vec::new(),
                        exit_code: None,
                    }
                }
                _ => block,
            }
        })
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_turn(texts: &[&str]) -> MessageTurn {
        MessageTurn {
            id: "t".into(),
            role: TurnRole::Assistant,
            blocks: texts
                .iter()
                .map(|text| ContentBlock::Text {
                    text: (*text).into(),
                })
                .collect(),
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

    fn pairs(turn: &MessageTurn) -> Vec<(String, String)> {
        let mut names = std::collections::HashMap::new();
        let mut out = Vec::new();
        for block in &turn.blocks {
            match block {
                ContentBlock::ToolUse {
                    tool_use_id: Some(id),
                    input_preview,
                    ..
                } => {
                    names.insert(id.clone(), input_preview.clone().unwrap_or_default());
                }
                ContentBlock::ToolResult {
                    tool_use_id: Some(id),
                    output_preview: Some(output),
                    ..
                } => out.push((names[id].clone(), output.clone())),
                _ => {}
            }
        }
        out
    }

    #[test]
    fn parallel_calls_get_their_own_outputs() {
        let mut turn = flat_turn(&[
            "[Historical tool call: exec_command]\nA",
            "[Historical tool call: exec_command]\nB",
            "[Historical tool result]\nout A",
            "[Historical tool error]\nout B",
            "done",
        ]);
        restore_tool_cards(&mut turn);
        assert_eq!(
            pairs(&turn),
            [("A".into(), "out A".into()), ("B".into(), "out B".into())]
        );
        assert!(matches!(&turn.blocks[4], ContentBlock::Text { text } if text == "done"));
    }

    #[test]
    fn unmatched_outputs_stay_text() {
        let mut turn = flat_turn(&[
            "[Historical tool call: read]\nA",
            "[Historical tool call: read]\nB",
            "[Historical tool result]\nout B",
        ]);
        restore_tool_cards(&mut turn);
        assert!(pairs(&turn).is_empty());
        assert!(matches!(&turn.blocks[2], ContentBlock::Text { .. }));
        assert!(matches!(&turn.blocks[0], ContentBlock::ToolUse { .. }));
    }

    #[test]
    fn display_meta_drops_only_live_state() {
        let meta = serde_json::json!({
            "codeg.delegation": {"status": "running"},
            "codeg.exitCode": 2,
            "contextCompaction": {"version": 1},
        });
        let kept = display_meta(&meta).unwrap();
        assert!(kept.get("codeg.delegation").is_none());
        assert_eq!(kept["codeg.exitCode"], 2);
        assert!(kept.get("contextCompaction").is_some());
        assert!(display_meta(&serde_json::json!({"codeg.approval": {}})).is_none());
    }
}
