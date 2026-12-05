"use client"

import { useCallback } from "react"
import { MoreHorizontal } from "lucide-react"
import { useTranslations } from "next-intl"
import { cn } from "@/lib/utils"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import type { TabItem as TabItemData } from "@/contexts/tab-context"
import type { SplitDirection } from "@/lib/tab-group-layout"
import { STRIP_ICON_BTN } from "./strip-icon-button"
import type { TabMoveTarget } from "./tab-item"

interface TabActionsMenuProps {
  tab: TabItemData
  isTileMode: boolean
  isSplit: boolean
  canSplitMove: boolean
  canMoveToGroup: boolean
  moveTargets: TabMoveTarget[]
  onClose: (tabId: string) => void
  onCloseOthers: (tabId: string) => void
  onCloseAll: () => void
  onToggleTile: () => void
  onSplit: (tabId: string, direction: SplitDirection, move: boolean) => void
  onMoveToGroup: (tabId: string, targetGroupId: string) => void
  onToggleSplitOrientation: () => void
  onUnsplit: () => void
  onUnsplitAll: () => void
}

/**
 * Coarse-pointer (tablet) trigger for the conversation tab menu (keh4l build).
 *
 * Wide-screen tablets render the desktop tab strip, where split / tile / close
 * actions normally live only behind right-click. This puts the exact same menu
 * one tap away beside the new-conversation button for the group's active tab.
 */
export function TabActionsMenu({
  tab,
  isTileMode,
  isSplit,
  canSplitMove,
  canMoveToGroup,
  moveTargets,
  onClose,
  onCloseOthers,
  onCloseAll,
  onToggleTile,
  onSplit,
  onMoveToGroup,
  onToggleSplitOrientation,
  onUnsplit,
  onUnsplitAll,
}: TabActionsMenuProps) {
  const t = useTranslations("Folder.tabs")

  const handleClose = useCallback(() => onClose(tab.id), [onClose, tab.id])
  const handleCloseOthers = useCallback(
    () => onCloseOthers(tab.id),
    [onCloseOthers, tab.id]
  )
  const handleSplitRight = useCallback(
    () => onSplit(tab.id, "right", false),
    [onSplit, tab.id]
  )
  const handleSplitDown = useCallback(
    () => onSplit(tab.id, "down", false),
    [onSplit, tab.id]
  )
  const handleSplitMoveRight = useCallback(
    () => onSplit(tab.id, "right", true),
    [onSplit, tab.id]
  )
  const handleSplitMoveDown = useCallback(
    () => onSplit(tab.id, "down", true),
    [onSplit, tab.id]
  )
  const handleMoveToOpposite = useCallback(() => {
    const target = moveTargets[0]
    if (target) onMoveToGroup(tab.id, target.groupId)
  }, [moveTargets, onMoveToGroup, tab.id])

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          data-slot="tab-actions-menu-trigger"
          className={cn(STRIP_ICON_BTN, "mr-0.5")}
          aria-label={t("tabActions")}
          title={t("tabActions")}
        >
          <MoreHorizontal className="h-3.5 w-3.5" aria-hidden />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="min-w-36">
        <DropdownMenuItem onSelect={handleClose}>{t("close")}</DropdownMenuItem>
        <DropdownMenuItem onSelect={handleCloseOthers}>
          {t("closeOthers")}
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem onSelect={handleSplitRight}>
          {t("splitRight")}
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={handleSplitDown}>
          {t("splitDown")}
        </DropdownMenuItem>
        <DropdownMenuItem
          disabled={!canSplitMove}
          onSelect={handleSplitMoveRight}
        >
          {t("splitAndMoveRight")}
        </DropdownMenuItem>
        <DropdownMenuItem
          disabled={!canSplitMove}
          onSelect={handleSplitMoveDown}
        >
          {t("splitAndMoveDown")}
        </DropdownMenuItem>
        {isSplit && (
          <>
            {canMoveToGroup &&
              (moveTargets.length === 1 ? (
                <DropdownMenuItem onSelect={handleMoveToOpposite}>
                  {t("moveToOppositeGroup")}
                </DropdownMenuItem>
              ) : (
                <DropdownMenuSub>
                  <DropdownMenuSubTrigger>
                    {t("moveToGroup")}
                  </DropdownMenuSubTrigger>
                  <DropdownMenuSubContent>
                    {moveTargets.map((target) => (
                      <DropdownMenuItem
                        key={target.groupId}
                        onSelect={() => onMoveToGroup(tab.id, target.groupId)}
                      >
                        <span className="shrink-0">
                          {t("groupLabel", { index: target.index })}
                        </span>
                        {target.title && (
                          <span className="max-w-40 truncate text-muted-foreground">
                            {target.title}
                          </span>
                        )}
                      </DropdownMenuItem>
                    ))}
                  </DropdownMenuSubContent>
                </DropdownMenuSub>
              ))}
            <DropdownMenuItem onSelect={onToggleSplitOrientation}>
              {t("changeSplitterOrientation")}
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={onUnsplit}>
              {t("unsplit")}
            </DropdownMenuItem>
            {moveTargets.length >= 2 && (
              <DropdownMenuItem onSelect={onUnsplitAll}>
                {t("unsplitAll")}
              </DropdownMenuItem>
            )}
          </>
        )}
        <DropdownMenuSeparator />
        <DropdownMenuItem onSelect={onToggleTile}>
          {isTileMode ? t("untileDisplay") : t("tileDisplay")}
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem onSelect={onCloseAll}>
          {t("closeAll")}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
