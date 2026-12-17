"use client"

import { GitFork } from "lucide-react"
import { useTranslations } from "next-intl"
import { AgentIcon } from "@/components/agent-icon"
import {
  ContextMenuItem,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
} from "@/components/ui/context-menu"
import { useAcpAgents } from "@/hooks/use-acp-agents"
import { getAgentLabel } from "@/lib/custom-agents"
import type { AgentType } from "@/lib/types"

// The backend writes these agents' native session formats.
const NATIVE_FORK_AGENTS = new Set<AgentType>([
  "codex",
  "claude_code",
  "antigravity",
  "kiro",
  "cursor",
  "grok",
])

export function ContinueWithAgentMenu({
  sourceAgent,
  onPick,
}: {
  sourceAgent: AgentType
  onPick: (agent: AgentType) => void
}) {
  const t = useTranslations("Folder.continueConversation")
  // Mounted within the menu content so closed, virtualized rows do not add
  // their own subscriptions to the agent catalog.
  const { agents, fresh } = useAcpAgents()
  const targets = fresh
    ? agents.filter(
        (agent) =>
          agent.agent_type !== sourceAgent &&
          NATIVE_FORK_AGENTS.has(agent.agent_type) &&
          agent.available &&
          agent.enabled &&
          agent.installed_version != null
      )
    : []
  return (
    <ContextMenuSub>
      <ContextMenuSubTrigger>
        <GitFork className="size-4" />
        {t("menu")}
      </ContextMenuSubTrigger>
      <ContextMenuSubContent className="max-h-(--radix-context-menu-content-available-height) overflow-y-auto">
        {targets.length === 0 && (
          <ContextMenuItem disabled>
            {t(fresh ? "noAgents" : "loadingAgents")}
          </ContextMenuItem>
        )}
        {targets.map(({ agent_type: agent }) => (
          <ContextMenuItem key={agent} onSelect={() => onPick(agent)}>
            <span aria-hidden="true">
              <AgentIcon agentType={agent} className="size-4" />
            </span>
            {getAgentLabel(agent)}
          </ContextMenuItem>
        ))}
      </ContextMenuSubContent>
    </ContextMenuSub>
  )
}
