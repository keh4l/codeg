import type { JSONContent } from "@tiptap/core"
import { textToInlineContent } from "@/components/chat/composer/plain-text-content"
import { sessionToSuggestion } from "@/components/chat/composer/suggestion/adapters"
import type { DbConversationSummary } from "@/lib/types"

interface HandoffDraftCopy {
  instructions: string
  source: string
  history: string
  omitted?: string
}

/** Seed the editor with literal history and one deliberate session reference. */
export function buildHandoffDraft(
  source: DbConversationSummary,
  transcript: string,
  copy: HandoffDraftCopy
): JSONContent {
  const reference = sessionToSuggestion(source).reference
  const quoted = transcript
    .split(/\r?\n/)
    .map((line) => (line ? `> ${line}` : ">"))
    .join("\n")
  const history = [copy.history, copy.omitted, quoted]
    .filter(Boolean)
    .join("\n")
  return {
    type: "doc",
    content: [
      {
        type: "paragraph",
        content: textToInlineContent(copy.instructions),
      },
      {
        type: "paragraph",
        content: [
          ...textToInlineContent(`${copy.source} `),
          { type: "reference", attrs: reference },
        ],
      },
      {
        type: "paragraph",
        content: textToInlineContent(history),
      },
    ],
  }
}
