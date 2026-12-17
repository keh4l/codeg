//! Read independent history in bounded batches, using the same record
//! projection that the normal conversation viewer uses.
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::PathBuf;

use prost::Message as _;
use serde::Deserialize;

use super::{archive::Seed, NativeForkError};
use crate::models::message::MessageTurn;
use crate::models::AgentType;
use crate::parsers::{
    self, antigravity, claude, claude_rewind, codex, cursor, grok, kiro, AgentEnv,
};

const BATCH_BYTES: usize = 4 * 1024 * 1024;
const MAX_BATCH_BYTES: usize = 24 * 1024 * 1024;
/// Small transcripts keep the original full-session projection, including
/// relationships such as tool results that arrive many rounds later.
pub const STREAM_AT_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug)]
struct Part {
    path: PathBuf,
    size: u64,
    from_ordinal: Option<u64>,
    until_ordinal: Option<u64>,
    inherited: bool,
}

#[derive(Debug)]
enum Input {
    Codex(Vec<Part>),
    Claude(Part),
    Antigravity(Part),
}

/// File sizes are captured at selection time. JSONL input ends at the last
/// complete line inside that snapshot even if the source agent keeps writing.
pub struct Snapshot {
    input: Input,
    session_id: String,
    total: u64,
}

impl Snapshot {
    pub fn open(
        agent: AgentType,
        env: &AgentEnv,
        session: &str,
    ) -> Result<Option<Self>, NativeForkError> {
        if !parsers::is_safe_subagent_id(session) {
            return Ok(None);
        }
        let part = |path: PathBuf| -> io::Result<Part> {
            let size = fs::metadata(&path)?.len();
            Ok(Part {
                path,
                size,
                from_ordinal: None,
                until_ordinal: None,
                inherited: false,
            })
        };
        let input = match agent {
            AgentType::Codex => {
                let parser = codex::CodexParser::for_env(env);
                let Some(path) = parser.find_current_rollout(session) else {
                    return Ok(None);
                };
                let mut current = path;
                let mut newest_first = Vec::new();
                let mut upper = None;
                let mut visited = HashSet::new();
                let mut inherited = false;
                while visited.insert(current.clone()) {
                    let mut p = part(current)?;
                    let headers = open_lines(&p, 0)?
                        .lines()
                        .take(4)
                        .collect::<io::Result<Vec<_>>>()?;
                    let pointer = codex::inherited_history_pointer(&headers);
                    let base = pointer.as_ref().and_then(|(_, id, cut)| {
                        let path = parser.find_rollout_by_rollout_id(id)?;
                        (!visited.contains(&path)).then_some((path, *cut))
                    });
                    let agent_cut = headers.iter().find_map(|line| {
                        let value: serde_json::Value = serde_json::from_str(line).ok()?;
                        if value.get("type")?.as_str()? != "session_meta" {
                            return None;
                        }
                        let payload = value.get("payload")?;
                        codex::codex_parent_thread_id(payload)?;
                        payload.get("subagent_history_start_ordinal")?.as_u64()
                    });
                    p.until_ordinal = upper;
                    p.from_ordinal = base
                        .as_ref()
                        .map(|(_, cut)| *cut)
                        .into_iter()
                        .chain(agent_cut)
                        .max();
                    p.inherited = inherited;
                    newest_first.push(p);
                    let Some((next, cut)) = base else { break };
                    upper = Some(upper.map_or(cut, |older: u64| older.min(cut)));
                    current = next;
                    inherited = true;
                }
                newest_first.reverse();
                Input::Codex(newest_first)
            }
            AgentType::ClaudeCode => {
                let root = claude::resolve_claude_projects_dir_for_env(env);
                let path = if let Some(path) = claude::find_session_file_in(&root, session) {
                    claude::follow_clear_rollover_chain(&path, session).1
                } else if let Some(path) = claude::find_subagent_transcript_in(&root, session) {
                    path
                } else {
                    return Ok(None);
                };
                Input::Claude(part(path)?)
            }
            AgentType::Antigravity => {
                let parser = antigravity::AntigravityParser::for_env(env);
                let Some(path) = parser.resolve_db(session) else {
                    return Ok(None);
                };
                Input::Antigravity(part(path)?)
            }
            _ => return Ok(None),
        };
        let total = match &input {
            Input::Codex(parts) => parts.iter().map(|part| part.size).sum(),
            Input::Claude(part) | Input::Antigravity(part) => part.size,
        };
        Ok(Some(Self {
            input,
            session_id: session.to_owned(),
            total,
        }))
    }

    pub fn bytes(&self) -> u64 {
        self.total
    }

    pub fn visit(
        &self,
        env: &AgentEnv,
        visit: impl FnMut(Vec<MessageTurn>, u64, u64) -> Result<(), NativeForkError>,
    ) -> Result<(), NativeForkError> {
        self.visit_from(env, 0, true, visit)
    }

    fn visit_from<F>(
        &self,
        env: &AgentEnv,
        cursor: u64,
        portable: bool,
        mut visit: F,
    ) -> Result<(), NativeForkError>
    where
        F: FnMut(Vec<MessageTurn>, u64, u64) -> Result<(), NativeForkError>,
    {
        match &self.input {
            Input::Codex(parts) => {
                let parser = codex::CodexParser::for_env(env);
                let path = &parts.last().ok_or(NativeForkError::Empty)?.path;
                let mut progress = 0;
                let mut raw = Vec::<(String, bool)>::new();
                let mut bytes = 0usize;
                let mut seen_answer = false;
                let mut has_task_boundaries = false;
                let mut latest_prompt = false;
                // The current thread's header supplies cwd and lineage even
                // while a batch consists entirely of ancestor records.
                let header = open_lines(parts.last().unwrap(), 0)?
                    .lines()
                    .next()
                    .transpose()?;
                let emit = |records: &mut Vec<(String, bool)>,
                            progress,
                            callback: &mut F|
                 -> Result<(), NativeForkError> {
                    if records.is_empty() {
                        return Ok(());
                    }
                    let init = header.iter().cloned().map(|line| (line, false));
                    let mut detail = parser.parse_records(
                        path,
                        &self.session_id,
                        init.chain(records.drain(..)),
                    )?;
                    parsers::sanitize_detail(&mut detail);
                    callback(detail.turns, progress, self.total)
                };
                for part in parts {
                    let cut = if parts.len() == 1 {
                        cursor.min(part.size)
                    } else {
                        0
                    };
                    let mut lines = open_lines(part, cut)?;
                    progress += cut;
                    let mut line = String::new();
                    loop {
                        line.clear();
                        let read = lines.read_line(&mut line)?;
                        if read == 0 {
                            break;
                        }
                        let frame = serde_json::from_str::<CodexFrame<'_>>(&line).ok();
                        if let Some(frame) = frame {
                            let payload = frame.payload.as_ref();
                            let kind = payload.map_or("", |p| p.kind);
                            let role = payload.and_then(|p| p.role).unwrap_or("");
                            let ordinal = frame.ordinal;
                            let start_task = frame.kind == "event_msg" && kind == "task_started";
                            let prompt = (frame.kind == "event_msg" && kind == "user_message")
                                || (frame.kind == "response_item"
                                    && kind == "message"
                                    && role == "user");
                            let answer = (frame.kind == "event_msg" && kind == "agent_message")
                                || (frame.kind == "response_item"
                                    && kind == "message"
                                    && role == "assistant");
                            let keep = ordinal.is_none_or(|n| {
                                part.from_ordinal.is_none_or(|cut| n >= cut)
                                    && part.until_ordinal.is_none_or(|cut| n < cut)
                            });
                            if keep && frame.kind != "session_meta" {
                                if bytes >= MAX_BATCH_BYTES
                                    || (bytes >= BATCH_BYTES
                                        && (start_task
                                            || (!has_task_boundaries
                                                && prompt
                                                && seen_answer
                                                && !latest_prompt)))
                                {
                                    emit(&mut raw, progress, &mut visit)?;
                                    bytes = 0;
                                    seen_answer = false;
                                }
                                has_task_boundaries |= start_task;
                                if prompt {
                                    seen_answer = false;
                                }
                                if prompt || answer {
                                    latest_prompt = prompt;
                                }
                                seen_answer |= answer;
                                // Avoid holding large, opaque provider state
                                // that has no portable content.
                                if !portable
                                    || !matches!(
                                        (frame.kind, kind),
                                        ("response_item", "reasoning")
                                            | ("token_usage_record", _)
                                            | ("event_msg", "token_count")
                                    )
                                {
                                    bytes += read;
                                    raw.push((std::mem::take(&mut line), part.inherited));
                                }
                            }
                        }
                        progress += read as u64;
                        if crossed_progress_boundary(progress, read) {
                            // Large reasoning-only regions still report progress.
                            visit(Vec::new(), progress, self.total)?;
                        }
                    }
                }
                emit(&mut raw, progress, &mut visit)?;
            }
            Input::Claude(part) => {
                let parser = claude::ClaudeParser::for_env(env);
                let cut = cursor.min(part.size);
                let pending = claude_rewind::pending_rewind_drop(&part.path);
                // The rewind graph keeps only metadata, not message bodies.
                let mut scanned = cut;
                let lines = open_lines(part, cut)?.lines().map(|line| {
                    if let Ok(line) = &line {
                        scanned += line.len() as u64 + 1;
                        if crossed_progress_boundary(scanned, line.len() + 1) {
                            visit(Vec::new(), scanned / 2, self.total).map_err(io::Error::other)?;
                        }
                    }
                    line
                });
                let mask = claude_rewind::rewound_stream(lines, pending.as_deref())?;
                let mut lines = open_lines(part, cut)?;
                let mut raw = Vec::new();
                let mut bytes = 0usize;
                let mut processed = cut;
                let mut index = 0;
                let emit = |lines: &mut Vec<String>,
                            processed,
                            callback: &mut F|
                 -> Result<(), NativeForkError> {
                    if lines.is_empty() {
                        return Ok(());
                    }
                    let mut detail = parser.parse_records(
                        &part.path,
                        &self.session_id,
                        lines.iter().map(String::as_str),
                        processed,
                        false,
                    )?;
                    parsers::sanitize_detail(&mut detail);
                    lines.clear();
                    callback(detail.turns, self.total / 2 + processed / 2, self.total)
                };
                let mut line = String::new();
                loop {
                    line.clear();
                    let read = lines.read_line(&mut line)?;
                    if read == 0 {
                        break;
                    }
                    let dropped = mask
                        .as_ref()
                        .is_some_and(|mask| mask.get(index) == Some(&true));
                    index += 1;
                    if !dropped {
                        if bytes >= MAX_BATCH_BYTES
                            || (bytes >= BATCH_BYTES && claude_rewind::is_prompt(&line))
                        {
                            emit(&mut raw, processed, &mut visit)?;
                            bytes = 0;
                        }
                        bytes += read;
                        raw.push(std::mem::take(&mut line));
                    }
                    processed += read as u64;
                }
                emit(&mut raw, processed, &mut visit)?;
            }
            Input::Antigravity(part) => {
                let Some(conn) = antigravity::open_trajectory(&part.path) else {
                    return Ok(());
                };
                let mut query = conn
                    .prepare("SELECT idx, step_payload FROM steps WHERE idx >= ?1 ORDER BY idx")?;
                let mut rows = query.query([i64::try_from(cursor).map_err(io::Error::other)?])?;
                let parent = antigravity::read_trajectory_metadata(&part.path)
                    .and_then(|metadata| metadata.parent())
                    .filter(|id| id != &self.session_id);
                let project = |steps: &[_], indices: &[_]| {
                    if portable {
                        antigravity::project_fork_steps(steps, indices, parent.as_deref())
                    } else {
                        antigravity::project_steps_in(steps, Some(indices), parent.as_deref())
                    }
                };
                let count: i64 = conn.query_row(
                    "SELECT count(*) FROM steps WHERE idx >= ?1",
                    [i64::try_from(cursor).map_err(io::Error::other)?],
                    |r| r.get(0),
                )?;
                let mut steps = Vec::new();
                let mut indices = Vec::new();
                let mut bytes = 0usize;
                let mut processed = 0u64;
                while let Some(row) = rows.next()? {
                    let idx: i64 = row.get(0)?;
                    let payload: Vec<u8> = row.get(1)?;
                    let Ok(step) = antigravity::Step::decode(payload.as_slice()) else {
                        continue;
                    };
                    if bytes >= MAX_BATCH_BYTES
                        || (bytes >= BATCH_BYTES && step.user_input.is_some())
                    {
                        let mut turns = project(&steps, &indices).turns;
                        parsers::sanitize_turns(&mut turns);
                        visit(turns, processed, count as u64)?;
                        steps.clear();
                        indices.clear();
                        bytes = 0;
                    }
                    bytes += payload.len();
                    steps.push(step);
                    indices.push(idx);
                    processed += 1;
                }
                let mut turns = project(&steps, &indices).turns;
                parsers::sanitize_turns(&mut turns);
                visit(turns, count as u64, count as u64)?;
            }
        }
        Ok(())
    }
}

fn open_lines(part: &Part, offset: u64) -> io::Result<BufReader<std::io::Take<File>>> {
    let mut file = File::open(&part.path)?;
    if file.metadata()?.len() < part.size {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "The source transcript changed during the fork",
        ));
    }
    file.seek(SeekFrom::Start(offset))?;
    Ok(BufReader::with_capacity(
        256 * 1024,
        file.take(part.size.saturating_sub(offset)),
    ))
}

fn crossed_progress_boundary(processed: u64, bytes: usize) -> bool {
    const INTERVAL: u64 = 256 * 1024;
    processed / INTERVAL != processed.saturating_sub(bytes as u64) / INTERVAL
}

#[derive(Deserialize)]
struct CodexFrame<'a> {
    #[serde(rename = "type", borrow)]
    kind: &'a str,
    #[serde(default)]
    ordinal: Option<u64>,
    #[serde(borrow, default)]
    payload: Option<CodexPayload<'a>>,
}

#[derive(Deserialize)]
struct CodexPayload<'a> {
    #[serde(rename = "type", borrow, default)]
    kind: &'a str,
    #[serde(borrow, default)]
    role: Option<&'a str>,
}

#[derive(Default)]
pub struct NativeTail {
    pub turns: Vec<MessageTurn>,
    pub watermark: Option<u64>,
}

/// What Kiro, Cursor or Grok added to `session` after `cursor` (a byte offset,
/// or a turn index for Cursor), read with the agent's own parser, and the end
/// of what was read. These sessions are read whole; their histories are kept
/// small by the seed.
fn parsed_tail(
    agent: AgentType,
    env: &AgentEnv,
    session: &str,
    cursor: u64,
) -> Option<(Vec<MessageTurn>, u64)> {
    let (mut turns, end) = match agent {
        AgentType::Kiro => kiro::KiroParser::for_env(env).turns_from(session, cursor)?,
        AgentType::Cursor => cursor::CursorParser::for_env(env).turns_from(session, cursor)?,
        AgentType::Grok => grok::GrokParser::for_env(env).turns_from(session, cursor)?,
        _ => return None,
    };
    parsers::sanitize_turns(&mut turns);
    Some((turns, end))
}

fn reads_parsed_tail(agent: AgentType) -> bool {
    matches!(agent, AgentType::Kiro | AgentType::Cursor | AgentType::Grok)
}

pub fn visit_appended(
    agent: AgentType,
    env: &AgentEnv,
    session: &str,
    seed: &Seed,
    mut visit: impl FnMut(Vec<MessageTurn>, u64, u64) -> Result<(), NativeForkError>,
) -> Result<(), NativeForkError> {
    if reads_parsed_tail(agent) {
        let cursor = if session == seed.session_id {
            seed.cursor
        } else {
            0
        };
        if let Some((turns, end)) = parsed_tail(agent, env, session, cursor) {
            visit(turns, end, end)?;
        }
        return Ok(());
    }
    if let Some(snapshot) = Snapshot::open(agent, env, session)? {
        let cursor = if session == seed.session_id {
            seed.cursor
        } else {
            0
        };
        if agent == AgentType::Antigravity || cursor != snapshot.bytes() {
            snapshot.visit_from(env, cursor, true, visit)?;
        }
    }
    Ok(())
}

/// Read only what the native target appended, using the cursor recorded after
/// the seed was flushed. The immutable seed itself is always read by index.
pub fn read_tail(
    agent: AgentType,
    env: &AgentEnv,
    session: &str,
    seed: &Seed,
) -> Result<NativeTail, NativeForkError> {
    if reads_parsed_tail(agent) {
        let cursor = if session == seed.session_id {
            seed.cursor
        } else {
            0
        };
        let mut turns = parsed_tail(agent, env, session, cursor)
            .map(|(turns, _)| turns)
            .unwrap_or_default();
        for (idx, turn) in turns.iter_mut().enumerate() {
            turn.id = format!("fork-live-{idx}");
        }
        return Ok(NativeTail {
            turns,
            watermark: None,
        });
    }
    let Some(snapshot) = Snapshot::open(agent, env, session)? else {
        return Ok(NativeTail::default());
    };
    let watermark = (agent == AgentType::ClaudeCode).then_some(snapshot.bytes());
    let cursor = if session == seed.session_id {
        seed.cursor
    } else {
        0
    };
    if agent != AgentType::Antigravity && cursor == snapshot.bytes() {
        return Ok(NativeTail {
            turns: Vec::new(),
            watermark,
        });
    }
    let mut all = Vec::new();
    snapshot.visit_from(env, cursor, false, |turns, _, _| {
        all.extend(turns);
        Ok(())
    })?;
    for (idx, turn) in all.iter_mut().enumerate() {
        turn.id = format!("fork-live-{idx}");
    }
    Ok(NativeTail {
        turns: all,
        watermark,
    })
}
