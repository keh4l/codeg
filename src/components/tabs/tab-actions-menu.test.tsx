import { type ReactNode, useState } from "react"
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { NextIntlClientProvider } from "next-intl"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"

import type { TabItem as TabItemData } from "@/contexts/tab-context"
import enMessages from "@/i18n/messages/en.json"

const h = vi.hoisted(() => ({
  isCoarsePointer: true,
  isMobile: false,
  tabs: [] as TabItemData[],
  activeTabId: "conv-1" as string | null,
  groupOf: {} as Record<string, string>,
  groupSelection: { "g-main": "conv-1" } as Record<string, string>,
  tileByGroup: {} as Record<string, boolean>,
  visibleLayout: { type: "group", id: "g-main" } as unknown,
  groupLayout: { type: "group", id: "g-main" } as unknown,
  closeTab: vi.fn(),
  closeOtherTabs: vi.fn(),
  closeAllTabs: vi.fn(),
  toggleGroupTile: vi.fn(),
  splitTab: vi.fn(),
  moveTabToGroup: vi.fn(),
  toggleGroupOrientation: vi.fn(),
  dissolveGroup: vi.fn(),
  unsplitAll: vi.fn(),
  dragControlsStart: vi.fn(),
}))

vi.mock("motion/react", () => {
  const MOTION_ONLY = new Set([
    "as",
    "values",
    "onReorder",
    "axis",
    "drag",
    "dragControls",
    "dragListener",
    "whileDrag",
    "value",
    "onDragStart",
    "onDrag",
    "onDragEnd",
    "onLayoutAnimationComplete",
  ])
  const passthrough = ({
    children,
    ...rest
  }: Record<string, unknown> & { children?: ReactNode }) => (
    <div
      {...Object.fromEntries(
        Object.entries(rest).filter(([key]) => !MOTION_ONLY.has(key))
      )}
    >
      {children}
    </div>
  )
  return {
    Reorder: { Group: passthrough, Item: passthrough },
    useDragControls: () => ({ start: h.dragControlsStart }),
  }
})

vi.mock("@/contexts/workspace-context", () => ({
  useWorkspaceView: () => ({
    mode: "conversation" as const,
    activePane: "conversation" as const,
    filesMaximized: false,
    conversationMaximized: false,
  }),
  useWorkspaceActions: () => ({
    toggleConversationMaximized: vi.fn(),
  }),
}))
vi.mock("@/hooks/use-mobile", () => ({ useIsMobile: () => h.isMobile }))
vi.mock("@/hooks/use-is-coarse-pointer", () => ({
  useIsCoarsePointer: () => h.isCoarsePointer,
}))
vi.mock("@/hooks/use-conversation-attention", () => ({
  useAwaitingAnswer: () => null,
}))
vi.mock("@/hooks/use-translated-title", () => ({
  useConversationTitleLocked: () => false,
  useTranslatedTitle: (title: string) => title,
}))
vi.mock("@/contexts/active-folder-context", () => ({
  useActiveFolder: () => ({ activeFolder: null }),
}))
vi.mock("@/contexts/workbench-route-context", () => ({
  useWorkbenchRoute: () => ({ openConversations: vi.fn() }),
}))
vi.mock("@/stores/app-workspace-store", () => ({
  useAppWorkspaceStore: <T,>(
    selector: (s: { allFolders: never[]; branches: Map<number, string> }) => T
  ) => selector({ allFolders: [], branches: new Map() }),
}))
vi.mock("@/stores/tab-store", () => ({
  groupOfTab: (_groups: unknown, _layout: unknown, tabId: string) =>
    h.groupOf[tabId] ?? "g-main",
  useVisibleConversationTabs: () => h.tabs,
  useVisibleConversationLayout: () => h.visibleLayout,
}))
vi.mock("@/contexts/tab-context", () => ({
  useTabActions: () => ({
    switchTab: vi.fn(),
    closeTab: h.closeTab,
    closeOtherTabs: h.closeOtherTabs,
    closeAllTabs: h.closeAllTabs,
    pinTab: vi.fn(),
    toggleGroupTile: h.toggleGroupTile,
    splitTab: h.splitTab,
    moveTabToGroup: h.moveTabToGroup,
    toggleGroupOrientation: h.toggleGroupOrientation,
    dissolveGroup: h.dissolveGroup,
    unsplitAll: h.unsplitAll,
    reorderTabs: vi.fn(),
    reorderGroupTabs: vi.fn(),
    updateTabDrag: vi.fn(),
    endTabDrag: vi.fn(),
    openNewConversationTab: vi.fn(),
    openChatModeTab: vi.fn(),
  }),
  useTabStore: <T,>(selector: (s: Record<string, unknown>) => T) =>
    selector({
      activeTabId: h.activeTabId,
      groupOf: h.groupOf,
      groupLayout: h.groupLayout,
      groupSelection: h.groupSelection,
      tileByGroup: h.tileByGroup,
      tabDrag: null,
      tabs: h.tabs,
    }),
}))

import { TabBar } from "./tab-bar"
import { TabItem } from "./tab-item"
import { useLongPressDrag } from "@/hooks/use-long-press-drag"

function makeTab(overrides: Partial<TabItemData> = {}): TabItemData {
  return {
    id: "conv-1",
    kind: "conversation",
    folderId: 1,
    conversationId: 101,
    agentType: "claude_code",
    title: "Refactor parser",
    isPinned: true,
    ...overrides,
  }
}

function renderBar(props: Parameters<typeof TabBar>[0] = {}) {
  return render(
    <NextIntlClientProvider locale="en" messages={enMessages}>
      <TabBar {...props} />
    </NextIntlClientProvider>
  )
}

beforeEach(() => {
  vi.clearAllMocks()
  h.isCoarsePointer = true
  h.isMobile = false
  h.tabs = [
    makeTab({ id: "conv-1", conversationId: 101, title: "First" }),
    makeTab({ id: "conv-2", conversationId: 102, title: "Second" }),
  ]
  h.activeTabId = "conv-1"
  h.groupOf = {}
  h.groupSelection = { "g-main": "conv-1" }
  h.tileByGroup = {}
  h.visibleLayout = { type: "group", id: "g-main" }
  h.groupLayout = { type: "group", id: "g-main" }
})

afterEach(() => {
  vi.useRealTimers()
  cleanup()
})

describe("TabBar — tablet tab actions menu (keh4l build)", () => {
  it("hides the tab actions button on fine pointers (desktop)", () => {
    h.isCoarsePointer = false
    renderBar()
    expect(screen.queryByRole("button", { name: "Tab actions" })).toBeNull()
  })

  it("opens the active tab menu on coarse pointers and drives tile and split actions", async () => {
    const user = userEvent.setup()
    renderBar()

    const trigger = screen.getByRole("button", { name: "Tab actions" })
    await user.click(trigger)

    expect(
      await screen.findByRole("menuitem", { name: "Tile Display" })
    ).toBeInTheDocument()
    expect(
      screen.getByRole("menuitem", { name: "Split and Move Right" })
    ).not.toHaveAttribute("data-disabled")

    await user.click(screen.getByRole("menuitem", { name: "Tile Display" }))
    expect(h.toggleGroupTile).toHaveBeenCalledWith("g-main")

    // Re-open and split & move the active tab right.
    await user.click(trigger)
    await user.click(
      await screen.findByRole("menuitem", { name: "Split and Move Right" })
    )
    expect(h.splitTab).toHaveBeenCalledWith("conv-1", "right", { move: true })
  })

  it("shows Exit Tile and split-group actions when tiled and split", async () => {
    const user = userEvent.setup()
    h.tileByGroup = { "g-main": true }
    h.groupOf = { "conv-1": "g-main", "conv-2": "g-second" }
    h.groupSelection = { "g-main": "conv-1", "g-second": "conv-2" }
    h.visibleLayout = {
      type: "split",
      id: "s-1",
      orientation: "horizontal",
      ratios: [0.5, 0.5],
      children: [
        { type: "group", id: "g-main" },
        { type: "group", id: "g-second" },
      ],
    }
    renderBar({ groupId: "g-main" })

    await user.click(screen.getByRole("button", { name: "Tab actions" }))
    expect(
      await screen.findByRole("menuitem", { name: "Exit Tile" })
    ).toBeInTheDocument()
    expect(
      screen.getByRole("menuitem", { name: "Move to Opposite Group" })
    ).toBeInTheDocument()
    expect(
      screen.getByRole("menuitem", { name: "Change Splitter Orientation" })
    ).toBeInTheDocument()
    expect(
      screen.getByRole("menuitem", { name: "Unsplit" })
    ).toBeInTheDocument()

    await user.click(
      screen.getByRole("menuitem", { name: "Move to Opposite Group" })
    )
    expect(h.moveTabToGroup).toHaveBeenCalledWith("conv-1", "g-second")
  })

  it("gates split-and-move and move items when the active tab is a draft", async () => {
    const user = userEvent.setup()
    h.tabs = [
      makeTab({ id: "draft-1", conversationId: null, title: "New chat" }),
      makeTab({ id: "conv-2", conversationId: 102, title: "Second" }),
    ]
    h.activeTabId = "draft-1"
    h.groupOf = { "draft-1": "g-main", "conv-2": "g-main" }
    h.groupSelection = { "g-main": "draft-1" }
    h.visibleLayout = {
      type: "split",
      id: "s-1",
      orientation: "horizontal",
      ratios: [0.5, 0.5],
      children: [
        { type: "group", id: "g-main" },
        { type: "group", id: "g-second" },
      ],
    }
    renderBar({ groupId: "g-main" })

    await user.click(screen.getByRole("button", { name: "Tab actions" }))
    expect(
      await screen.findByRole("menuitem", { name: "Split and Move Right" })
    ).toHaveAttribute("data-disabled")
    expect(
      screen.queryByRole("menuitem", { name: "Move to Opposite Group" })
    ).toBeNull()
    expect(
      screen.getByRole("menuitem", { name: "Unsplit" })
    ).toBeInTheDocument()
  })
})

describe("TabItem — touch long-press opens the context menu without dragging (keh4l build)", () => {
  function TouchTabHarness({
    onSwitch = vi.fn(),
    onToggleTile = vi.fn(),
  }: {
    onSwitch?: (id: string) => void
    onToggleTile?: () => void
  }) {
    const [sortingId, setSortingId] = useState<string | null>(null)
    return (
      <NextIntlClientProvider locale="en" messages={enMessages}>
        <TabItem
          tab={makeTab({ id: "conv-2", conversationId: 102, title: "Tab Two" })}
          isActive={false}
          isTileMode={false}
          embedded
          folderName="repo"
          folderBranch="main"
          isSplit={false}
          canSplitMove={true}
          canMoveToGroup={true}
          moveTargets={[]}
          onSwitch={onSwitch}
          onClose={vi.fn()}
          onCloseOthers={vi.fn()}
          onCloseAll={vi.fn()}
          onPin={vi.fn()}
          onToggleTile={onToggleTile}
          onSplit={vi.fn()}
          onMoveToGroup={vi.fn()}
          onToggleSplitOrientation={vi.fn()}
          onUnsplit={vi.fn()}
          onUnsplitAll={vi.fn()}
          isCoarsePointer={true}
          isTouchSorting={sortingId === "conv-2"}
          onTouchSortingStart={setSortingId}
          onTouchSortingEnd={() => setSortingId(null)}
        />
      </NextIntlClientProvider>
    )
  }

  function pointer(type: string, clientX: number, clientY: number) {
    const ev = new MouseEvent(type, {
      bubbles: true,
      cancelable: true,
      clientX,
      clientY,
    })
    Object.defineProperty(ev, "pointerType", { value: "touch" })
    return ev
  }

  it("opens the context menu when a touch hold releases without moving", async () => {
    vi.useFakeTimers()
    const onSwitch = vi.fn()
    const onToggleTile = vi.fn()
    render(<TouchTabHarness onSwitch={onSwitch} onToggleTile={onToggleTile} />)

    const tabEl = screen.getByRole("tab")
    act(() => {
      tabEl.dispatchEvent(pointer("pointerdown", 120, 20))
    })
    act(() => {
      vi.advanceTimersByTime(520)
    })
    expect(h.dragControlsStart).toHaveBeenCalledTimes(1)

    // Release in place without moving -> menu opens, click does not switch tab.
    act(() => {
      window.dispatchEvent(pointer("pointerup", 122, 21))
    })
    act(() => {
      vi.advanceTimersByTime(10)
    })

    expect(
      screen.getByRole("menuitem", { name: "Tile Display" })
    ).toBeInTheDocument()
    fireEvent.click(tabEl)
    expect(onSwitch).not.toHaveBeenCalled()

    vi.useRealTimers()
    await waitFor(() =>
      expect(
        screen.getByRole("menuitem", { name: "Tile Display" })
      ).toBeInTheDocument()
    )
  })

  it("does not open the context menu when the finger moves to drag the tab", () => {
    vi.useFakeTimers()
    render(<TouchTabHarness />)

    const tabEl = screen.getByRole("tab")
    act(() => {
      tabEl.dispatchEvent(pointer("pointerdown", 120, 20))
    })
    act(() => {
      vi.advanceTimersByTime(520)
    })
    act(() => {
      window.dispatchEvent(pointer("pointermove", 180, 20))
      window.dispatchEvent(pointer("pointerup", 180, 20))
    })
    act(() => {
      vi.advanceTimersByTime(20)
    })

    expect(screen.queryByRole("menuitem", { name: "Tile Display" })).toBeNull()
  })

  it("does not open the context menu on pointercancel or a short tap", () => {
    vi.useFakeTimers()
    render(<TouchTabHarness />)

    const tabEl = screen.getByRole("tab")
    // Short tap
    act(() => {
      tabEl.dispatchEvent(pointer("pointerdown", 120, 20))
      vi.advanceTimersByTime(150)
      window.dispatchEvent(pointer("pointerup", 120, 20))
      vi.advanceTimersByTime(20)
    })
    expect(screen.queryByRole("menuitem", { name: "Tile Display" })).toBeNull()

    // Cancelled long-press
    act(() => {
      tabEl.dispatchEvent(pointer("pointerdown", 120, 20))
      vi.advanceTimersByTime(520)
      window.dispatchEvent(pointer("pointercancel", 120, 20))
      vi.advanceTimersByTime(20)
    })
    expect(screen.queryByRole("menuitem", { name: "Tile Display" })).toBeNull()
  })

  it("blocks native contextmenu mid-hold without consuming post-release click suppression", () => {
    vi.useFakeTimers()
    let latestHandlers:
      | ReturnType<typeof useLongPressDrag>["gestureHandlers"]
      | null = null
    function HookHarness() {
      const { gestureHandlers } = useLongPressDrag({
        enabled: true,
        onStart: vi.fn(),
        onEnd: vi.fn(),
        onLongPressRelease: vi.fn(),
      })
      latestHandlers = gestureHandlers
      return null
    }
    render(<HookHarness />)

    act(() => {
      latestHandlers!.onPointerDown({
        pointerType: "touch",
        clientX: 100,
        clientY: 20,
        nativeEvent: new Event("pointerdown"),
      } as never)
      vi.advanceTimersByTime(520)
    })

    // Native browser contextmenu while finger is still down: blocked.
    const nativeMenuStop = vi.fn()
    const nativeMenuPrevent = vi.fn()
    act(() => {
      latestHandlers!.onContextMenuCapture({
        nativeEvent: { isTrusted: true },
        stopPropagation: nativeMenuStop,
        preventDefault: nativeMenuPrevent,
      } as never)
    })
    expect(nativeMenuStop).toHaveBeenCalledTimes(1)
    expect(nativeMenuPrevent).toHaveBeenCalledTimes(1)

    // Synthetic contextmenu dispatched by onLongPressRelease: allowed through.
    const synthMenuStop = vi.fn()
    const synthMenuPrevent = vi.fn()
    act(() => {
      latestHandlers!.onContextMenuCapture({
        nativeEvent: { isTrusted: false },
        stopPropagation: synthMenuStop,
        preventDefault: synthMenuPrevent,
      } as never)
    })
    expect(synthMenuStop).not.toHaveBeenCalled()
    expect(synthMenuPrevent).not.toHaveBeenCalled()

    // Post-release synthetic click: STILL suppressed because native contextmenu
    // did not consume the interaction's click-suppression token.
    const clickStop = vi.fn()
    const clickPrevent = vi.fn()
    act(() => {
      latestHandlers!.onClickCapture({
        stopPropagation: clickStop,
        preventDefault: clickPrevent,
      } as never)
    })
    expect(clickStop).toHaveBeenCalledTimes(1)
    expect(clickPrevent).toHaveBeenCalledTimes(1)
  })
})
