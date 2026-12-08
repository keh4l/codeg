//! Display adapters for agy's numbered reads and file-edit results.

use std::fmt::Write as _;
use std::time::Duration;

use prost::Message as _;
use similar::{ChangeTag, TextDiff};

use super::{strip_tool_timing_header, ProtoAny, TOOL_OUTPUT_CAP};

/// The file card agy's native tool maps to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileTool {
    Read,
    Write,
    Edit,
}

impl FileTool {
    pub fn is_mutation(self) -> bool {
        self != Self::Read
    }
}

pub fn file_tool_kind(name: &str) -> Option<FileTool> {
    Some(match name {
        "read_file" | "view_file" | "client_view_file" => FileTool::Read,
        "write_file" | "write_to_file" | "client_create_file" | "client_edit_file" => {
            FileTool::Write
        }
        "edit_file" => FileTool::Edit,
        _ => return None,
    })
}

/// `read_file` sends `Showing lines 2-4 of 5\n2: ...`. The framing and
/// consecutive numbers distinguish this from arbitrary file content or errors.
pub fn strip_numbered_read(text: &str) -> Option<String> {
    let mut lines = strip_tool_timing_header(text).lines();
    let range = lines.next()?.strip_prefix("Showing lines ")?;
    let ((start, end), total) = range
        .split_once(" of ")
        .and_then(|(range, total)| Some((range.split_once('-')?, total.parse::<u64>().ok()?)))?;
    let start = start.parse::<u64>().ok()?;
    let end = end.parse::<u64>().ok()?;
    if start == 0 || end < start || total < end {
        return None;
    }
    let mut content = Vec::new();
    for (index, line) in lines.enumerate() {
        let (num, body) = line.split_once(':')?;
        let expected = start.checked_add(index as u64)?;
        if expected > end || num.trim().parse::<u64>().ok()? != expected {
            return None;
        }
        content.push(body.strip_prefix(' ').unwrap_or(body));
    }
    if content.is_empty() {
        return None;
    }
    Some(
        serde_json::json!({
            "start_line": start,
            "content": crate::parsers::truncate_str(&content.join("\n"), TOOL_OUTPUT_CAP),
        })
        .to_string(),
    )
}

const FILE_EDIT_TYPE: &str = "exa.cortex.core.tools.FileEdit";
const FILE_EDIT_KIND_OVERWRITE: i32 = 2;
const FILE_EDIT_KIND_EDIT: i32 = 3;
const UNIFIED_DIFF_LINE_INSERT: i32 = 1;
const UNIFIED_DIFF_LINE_DELETE: i32 = 2;
const UNIFIED_DIFF_LINE_UNCHANGED: i32 = 3;

// The subset of agy's protobuf fields needed for displaying the stored patch.
#[derive(Clone, PartialEq, ::prost::Message)]
struct FileEditResult {
    #[prost(int32, tag = "1")]
    kind: i32,
    #[prost(string, tag = "2")]
    path: String,
    #[prost(message, optional, tag = "3")]
    diff: Option<FileEditDiffBlock>,
}

/// `exa.diff_action_pb.DiffBlock`.
#[derive(Clone, PartialEq, ::prost::Message)]
struct FileEditDiffBlock {
    #[prost(int32, tag = "1")]
    start_line: i32,
    #[prost(message, optional, tag = "3")]
    unified_diff: Option<FileEditUnifiedDiff>,
}

#[derive(Clone, PartialEq, ::prost::Message)]
struct FileEditUnifiedDiff {
    #[prost(message, repeated, tag = "3")]
    lines: Vec<FileEditUnifiedDiffLine>,
}

#[derive(Clone, PartialEq, ::prost::Message)]
struct FileEditUnifiedDiffLine {
    #[prost(string, tag = "1")]
    text: String,
    #[prost(int32, tag = "2")]
    line_type: i32,
}

/// A write can report `Created file.` even on overwrite or append. Prefer
/// the typed patch; real creations keep using the write's input body.
pub(super) fn diff_from_trajectory(any: &ProtoAny) -> Option<String> {
    if !any.holds(FILE_EDIT_TYPE) {
        return None;
    }
    let edit = FileEditResult::decode(any.value.as_slice()).ok()?;
    if !matches!(edit.kind, FILE_EDIT_KIND_OVERWRITE | FILE_EDIT_KIND_EDIT) {
        return None;
    }
    let block = edit.diff?;
    let diff = block.unified_diff?;
    let mut lines = diff.lines.as_slice();
    // agy splits the complete texts on '\n', so a shared final empty split
    // segment is not a source line. Do not drop a changed empty line.
    if lines
        .last()
        .is_some_and(|line| line.line_type == UNIFIED_DIFF_LINE_UNCHANGED && line.text.is_empty())
    {
        lines = &lines[..lines.len() - 1];
    }
    let mut ops = Vec::with_capacity(lines.len());
    for line in lines {
        let tag = match line.line_type {
            UNIFIED_DIFF_LINE_INSERT => ChangeTag::Insert,
            UNIFIED_DIFF_LINE_DELETE => ChangeTag::Delete,
            UNIFIED_DIFF_LINE_UNCHANGED => ChangeTag::Equal,
            _ => return None,
        };
        ops.push((tag, line.text.as_str()));
    }
    render_patch(&edit.path, usize::try_from(block.start_line).ok()?, &ops)
}

/// ACP supplies before/after file text (old text is absent on creation).
pub fn diff_live_edit(path: &str, old: &str, new: &str) -> Option<String> {
    if old == new {
        return render_patch(path, 0, &[]);
    }
    let diff = TextDiff::configure()
        .timeout(Duration::from_millis(50))
        .diff_lines(old, new);
    let ops: Vec<_> = diff
        .iter_all_changes()
        .map(|change| (change.tag(), change.value().trim_end_matches(['\r', '\n'])))
        .collect();
    render_patch(path, 0, &ops)
}

const CONTEXT: usize = 3;
const PATCH_CAP: usize = 64_000;

/// Render both sources with the same numbered, compact hunks. Bound the
/// preview on line boundaries and write each header for the lines it keeps.
fn render_patch(path: &str, start: usize, ops: &[(ChangeTag, &str)]) -> Option<String> {
    let mut hunks: Vec<std::ops::Range<usize>> = Vec::new();
    for (i, (tag, _)) in ops.iter().enumerate() {
        if *tag == ChangeTag::Equal {
            continue;
        }
        let range = i.saturating_sub(CONTEXT)..(i + CONTEXT + 1).min(ops.len());
        match hunks.last_mut() {
            Some(last) if range.start <= last.end => last.end = range.end,
            _ => hunks.push(range),
        }
    }
    // Keep a path from accidentally becoming another header line.
    let path = path.replace(['\r', '\n'], "\\n");
    if path.is_empty() || path.len() > PATCH_CAP / 4 {
        return None;
    }
    let mut patch = format!("--- a/{path}\n+++ b/{path}");
    if hunks.is_empty() {
        // The file existed; don't fall back to an all-added Write preview.
        patch.push_str("\n@@ -0,0 +0,0 @@");
        return Some(patch);
    }
    let (mut old, mut new, mut cursor) = (start, start, 0);
    for range in hunks {
        // Only shared context can occur between hunks.
        old += range.start - cursor;
        new += range.start - cursor;
        let mut body = String::new();
        let (mut old_count, mut new_count, mut rendered) = (0, 0, 0);
        for &(tag, text) in &ops[range.clone()] {
            // Reserve enough space for the hunk header and truncation marker.
            if patch.len() + body.len() >= PATCH_CAP - 128 {
                break;
            }
            let max = 8_000.min(PATCH_CAP - 128 - patch.len() - body.len());
            old_count += usize::from(tag != ChangeTag::Insert);
            new_count += usize::from(tag != ChangeTag::Delete);
            let prefix = match tag {
                ChangeTag::Equal => ' ',
                ChangeTag::Insert => '+',
                ChangeTag::Delete => '-',
            };
            body.push('\n');
            body.push(prefix);
            let end = text.floor_char_boundary(max);
            body.push_str(&text[..end]);
            if end < text.len() {
                body.push('…');
            }
            rendered += 1;
        }
        if ops[range.start..range.start + rendered]
            .iter()
            .any(|(tag, _)| *tag != ChangeTag::Equal)
        {
            // Empty sides use the preceding line; non-empty sides are 1-based.
            let old_start = old + usize::from(old_count > 0);
            let new_start = new + usize::from(new_count > 0);
            write!(
                patch,
                "\n@@ -{old_start},{old_count} +{new_start},{new_count} @@{body}"
            )
            .expect("String write");
        }
        cursor = range.end;
        if rendered < range.len() {
            patch.push_str("\n\\ Diff preview truncated");
            break;
        }
        old += old_count;
        new += new_count;
    }
    Some(patch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_diff_preserves_real_positions_between_distant_changes() {
        let old = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n";
        let new = "ONE\n2\n3\n4\n5\n6\n7\n8\n9\nTEN\n";
        let diff = diff_live_edit("/w/n.txt", old, new).unwrap();
        assert!(
            diff.contains("@@ -1,4 +1,4 @@\n-1\n+ONE\n 2\n 3\n 4"),
            "{diff}"
        );
        assert!(
            diff.contains("@@ -7,4 +7,4 @@\n 7\n 8\n 9\n-10\n+TEN"),
            "{diff}"
        );
        assert_eq!(
            diff_live_edit("/w/n.txt", old, old).as_deref(),
            Some("--- a//w/n.txt\n+++ b//w/n.txt\n@@ -0,0 +0,0 @@")
        );
    }

    #[test]
    fn empty_existing_file_and_removal_of_a_blank_line_are_not_creations() {
        assert_eq!(
            diff_live_edit("/w/empty", "", "\n").as_deref(),
            Some("--- a//w/empty\n+++ b//w/empty\n@@ -0,0 +1,1 @@\n+")
        );
        let patch = diff_live_edit("/w/blank", "a\n\n", "a\n").unwrap();
        assert!(patch.ends_with("@@ -1,2 +1,1 @@\n a\n-"), "{patch}");
    }

    #[test]
    fn long_patch_previews_stay_in_budget_and_keep_valid_hunk_counts() {
        let added = format!("{}\n", "文".repeat(4_000)).repeat(20);
        let patch = diff_live_edit("/w/big", "old\n", &added).unwrap();
        assert!(patch.len() <= PATCH_CAP, "{} bytes", patch.len());
        let additions = patch
            .lines()
            .filter(|line| line.starts_with('+') && !line.starts_with("+++"))
            .count();
        assert!(additions > 0 && additions < 20);
        assert!(
            patch.contains(&format!("@@ -1,1 +1,{additions} @@")),
            "bad hunk count"
        );
        assert!(patch.ends_with("\n\\ Diff preview truncated"));
    }
}
