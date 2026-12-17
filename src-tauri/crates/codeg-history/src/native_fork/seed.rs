//! What the target agent reads back: the archived turns as alternating user
//! and assistant messages. Prose and user images are copied unchanged. Tool
//! calls and results become text. The newest ones keep most of their text,
//! and older ones are shortened, so a long tool-heavy history still fits the
//! target's context window. Codeg's own timeline shows the archive instead,
//! where the tool cards stay whole.

use std::collections::{HashSet, VecDeque};
use std::ops::Deref;

use chrono::{DateTime, Utc};

use super::NativeForkError;
use crate::models::message::{ContentBlock, MessageTurn, TurnRole};

/// Opens a history whose first message is a reply. Kiro, Claude Code and
/// Cursor expect the user to speak first.
pub(super) const STUB_PROMPT: &str = "(This conversation was continued from another agent.)";
/// Closes a history that ends on a prompt, so the next prompt is not the
/// second user message in a row. Kiro refuses that history.
pub(super) const STUB_REPLY: &str = "(No reply was recorded for this message.)";

const IMAGE_MIMES: [&str; 4] = ["image/jpeg", "image/png", "image/gif", "image/webp"];

/// Bytes of tool text the whole seed may hold, spent from the newest block back.
const TOOL_TEXT_BUDGET: usize = 192 * 1024;
/// The newest calls and results keep more of their text than older ones.
const RECENT_TOOL_BLOCKS: usize = 24;
const RECENT_CALL_CAP: usize = 4 * 1024;
const RECENT_RESULT_CAP: usize = 6 * 1024;
const OLDER_CALL_CAP: usize = 1024;
const OLDER_RESULT_CAP: usize = 1536;

#[derive(Debug, Clone)]
pub(super) struct SeedMessage {
    pub user: bool,
    pub at: DateTime<Utc>,
    pub parts: Vec<SeedPart>,
}

#[derive(Debug, Clone)]
pub(super) enum SeedPart {
    Text(String),
    Image { mime: String, data: String },
}

impl SeedMessage {
    fn stub(user: bool, at: DateTime<Utc>) -> Self {
        let text = if user { STUB_PROMPT } else { STUB_REPLY };
        Self {
            user,
            at,
            parts: vec![SeedPart::Text(text.to_owned())],
        }
    }

    pub fn role(&self) -> &'static str {
        if self.user {
            "user"
        } else {
            "assistant"
        }
    }

    /// The text parts, separated by a blank line.
    pub fn text(&self) -> String {
        self.parts
            .iter()
            .filter_map(|part| match part {
                SeedPart::Text(text) => Some(text.as_str()),
                SeedPart::Image { .. } => None,
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    /// `(mime type, base64 data)` of each image, in order.
    pub fn images(&self) -> impl Iterator<Item = (&str, &str)> {
        self.parts.iter().filter_map(|part| match part {
            SeedPart::Image { mime, data } => Some((mime.as_str(), data.as_str())),
            SeedPart::Text(_) => None,
        })
    }
}

/// What one archived block contributes to the seed.
enum Item<'a> {
    Text(&'a str),
    Image(&'a str, &'a str),
    Call(&'a str, &'a str),
    Output(String, &'a str),
}

impl Item<'_> {
    /// Size before any cap, for a call or an output.
    fn tool_size(&self) -> Option<(bool, usize)> {
        match self {
            Item::Call(name, input) => Some((true, name.len() + input.len())),
            Item::Output(_, text) => Some((false, text.len())),
            _ => None,
        }
    }
}

fn is_compaction(meta: Option<&serde_json::Value>) -> bool {
    meta.is_some_and(|meta| meta.get("contextCompaction").is_some())
}

/// The seed's view of a turn. System turns, reasoning, failures, generated
/// images and compaction markers stay out: the compaction summary is added on
/// its own when the fork resumes from it.
fn items(turn: &MessageTurn) -> Vec<Item<'_>> {
    let user = match turn.role {
        TurnRole::User => true,
        TurnRole::Assistant => false,
        TurnRole::System => return Vec::new(),
    };
    let compaction: HashSet<&str> = turn
        .blocks
        .iter()
        .filter_map(|block| match block {
            ContentBlock::ToolUse {
                tool_use_id: Some(id),
                meta,
                ..
            } if is_compaction(meta.as_ref()) => Some(id.as_str()),
            _ => None,
        })
        .collect();
    let mut items = Vec::new();
    for block in &turn.blocks {
        match block {
            ContentBlock::Text { text } if !text.trim().is_empty() => items.push(Item::Text(text)),
            ContentBlock::Image {
                data, mime_type, ..
            } if user && !data.is_empty() && IMAGE_MIMES.contains(&mime_type.as_str()) => {
                items.push(Item::Image(mime_type, data));
            }
            ContentBlock::ToolUse {
                tool_name,
                input_preview,
                meta,
                ..
            } if !is_compaction(meta.as_ref()) => {
                items.push(Item::Call(
                    tool_name,
                    input_preview.as_deref().unwrap_or_default().trim(),
                ));
            }
            ContentBlock::ToolResult {
                tool_use_id,
                output_preview: Some(output),
                is_error,
                ..
            } if !output.trim().is_empty()
                && !tool_use_id
                    .as_deref()
                    .is_some_and(|id| compaction.contains(id)) =>
            {
                let label = if *is_error {
                    "Historical tool error"
                } else {
                    "Historical tool result"
                };
                items.push(Item::Output(label.to_owned(), output));
            }
            ContentBlock::DelegationResults { tasks, .. } => {
                for task in tasks {
                    if let Some(preview) = task.preview.as_deref().filter(|p| !p.trim().is_empty())
                    {
                        items.push(Item::Output(
                            format!(
                                "Historical delegation result, session {}",
                                task.child_conversation_id
                            ),
                            preview,
                        ));
                    }
                }
            }
            _ => {}
        }
    }
    items
}

/// `(is a call, size)` of each tool call and output the seed renders for
/// `turn`, in the order [`SeedStream`] meets them.
pub(super) fn tool_sizes(turn: &MessageTurn) -> Vec<(bool, usize)> {
    items(turn).iter().filter_map(Item::tool_size).collect()
}

/// How much of each tool call and output goes into the seed, decided from the
/// newest back so the most recent work keeps the most detail. `None` means
/// the block only shows up in a one-line list of omitted calls.
#[derive(Debug, Default)]
pub struct ToolPlan {
    caps: Vec<Option<usize>>,
    next: usize,
}

impl ToolPlan {
    pub(super) fn from_sizes(sizes: impl IntoIterator<Item = (bool, usize)>) -> Self {
        let sizes: Vec<(bool, usize)> = sizes.into_iter().collect();
        let mut caps = vec![None; sizes.len()];
        let mut remaining = TOOL_TEXT_BUDGET;
        for (rank, (index, &(call, size))) in sizes.iter().enumerate().rev().enumerate() {
            let cap = match (rank < RECENT_TOOL_BLOCKS, call) {
                (true, true) => RECENT_CALL_CAP,
                (true, false) => RECENT_RESULT_CAP,
                (false, true) => OLDER_CALL_CAP,
                (false, false) => OLDER_RESULT_CAP,
            };
            let want = size.min(cap);
            if want > remaining {
                // Older blocks stay out, so the copied part is one contiguous
                // stretch that ends at the newest call.
                break;
            }
            remaining -= want;
            caps[index] = Some(want);
        }
        Self { caps, next: 0 }
    }

    pub(super) fn for_turns<'a>(turns: impl IntoIterator<Item = &'a MessageTurn>) -> Self {
        Self::from_sizes(turns.into_iter().flat_map(tool_sizes))
    }

    fn take(&mut self, call: bool) -> Option<usize> {
        let cap = self.caps.get(self.next).copied().unwrap_or(Some(if call {
            OLDER_CALL_CAP
        } else {
            OLDER_RESULT_CAP
        }));
        self.next += 1;
        cap
    }
}

fn floor_boundary(text: &str, mut at: usize) -> usize {
    at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn ceil_boundary(text: &str, mut at: usize) -> usize {
    at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at += 1;
    }
    at
}

/// The start of `text`, at most `cap` bytes, with a note of what was cut.
fn clip_head(text: &str, cap: usize) -> String {
    if text.len() <= cap {
        return text.to_owned();
    }
    let end = floor_boundary(text, cap);
    format!(
        "{}\n[… {} more bytes not copied]",
        &text[..end],
        text.len() - end
    )
}

/// The start and the end of `text`, together at most `cap` bytes.
fn clip_middle(text: &str, cap: usize) -> String {
    if text.len() <= cap {
        return text.to_owned();
    }
    let head = floor_boundary(text, cap * 2 / 3);
    let tail = ceil_boundary(text, text.len() - (cap - head));
    format!(
        "{}\n[… {} bytes not copied …]\n{}",
        &text[..head],
        tail - head,
        &text[tail..]
    )
}

#[derive(Debug)]
enum Pending {
    Text(String),
    Image {
        mime: String,
        data: String,
    },
    /// Calls too old for the tool budget: name and count, in order.
    Omitted(Vec<(String, usize)>),
}

fn omit(list: &mut Vec<(String, usize)>, name: &str, count: usize) {
    match list.iter_mut().find(|(seen, _)| seen == name) {
        Some((_, n)) => *n += count,
        None => list.push((name.to_owned(), count)),
    }
}

#[derive(Debug)]
struct Draft {
    user: bool,
    at: DateTime<Utc>,
    parts: Vec<Pending>,
}

impl Draft {
    fn push(&mut self, part: Pending) {
        match (self.parts.last_mut(), part) {
            (Some(Pending::Omitted(list)), Pending::Omitted(more)) => {
                for (name, count) in more {
                    omit(list, &name, count);
                }
            }
            (_, part) => self.parts.push(part),
        }
    }

    fn finish(self) -> SeedMessage {
        let parts = self
            .parts
            .into_iter()
            .map(|part| match part {
                Pending::Text(text) => SeedPart::Text(text),
                Pending::Image { mime, data } => SeedPart::Image { mime, data },
                Pending::Omitted(list) => SeedPart::Text(format!(
                    "[Historical tool calls, details not copied: {}]",
                    list.iter()
                        .map(|(name, count)| if *count == 1 {
                            name.clone()
                        } else {
                            format!("{name} ×{count}")
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                )),
            })
            .collect();
        SeedMessage {
            user: self.user,
            at: self.at,
            parts,
        }
    }
}

/// Archived turns in, seed messages out. Consecutive turns of one role become
/// one message, the history opens with a prompt and closes with a reply, and
/// tool text follows the [`ToolPlan`]. Turns are pulled one at a time; only
/// the current run of one role is held.
pub(super) struct SeedStream<I> {
    turns: I,
    plan: ToolPlan,
    draft: Option<Draft>,
    ready: VecDeque<SeedMessage>,
    started: bool,
    done: bool,
}

impl<I> SeedStream<I> {
    pub fn new(turns: I, plan: ToolPlan) -> Self {
        Self {
            turns,
            plan,
            draft: None,
            ready: VecDeque::new(),
            started: false,
            done: false,
        }
    }

    fn render(&mut self, turn: &MessageTurn) -> Option<Draft> {
        let mut draft = Draft {
            user: matches!(turn.role, TurnRole::User),
            at: turn.timestamp,
            parts: Vec::new(),
        };
        for item in items(turn) {
            match item {
                Item::Text(text) => draft.push(Pending::Text(text.to_owned())),
                Item::Image(mime, data) => draft.push(Pending::Image {
                    mime: mime.to_owned(),
                    data: data.to_owned(),
                }),
                Item::Call(name, input) => match self.plan.take(true) {
                    Some(_) if input.is_empty() => {
                        draft.push(Pending::Text(format!("[Historical tool call: {name}]")));
                    }
                    Some(cap) => draft.push(Pending::Text(format!(
                        "[Historical tool call: {name}]\n{}",
                        clip_head(input, cap)
                    ))),
                    None => draft.push(Pending::Omitted(vec![(name.to_owned(), 1)])),
                },
                Item::Output(label, text) => {
                    // An output past the budget is covered by its call's entry
                    // in the omitted list.
                    if let Some(cap) = self.plan.take(false) {
                        draft.push(Pending::Text(format!(
                            "[{label}]\n{}",
                            clip_middle(text, cap)
                        )));
                    }
                }
            }
        }
        (!draft.parts.is_empty()).then_some(draft)
    }

    fn accept(&mut self, next: Draft) {
        if !self.started {
            self.started = true;
            if !next.user {
                self.ready.push_back(SeedMessage::stub(true, next.at));
            }
        }
        match &mut self.draft {
            Some(draft) if draft.user == next.user => {
                for part in next.parts {
                    draft.push(part);
                }
            }
            _ => {
                if let Some(previous) = self.draft.replace(next) {
                    self.ready.push_back(previous.finish());
                }
            }
        }
    }
}

impl<I, T> Iterator for SeedStream<I>
where
    I: Iterator<Item = Result<T, NativeForkError>>,
    T: Deref<Target = MessageTurn>,
{
    type Item = Result<SeedMessage, NativeForkError>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(message) = self.ready.pop_front() {
                return Some(Ok(message));
            }
            if self.done {
                return None;
            }
            match self.turns.next() {
                Some(Err(err)) => {
                    self.done = true;
                    return Some(Err(err));
                }
                Some(Ok(turn)) => {
                    if let Some(draft) = self.render(&turn) {
                        self.accept(draft);
                    }
                }
                None => {
                    self.done = true;
                    if let Some(last) = self.draft.take() {
                        let (user, at) = (last.user, last.at);
                        self.ready.push_back(last.finish());
                        if user {
                            self.ready.push_back(SeedMessage::stub(false, at));
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn call(id: &str, input: &str) -> ContentBlock {
        ContentBlock::ToolUse {
            tool_use_id: Some(id.into()),
            tool_name: "exec_command".into(),
            input_preview: Some(input.into()),
            status: None,
            meta: None,
        }
    }

    fn output(id: &str, text: &str) -> ContentBlock {
        ContentBlock::ToolResult {
            tool_use_id: Some(id.into()),
            output_preview: Some(text.into()),
            is_error: false,
            agent_stats: None,
            images: Vec::new(),
            exit_code: None,
        }
    }

    fn seed(turns: &[MessageTurn]) -> Vec<SeedMessage> {
        SeedStream::new(turns.iter().map(Ok), ToolPlan::for_turns(turns))
            .collect::<Result<_, _>>()
            .unwrap()
    }

    #[test]
    fn runs_of_one_role_become_one_message_that_alternates() {
        let turns = vec![
            turn(TurnRole::Assistant, vec![text("opening reply")]),
            turn(TurnRole::User, vec![text("first")]),
            turn(TurnRole::User, vec![text("second")]),
            turn(
                TurnRole::Assistant,
                vec![call("a", "ls"), output("a", "file")],
            ),
            turn(TurnRole::Assistant, vec![text("done")]),
            turn(TurnRole::System, vec![text("system note")]),
            turn(TurnRole::User, vec![text("last")]),
        ];
        let messages = seed(&turns);
        let roles: Vec<_> = messages.iter().map(|m| m.user).collect();
        assert_eq!(roles, [true, false, true, false, true, false]);
        assert_eq!(messages[0].text(), STUB_PROMPT);
        assert_eq!(messages[2].text(), "first\n\nsecond");
        assert_eq!(
            messages[3].text(),
            "[Historical tool call: exec_command]\nls\n\n[Historical tool result]\nfile\n\ndone"
        );
        assert_eq!(messages[5].text(), STUB_REPLY);
        assert!(!messages.iter().any(|m| m.text().contains("system note")));
    }

    #[test]
    fn old_tool_text_is_shortened_and_then_listed_by_name() {
        let big = "x".repeat(40 * 1024);
        let mut turns = vec![turn(TurnRole::User, vec![text("go")])];
        for n in 0..400 {
            let id = format!("c{n}");
            turns.push(turn(
                TurnRole::Assistant,
                vec![call(&id, &format!("run {n} {big}")), output(&id, &big)],
            ));
        }
        turns.push(turn(TurnRole::Assistant, vec![text("final answer")]));
        let messages = seed(&turns);
        assert_eq!(messages.len(), 2);
        let reply = messages[1].text();
        assert!(
            reply.len() < TOOL_TEXT_BUDGET + 64 * 1024,
            "{}",
            reply.len()
        );
        assert!(reply.starts_with("[Historical tool calls, details not copied: exec_command ×"));
        assert!(reply.contains("run 399 "));
        assert!(reply.contains("bytes not copied …]"));
        assert!(reply.ends_with("final answer"));
        // The newest call keeps the larger cap, an older kept one the smaller.
        let newest = reply.rfind("run 399").unwrap();
        assert!(reply[newest..].len() > RECENT_CALL_CAP);
    }

    #[test]
    fn clipping_respects_character_boundaries() {
        let text = "语".repeat(1000);
        let head = clip_head(&text, 100);
        assert!(head.starts_with(&"语".repeat(33)));
        let middle = clip_middle(&text, 100);
        assert!(middle.contains("bytes not copied"));
        assert!(middle.ends_with('语'));
    }

    #[test]
    fn compaction_markers_and_reasoning_stay_out() {
        let compaction = ContentBlock::ToolUse {
            tool_use_id: Some("k".into()),
            tool_name: "context_compaction".into(),
            input_preview: None,
            status: None,
            meta: Some(serde_json::json!({"contextCompaction": {"version": 1}})),
        };
        let turns = vec![
            turn(TurnRole::User, vec![text("q")]),
            turn(
                TurnRole::Assistant,
                vec![
                    compaction,
                    output("k", "summary text"),
                    ContentBlock::Thinking {
                        text: "private".into(),
                    },
                    text("answer"),
                ],
            ),
        ];
        let messages = seed(&turns);
        assert_eq!(messages[1].text(), "answer");
    }
}
