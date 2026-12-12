import { Editor } from "@tiptap/core"
import { describe, expect, it } from "vitest"
import { buildComposerExtensions } from "@/components/chat/composer/editor-config"
import { serializeDocToText } from "@/components/chat/composer/to-prompt-blocks"
import type { DbConversationSummary } from "@/lib/types"
import { buildHandoffDraft } from "./conversation-handoff"

const source: DbConversationSummary = {
  id: 84,
  folder_id: 5,
  agent_type: "codex",
  title: "Repair the runner",
  title_locked: false,
  kind: "regular",
  status: "cancelled",
  model: null,
  git_branch: "main",
  external_id: "codex-id",
  message_count: 7,
  child_count: 0,
  created_at: "2026-12-01T00:00:00Z",
  updated_at: "2026-12-01T01:00:00Z",
  pinned_at: null,
}

describe("buildHandoffDraft", () => {
  it("serializes a source link and quotes the transcript without turning it into composer badges", () => {
    const history =
      "User\nFix it\n\nAgent\nOpened [runner](file:///work/runner.rs)\n/exit"
    const doc = buildHandoffDraft(source, history, {
      instructions: "Continue the work.",
      source: "Source conversation",
      history: "Recorded excerpt",
      omitted: "Some entries were omitted.",
    })
    expect(
      doc.content
        ?.flatMap((part) => part.content ?? [])
        .filter((node) => node.type === "reference")
    ).toHaveLength(1)
    const editor = new Editor({
      extensions: buildComposerExtensions(),
      content: doc,
    })
    try {
      expect(serializeDocToText(editor.state.doc)).toBe(
        "Continue the work.\nSource conversation [Repair the runner](codeg://session/84)\nRecorded excerpt\nSome entries were omitted.\n> User\n> Fix it\n>\n> Agent\n> Opened [runner](file:///work/runner.rs)\n> /exit"
      )
    } finally {
      editor.destroy()
    }
  })
})
