"use client"

import { useCallback, useEffect, useRef } from "react"
import type {
  MouseEvent as ReactMouseEvent,
  PointerEvent as ReactPointerEvent,
} from "react"
import { useDragControls } from "motion/react"

interface UseLongPressDragOptions {
  enabled: boolean
  onStart: () => void
  onEnd: () => void
  /** Called when a touch/pen long-press finishes on release without moving
   *  beyond `scrollThresholdPx` — lets a tab open its context menu on a
   *  stationary hold while still dragging when the finger slides (keh4l). */
  onLongPressRelease?: (point: { x: number; y: number }) => void
  longPressMs?: number
  scrollThresholdPx?: number
  dragSettleMs?: number
  onDragSettle?: () => void
}

export function useLongPressDrag({
  enabled,
  onStart,
  onEnd,
  onLongPressRelease,
  longPressMs = 500,
  scrollThresholdPx = 10,
  dragSettleMs = 200,
  onDragSettle,
}: UseLongPressDragOptions) {
  const dragControls = useDragControls()
  const longPressTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  const dragSettleTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null)
  const touchStartRef = useRef<{ x: number; y: number } | null>(null)
  const longPressActiveRef = useRef(false)
  const movedAfterLongPressRef = useRef(false)
  const isDraggingRef = useRef(false)
  const removeNativeTouchMoveGuardRef = useRef<(() => void) | null>(null)
  const onLongPressReleaseRef = useRef(onLongPressRelease)
  useEffect(() => {
    onLongPressReleaseRef.current = onLongPressRelease
  }, [onLongPressRelease])
  // Every pointerdown opens a new interaction; suppressedInteractionRef pins
  // which interaction's synthetic click should be swallowed. Advancing the id
  // on every pointer kind (including mouse on hybrid devices) keeps stale
  // touch suppression from bleeding into a follow-up mouse click, and rescues
  // iOS Safari (which omits the click after long-press) without a timer.
  const interactionIdRef = useRef(0)
  const suppressedInteractionRef = useRef<number | null>(null)

  const clearLongPressTimer = useCallback(() => {
    if (!longPressTimerRef.current) return
    clearTimeout(longPressTimerRef.current)
    longPressTimerRef.current = null
  }, [])

  const clearDragSettleTimer = useCallback(() => {
    if (!dragSettleTimerRef.current) return
    clearTimeout(dragSettleTimerRef.current)
    dragSettleTimerRef.current = null
  }, [])

  const stopNativeTouchMoveGuard = useCallback(() => {
    removeNativeTouchMoveGuardRef.current?.()
    removeNativeTouchMoveGuardRef.current = null
  }, [])

  const releaseGesture = useCallback(
    (cancelled = false) => {
      clearLongPressTimer()
      const start = touchStartRef.current
      touchStartRef.current = null
      stopNativeTouchMoveGuard()
      if (longPressActiveRef.current) {
        longPressActiveRef.current = false
        const moved = movedAfterLongPressRef.current
        movedAfterLongPressRef.current = false
        onEnd()
        if (!cancelled && !moved && start) {
          onLongPressReleaseRef.current?.(start)
        }
      } else {
        movedAfterLongPressRef.current = false
      }
    },
    [clearLongPressTimer, onEnd, stopNativeTouchMoveGuard]
  )

  const startNativeTouchMoveGuard = useCallback(() => {
    if (removeNativeTouchMoveGuardRef.current) return

    const noteDisplacement = (clientX: number, clientY: number) => {
      const start = touchStartRef.current
      if (!start) return false
      const movedX = Math.abs(clientX - start.x)
      const movedY = Math.abs(clientY - start.y)
      return movedX > scrollThresholdPx || movedY > scrollThresholdPx
    }

    const preventScrollDuringLongPressDrag = (event: TouchEvent) => {
      const touch = event.touches[0]
      if (longPressActiveRef.current) {
        if (touch && noteDisplacement(touch.clientX, touch.clientY)) {
          movedAfterLongPressRef.current = true
        }
        if (event.cancelable) event.preventDefault()
        return
      }

      if (!touchStartRef.current || !touch || !longPressTimerRef.current) return

      if (noteDisplacement(touch.clientX, touch.clientY)) {
        clearLongPressTimer()
        touchStartRef.current = null
        stopNativeTouchMoveGuard()
        return
      }

      if (event.cancelable) event.preventDefault()
    }
    const trackWindowPointerMove = (event: PointerEvent) => {
      if (event.pointerType === "mouse") return
      if (
        longPressActiveRef.current &&
        noteDisplacement(event.clientX, event.clientY)
      ) {
        movedAfterLongPressRef.current = true
      }
    }
    const releaseOnNativeTouchEnd = () => releaseGesture(false)
    const releaseOnNativeTouchCancel = () => releaseGesture(true)
    const releaseOnWindowPointerUp = (event: PointerEvent) => {
      if (event.pointerType === "mouse") return
      if (
        longPressActiveRef.current &&
        noteDisplacement(event.clientX, event.clientY)
      ) {
        movedAfterLongPressRef.current = true
      }
      releaseGesture(false)
    }
    const releaseOnWindowPointerCancel = (event: PointerEvent) => {
      if (event.pointerType === "mouse") return
      releaseGesture(true)
    }

    window.addEventListener("touchmove", preventScrollDuringLongPressDrag, {
      capture: true,
      passive: false,
    })
    window.addEventListener("touchend", releaseOnNativeTouchEnd, {
      capture: true,
    })
    window.addEventListener("touchcancel", releaseOnNativeTouchCancel, {
      capture: true,
    })
    window.addEventListener("pointermove", trackWindowPointerMove, {
      capture: true,
    })
    window.addEventListener("pointerup", releaseOnWindowPointerUp, {
      capture: true,
    })
    window.addEventListener("pointercancel", releaseOnWindowPointerCancel, {
      capture: true,
    })
    removeNativeTouchMoveGuardRef.current = () => {
      window.removeEventListener(
        "touchmove",
        preventScrollDuringLongPressDrag,
        true
      )
      window.removeEventListener("touchend", releaseOnNativeTouchEnd, true)
      window.removeEventListener(
        "touchcancel",
        releaseOnNativeTouchCancel,
        true
      )
      window.removeEventListener("pointermove", trackWindowPointerMove, true)
      window.removeEventListener("pointerup", releaseOnWindowPointerUp, true)
      window.removeEventListener(
        "pointercancel",
        releaseOnWindowPointerCancel,
        true
      )
    }
  }, [
    clearLongPressTimer,
    releaseGesture,
    scrollThresholdPx,
    stopNativeTouchMoveGuard,
  ])

  useEffect(
    () => () => {
      clearLongPressTimer()
      clearDragSettleTimer()
      stopNativeTouchMoveGuard()
    },
    [clearDragSettleTimer, clearLongPressTimer, stopNativeTouchMoveGuard]
  )

  const onPointerDown = useCallback(
    (event: ReactPointerEvent<HTMLElement>) => {
      if (!enabled) return
      const interactionId = ++interactionIdRef.current
      if (event.pointerType === "mouse") return

      clearLongPressTimer()
      startNativeTouchMoveGuard()
      longPressActiveRef.current = false
      movedAfterLongPressRef.current = false
      touchStartRef.current = { x: event.clientX, y: event.clientY }

      longPressTimerRef.current = setTimeout(() => {
        longPressTimerRef.current = null
        longPressActiveRef.current = true
        suppressedInteractionRef.current = interactionId
        onStart()
        dragControls.start(event.nativeEvent)
      }, longPressMs)
    },
    [
      clearLongPressTimer,
      dragControls,
      enabled,
      longPressMs,
      onStart,
      startNativeTouchMoveGuard,
    ]
  )

  const onPointerMove = useCallback(
    (event: ReactPointerEvent<HTMLElement>) => {
      if (!enabled || event.pointerType === "mouse") return

      const start = touchStartRef.current
      if (longPressActiveRef.current) {
        if (start) {
          const movedX = Math.abs(event.clientX - start.x)
          const movedY = Math.abs(event.clientY - start.y)
          if (movedX > scrollThresholdPx || movedY > scrollThresholdPx) {
            movedAfterLongPressRef.current = true
          }
        }
        event.preventDefault()
        return
      }

      if (!start) return

      const movedX = Math.abs(event.clientX - start.x)
      const movedY = Math.abs(event.clientY - start.y)
      if (movedX > scrollThresholdPx || movedY > scrollThresholdPx) {
        clearLongPressTimer()
        stopNativeTouchMoveGuard()
      }
    },
    [clearLongPressTimer, enabled, scrollThresholdPx, stopNativeTouchMoveGuard]
  )

  const handlePointerUp = useCallback(
    () => releaseGesture(false),
    [releaseGesture]
  )
  const handlePointerCancel = useCallback(
    () => releaseGesture(true),
    [releaseGesture]
  )

  const onDragStart = useCallback(() => {
    isDraggingRef.current = true
    clearDragSettleTimer()
  }, [clearDragSettleTimer])

  const onDragEnd = useCallback(() => {
    releaseGesture(false)
    // The synthetic click after a drag fires almost immediately on
    // descendants; the settle delay keeps isDragging true long enough that
    // onClickCapture also swallows the post-drag click (e.g. close button).
    clearDragSettleTimer()
    dragSettleTimerRef.current = setTimeout(() => {
      dragSettleTimerRef.current = null
      isDraggingRef.current = false
      onDragSettle?.()
    }, dragSettleMs)
  }, [clearDragSettleTimer, dragSettleMs, onDragSettle, releaseGesture])

  // Capture-phase so suppression covers every interactive descendant (close
  // button, future actions, Radix context menu trigger) without each caller
  // having to opt in, and so a child's stopPropagation cannot route around
  // it. Wired to click, dblclick, and contextmenu because preventDefault on
  // click does not reliably cancel a follow-up dblclick across browsers, and
  // iOS Safari fires contextmenu on native long-press which would otherwise
  // open the Radix menu over an in-progress sort. Two suppression sources:
  // - the event belongs to a long-press interaction (matched by id), or
  // - a drag is active or still settling.
  const suppressInteractionEvent = useCallback(
    (event: ReactMouseEvent<HTMLElement>) => {
      const fromLongPress =
        suppressedInteractionRef.current === interactionIdRef.current
      if (!fromLongPress && !isDraggingRef.current) return
      if (fromLongPress) suppressedInteractionRef.current = null
      event.stopPropagation()
      event.preventDefault()
    },
    []
  )

  const suppressContextMenuEvent = useCallback(
    (event: ReactMouseEvent<HTMLElement>) => {
      // Allow a synthetic contextmenu dispatched by `onLongPressRelease` once
      // a stationary hold releases; still block native browser long-press
      // menus while a sort or drag is underway — without consuming the
      // interaction's click-suppression token, because mobile browsers often
      // fire the native contextmenu while the finger is still down before the
      // post-release synthetic click arrives.
      if (!event.nativeEvent.isTrusted) return
      const fromLongPress =
        suppressedInteractionRef.current === interactionIdRef.current
      if (!fromLongPress && !isDraggingRef.current) return
      event.stopPropagation()
      event.preventDefault()
    },
    []
  )

  return {
    dragControls,
    gestureHandlers: {
      onPointerDown,
      onPointerMove,
      onPointerUp: handlePointerUp,
      onPointerCancel: handlePointerCancel,
      onClickCapture: suppressInteractionEvent,
      onDoubleClickCapture: suppressInteractionEvent,
      onContextMenuCapture: suppressContextMenuEvent,
      onDragStart,
      onDragEnd,
    },
  }
}
