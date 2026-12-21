import { useCallback } from "react"
import { useTranslations } from "next-intl"
import { toast } from "sonner"

import { useTaskContext } from "@/contexts/task-context"
import { getFolderConversation, getFolderConversationTurns } from "@/lib/api"
import {
  exportAsHtml,
  exportAsImage,
  exportAsMarkdown,
  ExportTooLongError,
} from "@/lib/export-conversation"
import { isWindowedDetail } from "@/lib/turn-window"
import { useExportLabels } from "@/lib/use-export-labels"
import { getRuntimeSession } from "@/stores/conversation-runtime-store"

/**
 * Export a conversation — as Markdown, HTML or an image — from its loaded
 * transcript (the whole of it: a tail window is fetched in full first).
 * Each reports its outcome as a toast, the image also as a task. Shared by
 * the conversation panel's context menu and the phone's conversation menu.
 */
export function useConversationExport(conversationId: number | null) {
  const t = useTranslations("Folder.conversation")
  const { addTask, updateTask } = useTaskContext()
  const exportLabels = useExportLabels()

  const getExportData = useCallback(async () => {
    if (!conversationId) return null
    const session = getRuntimeSession(conversationId)
    if (!session?.detail) return null
    let detail = session.detail
    // The loaded detail may be a tail WINDOW (paginated loading); an export
    // must cover the whole transcript, so fetch the legacy full response on
    // demand. The window is full when it starts at offset 0.
    if (isWindowedDetail(detail) && detail.turns_offset > 0) {
      const id = session.dbConversationId ?? conversationId
      detail = await getFolderConversation(id)
      // Indexed histories may keep the response small even without a window.
      // Export covers the older pages too. Require the same prefix on each
      // read so a concurrent rewrite cannot silently create a partial export.
      if (isWindowedDetail(detail) && detail.turns_offset > 0) {
        const pages = [detail.turns]
        let before = detail.turns_offset
        let prefix = detail.prefix_hash
        while (before > 0) {
          const page = await getFolderConversationTurns(id, before, 250)
          if (
            page.turns_offset >= before ||
            page.turns.length !== before - page.turns_offset ||
            page.prefix_hash_before_index !== prefix
          ) {
            throw new Error("Conversation changed while exporting")
          }
          pages.push(page.turns)
          before = page.turns_offset
          prefix = page.prefix_hash
        }
        detail = { ...detail, turns: pages.reverse().flat() }
      }
    }
    return {
      summary: detail.summary,
      turns: detail.turns,
      sessionStats: detail.session_stats,
      labels: exportLabels,
    }
  }, [conversationId, exportLabels])

  const exportMarkdown = useCallback(async () => {
    try {
      const data = await getExportData()
      if (!data) return
      const result = await exportAsMarkdown(data)
      if (result === "saved") toast.success(t("exportSuccess"))
      // "cancelled": user dismissed the Save dialog — stay silent,
      // matching the downloadImage / workspace-download conventions.
    } catch (err) {
      toast.error(t("exportFailed"))
      console.error("[ConversationDetailPanel] export markdown:", err)
    }
  }, [getExportData, t])

  const exportHtml = useCallback(async () => {
    try {
      const data = await getExportData()
      if (!data) return
      const result = await exportAsHtml(data)
      if (result === "saved") toast.success(t("exportSuccess"))
    } catch (err) {
      toast.error(t("exportFailed"))
      console.error("[ConversationDetailPanel] export html:", err)
    }
  }, [getExportData, t])

  const exportImage = useCallback(async () => {
    const taskId = `export-image-${Date.now()}`
    addTask(taskId, t("exportImage"))
    updateTask(taskId, { status: "running" })
    try {
      const data = await getExportData()
      if (!data) {
        updateTask(taskId, { status: "completed" })
        return
      }
      const result = await exportAsImage(data)
      updateTask(taskId, { status: "completed" })
      if (result === "saved") toast.success(t("exportSuccess"))
    } catch (err) {
      updateTask(taskId, { status: "failed" })
      if (err instanceof ExportTooLongError) {
        toast.error(t("exportImageTooLong"))
      } else {
        toast.error(t("exportFailed"))
      }
      console.error("[ConversationDetailPanel] export image:", err)
    }
  }, [getExportData, t, addTask, updateTask])

  return { exportMarkdown, exportHtml, exportImage }
}
