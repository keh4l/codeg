"use client"

import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { useTranslations } from "next-intl"
import { toast } from "sonner"

import {
  clearAddAgentsDialogRequest,
  hasAddAgentsDialogRequest,
  orderWithAdded,
} from "@/lib/my-agents"
import type { AcpAgentInfo, AgentType } from "@/lib/types"

interface UseMyAgentsOptions {
  /** Every agent, in display order. */
  agents: AcpAgentInfo[]
  /** Saves an agent's enable flag the way the page's switch always did. */
  setEnabled: (agentType: AgentType, enabled: boolean) => Promise<void>
  /** Puts these first, in this order; the others follow as they were. */
  setOrder: (order: AgentType[]) => Promise<void>
  runChecks: (agentType: AgentType, fresh?: boolean) => Promise<void>
  select: (agentType: AgentType | null) => void
}

/**
 * "My agents" for the agents settings page (keh4l build). The list shows the
 * listed agents only — `enabled` — and everything else waits in the "Add
 * agents" catalog.
 *
 * Joining and leaving go through the page's own enable save, exactly like its
 * enable switch, so the agent's env is saved with the flag the way it always
 * was.
 */
export function useMyAgents({
  agents,
  setEnabled,
  setOrder,
  runChecks,
  select,
}: UseMyAgentsOptions) {
  const t = useTranslations("MyAgents")
  // The picker's "Add agents…" opens this page in its own window and leaves
  // a request behind for it; the page starts with the catalog open.
  const [addOpen, setAddOpen] = useState(hasAddAgentsDialogRequest)
  useEffect(() => clearAddAgentsDialogRequest(), [])
  // A fresh key per opening, so the catalog never reopens on old picks.
  const [addDialogKey, setAddDialogKey] = useState(0)

  const listedAgents = useMemo(
    () => agents.filter((agent) => agent.enabled),
    [agents]
  )
  const listedTypes = useMemo(
    () => new Set(listedAgents.map((agent) => agent.agent_type)),
    [listedAgents]
  )

  const latest = useRef({ agents, listedTypes, setEnabled, setOrder })
  useEffect(() => {
    latest.current = { agents, listedTypes, setEnabled, setOrder }
  }, [agents, listedTypes, setEnabled, setOrder])

  const openAddDialog = useCallback(() => {
    setAddDialogKey((key) => key + 1)
    setAddOpen(true)
  }, [])

  const reportFailure = useCallback(
    (err: unknown) => {
      toast.error(t("saveFailed"), {
        description: err instanceof Error ? err.message : String(err),
      })
    },
    [t]
  )

  const setListed = useCallback(
    async (agentTypes: readonly AgentType[], enabled: boolean) => {
      for (const agentType of agentTypes) {
        const agent = latest.current.agents.find(
          (entry) => entry.agent_type === agentType
        )
        if (!agent || agent.enabled === enabled) continue
        await latest.current.setEnabled(agentType, enabled)
      }
    },
    []
  )

  const add = useCallback(
    async (agentTypes: AgentType[]) => {
      if (agentTypes.length === 0) return
      const {
        agents: all,
        listedTypes: listed,
        setOrder: reorder,
      } = latest.current
      const ordered = orderWithAdded(all, listed, agentTypes)
      try {
        await setListed(agentTypes, true)
      } catch (err) {
        reportFailure(err)
        throw err
      }
      await reorder(ordered.map((agent) => agent.agent_type))
      select(agentTypes[0])
      for (const agentType of agentTypes) {
        runChecks(agentType).catch(() => {})
      }
      toast.success(t("added", { count: agentTypes.length }), {
        action: {
          label: t("undo"),
          onClick: () => {
            setListed(agentTypes, false).catch(reportFailure)
          },
        },
      })
    },
    [reportFailure, runChecks, select, setListed, t]
  )

  /** Called after the page's enable switch saved, to offer the way back. */
  const onToggled = useCallback(
    (agent: AcpAgentInfo, enabled: boolean) => {
      if (enabled) return
      toast.success(t("removed", { name: agent.name }), {
        action: {
          label: t("undo"),
          onClick: () => {
            setListed([agent.agent_type], true).catch(reportFailure)
          },
        },
      })
    },
    [reportFailure, setListed, t]
  )

  const keepInstalled = useCallback(
    async (missing: AcpAgentInfo[]) => {
      const agentTypes = missing.map((agent) => agent.agent_type)
      try {
        await setListed(agentTypes, false)
      } catch (err) {
        reportFailure(err)
        return false
      }
      toast.success(t("hint.kept", { count: agentTypes.length }), {
        action: {
          label: t("undo"),
          onClick: () => {
            setListed(agentTypes, true).catch(reportFailure)
          },
        },
      })
      return true
    },
    [reportFailure, setListed, t]
  )

  return {
    listedAgents,
    listedTypes,
    addOpen,
    setAddOpen,
    addDialogKey,
    openAddDialog,
    add,
    onToggled,
    keepInstalled,
  }
}
