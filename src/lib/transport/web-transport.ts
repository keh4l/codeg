import { BINARY_ARGS_HEADER, WS_READY_CHANNEL } from "./constants"
import type { AttachTransportHost } from "./web-event-stream"
import { WebEventStream } from "./web-event-stream"
import type { AppCommandError } from "../types"
import {
  AUTH_TOKEN_REJECTED_DETAIL,
  type CallOptions,
  type EventStream,
  type Transport,
  type UnsubscribeFn,
} from "./types"
import { buildCodegWebSocketProtocols, CODEG_WS_PROTOCOL_V2 } from "./ws-auth"
import { supportsCompressedFrames, WsFrameDecoder } from "./ws-frame-decoder"
import { parseJsonOrThrow } from "../json-parse-error"
import { CallBatcher } from "./call-batcher"
import {
  dropPrimedCalls,
  primedValue,
  takePrimedCall,
} from "../boot/boot-prefetch"
import { connectRelayShell, isRelayEmbedded } from "../relay/embedded"
import { reopenNativeRoute, subscribeNativeEvents } from "../native-shell"
import { isNativeShell } from "./detect"
import { startUpHold, startUpSettled } from "./start-up-lane"
import { shellHttp, shellHttpLink, wantsShellHttp } from "../relay/shell-http"
import { ShellWebSocket } from "../relay/shell-websocket"
import {
  codegAuthHeaders,
  getCodegToken,
  hasCodegCredentials,
  pendingDeviceTokenExchange,
  probeProxyAuthentication,
  unauthorizedSource,
  type UnauthorizedSource,
} from "./web-auth"

// 60s covers the worst-case ACP probe path: some agents (Gemini in
// particular) burn 8–10s on the Initialize handshake before session/new
// can even start. The backend probe timeout in `ConnectionManager::
// probe_agent_options` is 60s, so the transport-level cap must be at
// least that high — otherwise the UI aborts with "Request timed out"
// while the backend is still holding a live probe process.
const WEB_CALL_TIMEOUT_MS = 60_000
// Every call says how long it is allowed. The relay Shell's service worker
// waits that long (plus a margin) for the Host's answer instead of its own
// 60 s default, so a long call is ended by this transport's timeout and not
// cut off underneath it. Other servers ignore the header; the Host's relay
// bridge passes `x-codeg-*` headers through.
export const CALL_TIMEOUT_HEADER = "x-codeg-timeout-ms"
// Upper bound on how long `subscribe()` will wait for the server `__ready__`
// frame. Generous enough to cover slow local servers and remote round-trips
// (typical: <100ms local, <1s WAN), but bounded so an older server (no
// `__ready__` support), a hung backend task, or a buffering proxy can't
// permanently lock the UI. On timeout we proceed without confirmation — the
// pre-fix race window reopens, but the UI stays responsive.
const READY_TIMEOUT_MS = 5_000
// Exponential backoff bounds, in milliseconds: 1s → 2s → 4s → … capped at
// 32s. Cap matches the Rust-side WS_BACKOFF_MAX_SECS. We never stop retrying:
// a dropped WS is treated as a transient connectivity problem (server
// restart, network blip, laptop sleep), surfaced via the reconnect dialog,
// not as a reason to discard the token and bounce to /login.
const WS_BACKOFF_INITIAL_MS = 1_000
const WS_BACKOFF_MAX_MS = 32_000
// While somebody is looking at the page the link is back soon after the
// server is: a probe is one small request.
const WS_BACKOFF_WATCHED_MAX_MS = 8_000
// Upper bound on the `/api/health` probe that classifies a dropped WS. The
// browser's native WebSocket can't read the HTTP status of a rejected
// handshake (onclose only reports code 1006), so we can't tell "token
// rejected" from "server unreachable" off the socket alone. An authenticated
// probe disambiguates: 200 = token valid + server up (reconnect),
// 401 = token rejected (session expired), network error / timeout = server
// unreachable (keep retrying). Bounded so a SYN black-hole (dead server still
// completing the TCP handshake) can't hang the "Reconnect now" button.
const HEALTH_PROBE_TIMEOUT_MS = 8_000
// Periodic application-level WebSocket heartbeat. The server's `ws.rs` replies
// to `{"action":"ping"}` with `{"type":"pong"}`; any inbound message counts as
// the answer. Fork: a ping every 5 s, and the socket is given up only after
// 15 s with nothing at all inbound. The old 20 s / 5 s pair tore down healthy
// sockets on a slow lossy link — a pong behind one retransmission, or behind
// a large frame, took longer than 5 s — and each teardown meant a snapshot
// re-sent over that same link. Frequent pings keep the detection time about
// the same (about 15–20 s in steady state; wake checks below are faster).
const WS_PING_INTERVAL_MS = 5_000
const WS_PONG_TIMEOUT_MS = 15_000
// Fork: losing a socket that was up goes straight back after 125–250 ms of
// jitter, without a health probe first (the server was just there; the
// probe's round trip is pure delay on a far link). Later attempts back off
// with jitter and probe, which is what tells a 401 from "unreachable".
const WS_FIRST_RETRY_MIN_MS = 125
const WS_FIRST_RETRY_JITTER_MS = 125
// The backoff ladder starts over only once a socket has stayed up this long,
// so a link that keeps dropping right after connecting backs off.
const WS_STABLE_RESET_MS = 30_000
// A socket that has not opened by now is given up and retried (a browser can
// otherwise wait on a black-holed connect for a minute or more).
const WS_OPEN_TIMEOUT_MS = 10_000
// Wake check (tab visible again, page restored, back online): ping, and if
// nothing comes back within `WAKE_PONG_WAIT_MS`, ask `/api/health` (bounded by
// `WAKE_HEALTH_TIMEOUT_MS`). A reachable server with a socket silent for at
// least `WAKE_SILENCE_MS` means the socket is half-open: replace it at once
// instead of waiting out the 15 s rule.
const WAKE_PONG_WAIT_MS = 500
const WAKE_HEALTH_TIMEOUT_MS = 3_000
const WAKE_SILENCE_MS = 3_000
// The app's loopback proxy says why it could not pass a request on to the
// computer (`codeg-mobile-core`'s `proxy/forward.rs`), on a 502 of its own.
const NATIVE_ERROR_HEADER = "x-codeg-native-error"
// And that the request never left the phone. Without it the computer may
// have done what it was asked, only its answer was lost.
const NATIVE_UNSENT_HEADER = "x-codeg-native-unsent"
// Of those, the ones trying again does not help: the computer no longer
// takes this phone.
const NATIVE_REFUSALS: ReadonlySet<string> = new Set([
  "revoked",
  "unauthorized",
])
// An attempt this young is left alone by what asks for a new one by itself
// (several such signs come at once when an app is brought back).
const FRESH_ATTEMPT_MS = 1_500
// `WebSocket.OPEN`, without reaching for the global: the socket may be one the
// relay Shell carries, and the value is fixed by the standard.
const WS_OPEN = 1

/**
 * The part of a WebSocket this transport uses. A browser `WebSocket` is one;
 * so is the relay Shell's `ShellWebSocket`, which stands in for it when the
 * app runs inside the Shell.
 */
export interface TransportWebSocket {
  readonly readyState: number
  /** The subprotocol the server selected (fork: `codeg-events.v2`). */
  readonly protocol: string
  /** Fork: v2 frames arrive as binary, read as ArrayBuffers. */
  binaryType: BinaryType
  onopen: ((event: Event) => void) | null
  onmessage: ((event: MessageEvent) => void) | null
  onclose: ((event: CloseEvent) => void) | null
  onerror: ((event: Event) => void) | null
  send(data: string | ArrayBuffer): void
  close(code?: number, reason?: string): void
}

export type WebSocketFactory = (
  url: string,
  protocols: string[]
) => TransportWebSocket

/** A browser WebSocket, or the Shell's inside a relay Shell. */
export const defaultWebSocketFactory: WebSocketFactory = (url, protocols) =>
  isRelayEmbedded()
    ? new ShellWebSocket(url, protocols)
    : new WebSocket(url, protocols)

// Connection health of the web transport, surfaced to React via
// `subscribeConnection`/`getConnectionSnapshot` so a single global dialog can
// reflect it. Distinct from the per-ACP-agent `ConnectionStatus` — this is
// the browser↔server transport link, not an agent session.
// "proxyUnauthorized" is a 401 that did not come from Codeg: the session of a
// proxy in front of it expired while the Codeg token is still good.
export type WebConnState =
  | "connected"
  | "reconnecting"
  | "unauthorized"
  | "proxyUnauthorized"

/** What there is to say about the link, for what shows it. */
export interface WebLink {
  state: WebConnState
  /** The link has been ready since the page loaded: what is on screen came
   *  over it. False on a page that started from what it had kept. */
  everReady: boolean
  /** The first socket is being opened. */
  opening: boolean
  /** An attempt is under way right now (rather than waited for). */
  trying: boolean
  /** Why the last attempt failed, where the mobile app said
   *  (`host_offline`, `unreachable`, `revoked`…). */
  reason: string | null
}

export const INITIAL_WEB_LINK: WebLink = Object.freeze({
  state: "connected",
  everReady: false,
  opening: false,
  trying: false,
  reason: null,
})

interface WebEvent {
  channel: string
  payload: unknown
}

// Fork: a call's retries (`CallOptions.retry`) wait this long before each
// try, and carry its key in this header (`web/idempotency.rs`).
const RETRY_DELAYS_MS = [500, 1_500]
export const IDEMPOTENCY_KEY_HEADER = "X-Codeg-Idempotency-Key"

/** Whether a call failed before the server could answer it — the network
 *  (`fetch` rejects with a TypeError), the call's time limit, or a gateway in
 *  front of the server — so sending it again can help. */
function isRetryableFailure(err: unknown): boolean {
  if (err instanceof TypeError) return true
  if (err instanceof Error) return err.message === "Request timed out"
  if (err && typeof err === "object") {
    const { code, message } = err as { code?: unknown; message?: unknown }
    return (
      code === "network_error" &&
      typeof message === "string" &&
      /^HTTP 50[234]$/.test(message)
    )
  }
  return false
}

const getToken = getCodegToken

export class WebTransport implements Transport {
  private ws: TransportWebSocket | null = null
  private readonly createWebSocket: WebSocketFactory
  private handlers = new Map<string, Set<(payload: unknown) => void>>()
  private baseUrl: string
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null
  private wsFailCount = 0
  private readyPromise!: Promise<void>
  private readyResolve!: () => void
  // Tracks whether `__ready__` has ever arrived on this transport instance.
  // The first arrival is the initial connect; subsequent arrivals are
  // reconnects (after `onclose` reset the promise). Reconnect callbacks
  // run only on subsequent arrivals so consumers can refresh state that
  // may have desynced during the disconnect window.
  private hasReadiedOnce = false
  private reconnectCallbacks = new Set<() => void>()
  private readyCallbacks = new Set<() => void>()
  // Latched in `destroy()`. The async `onclose` fired by `ws.close()` inside
  // `destroy()`/`teardownWs()` would otherwise flip the state machine to
  // "reconnecting" and schedule a fresh backoff on a transport the caller
  // already let go of. Guard `onclose` (and the probe/backoff helpers) to
  // short-circuit once destroyed.
  private destroyed = false
  // Attach-protocol plumbing. The EventStream is created lazily on first
  // call to `eventStream()`; it lives for the entire transport lifetime and
  // re-attaches its subscriptions on every WS-ready transition.
  private wsOpen = false
  private wsReadyCallbacks = new Set<() => void>()
  private eventStreamInstance: WebEventStream | null = null
  // Connection-health state machine. Starts "connected" so SSR/first paint
  // never flashes the dialog; the first real transition comes from `onclose`
  // (→ reconnecting) or a 401 (→ unauthorized). `connListeners` are React
  // `useSyncExternalStore` subscribers notified on every state change.
  private link: WebLink = INITIAL_WEB_LINK
  private connListeners = new Set<() => void>()
  // When the attempt under way began (`Date.now()`).
  private attemptAt = 0
  // The next attempt first asks the mobile app to look for the computer
  // again (its tunnel may be a dead one, its route may no longer be there).
  private lookAgain = false
  // The first attempts failed: what was asked meanwhile may have been lost.
  private startFailed = false
  // Those waiting for the first `__ready__` (see `call`).
  private firstReadyWaiters = new Set<() => void>()
  // Invalidates an in-flight probe whose result must be ignored because the
  // machine moved on while it was awaiting (a definitive 401 → unauthorized,
  // or teardown). `probeEpoch` is captured when a probe starts and re-checked
  // after every await; `probeController` lets us abort the fetch outright so
  // a late 200 can't reopen the socket behind the session-expired dialog.
  private probeEpoch = 0
  private probeController: AbortController | null = null
  // Asking the server whether a proxy in front of it admits this browser
  // without a token (see `discoverProxyAuth`): the request in flight, the retry
  // while the server cannot be reached, how many tries that took, and whether
  // the server already said no.
  private proxyDiscovery: Promise<void> | null = null
  private proxyDiscoveryTimer: ReturnType<typeof setTimeout> | null = null
  private proxyDiscoveryAttempts = 0
  private proxyDiscoveryRefused = false
  // Periodic application-level ping/pong timers for half-open WS detection.
  private pingIntervalTimer: ReturnType<typeof setInterval> | null = null
  private pongTimeoutTimer: ReturnType<typeof setTimeout> | null = null
  // Fork: socket liveness and reconnect ladder (see the constants above).
  private lastInboundAt = 0
  private socketReadied = false
  private stableTimer: ReturnType<typeof setTimeout> | null = null
  private openTimer: ReturnType<typeof setTimeout> | null = null
  private wakeTimer: ReturnType<typeof setTimeout> | null = null
  // Whether the server selected protocol v2 for the current socket.
  private protocolV2 = false
  // Turns v2 binary messages back into frames, in arrival order.
  private frameDecoder = new WsFrameDecoder(
    (text) => this.handleFrameText(text),
    (error) => this.handleDecodeError(error)
  )

  // Fork: quick reads made together go out as one request
  // (`call-batcher.ts`, `POST /api/batch`).
  private readonly batcher = new CallBatcher({
    sendBatch: (calls) => this.sendBatch(calls),
    callDirect: (command, args) => this.callDirect(command, args),
    onUnauthorized: (challenge) =>
      this.markUnauthorized(unauthorizedSource(challenge)),
    isHidden: () =>
      typeof document !== "undefined" && document.visibilityState === "hidden",
  })
  // Inside the relay Shell: whether this transport listens for the Shell's
  // "tunnel ready" (asked once, again after a failed handshake), and how to
  // stop listening.
  private shellTunnelListening = false
  private shellTunnelOff: (() => void) | null = null
  // Inside the Codeg mobile app: how to stop listening to its events.
  private nativeEventsOff: (() => void) | null = null

  constructor(
    baseUrl: string,
    createWebSocket: WebSocketFactory = defaultWebSocketFactory
  ) {
    this.baseUrl = baseUrl
    this.createWebSocket = createWebSocket
    this.resetReady()
  }

  private resetReady() {
    this.readyPromise = new Promise<void>((resolve) => {
      this.readyResolve = resolve
    })
  }

  // Bounded wait on `readyPromise`. If `__ready__` does not arrive within
  // `READY_TIMEOUT_MS`, log a warning and fall through — degrades to the
  // pre-handshake behavior instead of hanging the UI forever.
  //
  // Public so callers (e.g. `acp_connect` in the ACP context) can gate
  // HTTP commands on WS readiness, not just the initial `subscribe()`.
  // The `subscribe()`-only gate covers the initial-connect race but
  // leaves a window where `acp_connect` fired during a mid-session
  // reconnect would still race the broadcaster's `receiver_count == 0`
  // guard. Awaiting this directly before such HTTP calls closes that gap.
  async waitForReady(): Promise<void> {
    // The socket opens only once a device token exchange settles
    // (`connectWs`), which can take longer than the bound itself: the clock
    // starts after it.
    const exchange = pendingDeviceTokenExchange()
    if (exchange) await exchange
    let timeoutId: ReturnType<typeof setTimeout> | undefined
    const timeoutPromise = new Promise<"timeout">((resolve) => {
      timeoutId = setTimeout(() => resolve("timeout"), READY_TIMEOUT_MS)
    })
    const result = await Promise.race([
      this.readyPromise.then(() => "ready" as const),
      timeoutPromise,
    ])
    if (timeoutId !== undefined) clearTimeout(timeoutId)
    if (result === "timeout") {
      console.warn(
        `[WebTransport] WS __ready__ frame did not arrive within ${READY_TIMEOUT_MS}ms; ` +
          "proceeding without server-side subscribe confirmation (initial-connect race may reopen)."
      )
    }
  }

  async call<T>(
    command: string,
    args?: Record<string, unknown>,
    options?: CallOptions
  ): Promise<T> {
    try {
      // Fork: the workspace's first reads may already be on their way, asked
      // for by the page's head script (`boot-prefetch.ts`).
      if (!options) {
        const primed = takePrimedCall(command, args)
        if (primed) {
          const answer = primedValue(await primed)
          if (answer) return answer.value as T
        }
      }
      // While the phone UI starts, what its list needs goes first.
      const hold = startUpHold(command)
      if (hold) await hold
      // Fork: a quick read with no options of its own may share a request.
      if (!options && this.batcher.accepts(command)) {
        return (await this.batcher.call(command, args)) as T
      }
      return await this.callDirect<T>(command, args, options)
    } finally {
      startUpSettled(command)
    }
  }

  /** Fork: `POST /api/batch`, with a call's headers and time limit. */
  private async sendBatch(
    calls: { cmd: string; args: Record<string, unknown> }[]
  ): Promise<Response> {
    const controller = new AbortController()
    const timeout = window.setTimeout(
      () => controller.abort(),
      WEB_CALL_TIMEOUT_MS
    )
    try {
      return await fetch(`${this.baseUrl}/api/batch`, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          ...codegAuthHeaders(getToken()),
        },
        body: JSON.stringify({ calls }),
        signal: controller.signal,
      })
    } catch (err) {
      if (err instanceof DOMException && err.name === "AbortError") {
        throw new Error("Request timed out")
      }
      throw err
    } finally {
      window.clearTimeout(timeout)
    }
  }

  /** Fork: one call, sent again on a network failure while `options.retry`
   *  allows (`CallOptions.retry`). */
  private async callDirect<T>(
    command: string,
    args?: Record<string, unknown>,
    options?: CallOptions
  ): Promise<T> {
    const retry = options?.retry
    for (let attempt = 0; ; attempt++) {
      try {
        return await this.callOnce<T>(command, args, options)
      } catch (err) {
        const again =
          retry != null &&
          !options?.signal?.aborted &&
          attempt < retry.attempts &&
          isRetryableFailure(err) &&
          retry.stillWanted?.() !== false
        if (!again) throw err
        await new Promise((resolve) =>
          setTimeout(resolve, RETRY_DELAYS_MS[attempt] ?? RETRY_DELAYS_MS[1])
        )
        if (retry.stillWanted?.() === false) throw err
      }
    }
  }

  callBinary<T>(
    command: string,
    args: Record<string, unknown>,
    body: Uint8Array,
    options?: CallOptions
  ): Promise<T> {
    return this.exchange(command, args, body, options)
  }

  private async callOnce<T>(
    command: string,
    args?: Record<string, unknown>,
    options?: CallOptions
  ): Promise<T> {
    return this.exchange(command, args, undefined, options)
  }

  /** One call. `binary`: the body, with the arguments in a header; without
   *  it the arguments are the (JSON) body. */
  private async exchange<T>(
    command: string,
    args: Record<string, unknown> | undefined,
    binary: Uint8Array | undefined,
    options: CallOptions | undefined
  ): Promise<T> {
    // Cancelled before it was sent: nothing is sent.
    const cancel = options?.signal
    if (cancel?.aborted) {
      throw cancel.reason ?? new DOMException("Aborted", "AbortError")
    }
    // A token typed to confirm this one call, else the browser's own.
    const override = options?.authToken
    // While the phone UI starts, what its list needs goes first.
    const hold = startUpHold(command)
    if (hold) await hold
    let res: Response
    try {
      res = await this.request(command, args, binary, options)
    } finally {
      startUpSettled(command)
    }
    const refusal =
      res.status === 502 ? res.headers.get(NATIVE_ERROR_HEADER) : null
    if (refusal !== null && NATIVE_REFUSALS.has(refusal)) {
      this.markUnauthorized("codeg", refusal)
      throw new Error("Unauthorized")
    }
    if (res.status === 401 && override !== undefined) {
      // The typed token was refused, not this browser's sign-in: say so to
      // the caller and leave the session alone.
      const error: AppCommandError = {
        code: "authentication_failed",
        message: "The access token was not accepted",
        detail: AUTH_TOKEN_REJECTED_DETAIL,
      }
      throw error
    }
    if (res.status === 401) {
      // Definitive auth failure. Surface the unified unauthorized dialog
      // rather than an abrupt redirect — a hard `location.href` here would
      // fight a reconnect dialog that may already be on screen. The user
      // re-authenticates from the dialog's "Go to login" action, or reloads
      // when the 401 came from a proxy in front of Codeg.
      this.markUnauthorized(
        unauthorizedSource(res.headers.get("www-authenticate"))
      )
      throw new Error("Unauthorized")
    }
    if (!res.ok) {
      const error = await res.json().catch(() => ({
        code: "network_error",
        message: `HTTP ${res.status}`,
      }))
      throw error
    }
    // Read the body as text and parse it here rather than calling
    // `res.json()`. Identical on the happy path, but a truncated or malformed
    // body otherwise throws a bare engine message — `Unterminated string in
    // JSON at position 80865` — that names neither the endpoint nor anything
    // else a user could report. Exactly that error was reported against the
    // Agents settings page (#736) and could not be traced to a source.
    const text = await res.text()
    return parseJsonOrThrow<T>(text, `API ${command}`)
  }

  /**
   * Sends a call. A page of the mobile app can be up before its computer is
   * reached (the app keeps the page): what it asks as it starts waits for
   * the link then, instead of failing and leaving the page half loaded.
   * Only until the first `__ready__`, and only for a request the app says
   * it did not send: one that may have got to the computer is not repeated.
   */
  private async request(
    command: string,
    args: Record<string, unknown> | undefined,
    binary: Uint8Array | undefined,
    options: CallOptions | undefined
  ): Promise<Response> {
    for (;;) {
      const early = isNativeShell() && !this.link.everReady && !this.destroyed
      const res = await this.send(command, args, binary, options)
      const unsent =
        res.status === 502 && res.headers.get(NATIVE_UNSENT_HEADER) !== null
      if (!early || !unsent) return res
      const reason = res.headers.get(NATIVE_ERROR_HEADER)
      if (reason !== null && NATIVE_REFUSALS.has(reason)) return res
      await this.firstReady(options?.signal)
    }
  }

  /** Resolves with the first `__ready__` (at once when it was), or when the
   *  transport is let go of; rejects when `signal` is aborted. */
  private firstReady(signal: AbortSignal | undefined): Promise<void> {
    if (this.link.everReady || this.destroyed) return Promise.resolve()
    if (!this.ws && !this.reconnectTimer && !this.probeController) {
      this.connectWs()
    }
    return new Promise((resolve, reject) => {
      const done = () => {
        this.firstReadyWaiters.delete(done)
        signal?.removeEventListener("abort", onAbort)
        resolve()
      }
      const onAbort = () => {
        this.firstReadyWaiters.delete(done)
        reject(signal?.reason ?? new DOMException("Aborted", "AbortError"))
      }
      this.firstReadyWaiters.add(done)
      signal?.addEventListener("abort", onAbort, { once: true })
    })
  }

  private async send(
    command: string,
    args: Record<string, unknown> | undefined,
    binary: Uint8Array | undefined,
    options: CallOptions | undefined
  ): Promise<Response> {
    const cancel = options?.signal
    // Cancelled while it waited its turn.
    if (cancel?.aborted) {
      throw cancel.reason ?? new DOMException("Aborted", "AbortError")
    }
    const token = options?.authToken ?? getToken()
    const controller = new AbortController()
    // Per-call override beats the transport-wide default. Used for
    // commands whose backend handler has its own long deadline that
    // would otherwise race with `WEB_CALL_TIMEOUT_MS` and surface
    // "Request timed out" before the backend can return a structured
    // error. See `describeAgentOptions` in `lib/api.ts`.
    const effectiveTimeoutMs = options?.timeoutMs ?? WEB_CALL_TIMEOUT_MS
    const timeout = window.setTimeout(
      () => controller.abort(),
      effectiveTimeoutMs
    )
    // The caller's cancel aborts the same request.
    const onCancel = () => controller.abort()
    cancel?.addEventListener("abort", onCancel, { once: true })
    const headers: Record<string, string> = {
      "Content-Type": binary ? "application/octet-stream" : "application/json",
      ...codegAuthHeaders(token),
      [CALL_TIMEOUT_HEADER]: String(effectiveTimeoutMs),
      ...(options?.idempotencyKey
        ? { [IDEMPOTENCY_KEY_HEADER]: options.idempotencyKey }
        : {}),
    }
    const json = JSON.stringify(args ?? {})
    if (binary) headers[BINARY_ARGS_HEADER] = encodeURIComponent(json)
    try {
      // Inside the relay Shell a call that may outlast what a browser lets
      // its service worker hold goes over the Shell's port, if the Shell
      // can carry it (`shell-http.ts`; JSON only).
      const shell =
        !binary && wantsShellHttp(effectiveTimeoutMs)
          ? await shellHttpLink()
          : null
      return shell
        ? await shellHttp(shell, {
            method: "POST",
            path: `/api/${command}`,
            headers: Object.entries(headers),
            body: json,
            signal: controller.signal,
          })
        : await fetch(`${this.baseUrl}/api/${command}`, {
            method: "POST",
            headers,
            body: binary ? (binary as BodyInit) : json,
            signal: controller.signal,
          })
    } catch (err) {
      if (err instanceof DOMException && err.name === "AbortError") {
        if (cancel?.aborted) {
          throw cancel.reason ?? new DOMException("Aborted", "AbortError")
        }
        throw new Error("Request timed out")
      }
      throw err
    } finally {
      window.clearTimeout(timeout)
      cancel?.removeEventListener("abort", onCancel)
    }
  }

  async subscribe<T>(
    event: string,
    handler: (payload: T) => void
  ): Promise<UnsubscribeFn> {
    if (!this.handlers.has(event)) {
      this.handlers.set(event, new Set())
    }
    const wrappedHandler = handler as (payload: unknown) => void
    this.handlers.get(event)!.add(wrappedHandler)

    // If WS is not connected but we now have credentials, connect. With none,
    // ask the server whether a proxy in front of it admits this browser.
    if (!this.ws) {
      if (hasCodegCredentials()) this.connectWs()
      else await this.discoverProxyAuth()
    }

    // Gate on the server-side broadcaster receiver actually being subscribed.
    // The backend WS handler sends a `__ready__` frame after subscribing, so
    // any event emitted past this await is guaranteed to reach a receiver.
    // Without this, events fired before the server-side subscribe (e.g. the
    // ACP `Connected` event after a fast Initialize) are silently dropped
    // because the broadcaster skips `send` when receiver_count == 0, leaving
    // the UI permanently stuck on "正在连接".
    if (hasCodegCredentials()) {
      await this.waitForReady()
    }

    return () => {
      this.handlers.get(event)?.delete(wrappedHandler)
    }
  }

  isDesktop(): boolean {
    return false
  }

  /** Whether the current socket speaks `/ws/events` protocol v2 (fork). */
  usesProtocolV2(): boolean {
    return this.wsOpen && this.protocolV2
  }

  onReconnect(callback: () => void): UnsubscribeFn {
    this.reconnectCallbacks.add(callback)
    return () => {
      this.reconnectCallbacks.delete(callback)
    }
  }

  onReady(callback: () => void): UnsubscribeFn {
    this.readyCallbacks.add(callback)
    return () => {
      this.readyCallbacks.delete(callback)
    }
  }

  // ── Connection-health surface (consumed by the reconnect dialog) ─────────

  /** Current transport health. */
  getConnectionSnapshot(): WebConnState {
    return this.link.state
  }

  /** The same with what there is to say about it (the global notice). The
   *  same object until something in it changes. */
  getLinkSnapshot(): WebLink {
    return this.link
  }

  /** Subscribe to health changes (React `useSyncExternalStore`). */
  subscribeConnection(callback: () => void): UnsubscribeFn {
    this.connListeners.add(callback)
    return () => {
      this.connListeners.delete(callback)
    }
  }

  /**
   * Manual "Reconnect now": cancel any pending backoff, drop the stale
   * socket, reset the backoff counter so the next cadence starts short, and
   * fire an immediate health probe. Safe to call from any state.
   */
  reconnectNow(): void {
    if (this.destroyed) return
    if (this.reconnectTimer) {
      clearTimeout(this.reconnectTimer)
      this.reconnectTimer = null
    }
    // One already under way may be waiting on what is gone (a request on a
    // network the phone has left): it is dropped for a new one.
    this.invalidateProbe()
    this.teardownWs()
    this.wsFailCount = 0
    this.setConnState("reconnecting")
    void this.probeHealth()
  }

  /** The person asked to try again. */
  retryNow(): void {
    this.lookAgain = true
    this.reconnectNow()
  }

  /**
   * Something suggests the link may have gone, or may be back (called on
   * `visibilitychange` back to visible, `pageshow`, `online`, `offline` and
   * the mobile app's events):
   * - If `reconnecting`, or a socket is still being opened, makes an attempt
   *   now instead of waiting out the backoff; one younger than
   *   `FRESH_ATTEMPT_MS` is left alone.
   * - If a socket is open, sends an immediate ping frame. If nothing comes
   *   back within `WAKE_PONG_WAIT_MS`, asks `/api/health`; a reachable server
   *   while the socket has been silent for `WAKE_SILENCE_MS` means a
   *   half-open socket (sleep/wake, network change), replaced at once (fork).
   *   Otherwise the `WS_PONG_TIMEOUT_MS` rule decides.
   * - If `unauthorized` / `proxyUnauthorized`, does nothing.
   */
  nudge(): void {
    if (this.destroyed) return
    const { state, trying } = this.link
    if (state === "unauthorized" || state === "proxyUnauthorized") return
    if (this.wsOpen && this.ws?.readyState === WS_OPEN) {
      const askedAt = Date.now()
      this.sendPing()
      if (this.wakeTimer !== null) clearTimeout(this.wakeTimer)
      this.wakeTimer = setTimeout(() => {
        this.wakeTimer = null
        if (this.lastInboundAt >= askedAt) return
        void this.checkAfterWake(askedAt)
      }, WAKE_PONG_WAIT_MS)
    } else if (state === "reconnecting" || this.ws) {
      if (trying && Date.now() - this.attemptAt < FRESH_ATTEMPT_MS) return
      this.reconnectNow()
    } else if (
      hasCodegCredentials() &&
      (this.handlers.size > 0 || this.eventStreamInstance !== null)
    ) {
      this.connectWs()
    }
  }

  /**
   * Enter the unauthorized state: a definitive 401 was observed (token
   * rejected, or a proxy's session expired). Stop reconnecting and let the
   * dialog prompt re-login. Does NOT clear the token — that happens when the
   * user acts on "Go to login" — so a spuriously-cached 401 can't silently
   * wipe a still-valid session.
   */
  markUnauthorized(
    source: UnauthorizedSource = "codeg",
    reason: string | null = null
  ): void {
    if (this.destroyed) return
    if (this.reconnectTimer) {
      clearTimeout(this.reconnectTimer)
      this.reconnectTimer = null
    }
    // Invalidate any in-flight probe so its delayed completion can't reopen
    // the socket or re-arm the backoff behind the session-expired dialog.
    this.invalidateProbe()
    this.teardownWs()
    this.updateLink({
      state: source === "proxy" ? "proxyUnauthorized" : "unauthorized",
      opening: false,
      trying: false,
      reason,
    })
  }

  // The second half of the wake check (`nudge`): the socket did not
  // answer a ping quickly, so ask the server directly. Bounded, and silent on
  // failure — an unreachable server is the 15 s rule's to handle, so a short
  // outage needs no reconnect — except in the mobile app, whose way to the
  // computer may have to be made again.
  private async checkAfterWake(askedAt: number): Promise<void> {
    const socket = this.ws
    if (this.destroyed || !socket || !hasCodegCredentials()) return
    const controller = new AbortController()
    const timeout = setTimeout(() => controller.abort(), WAKE_HEALTH_TIMEOUT_MS)
    let res: Response
    try {
      res = await fetch(`${this.baseUrl}/api/health`, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          ...codegAuthHeaders(getToken()),
        },
        body: "{}",
        signal: controller.signal,
      })
    } catch {
      if (this.destroyed || this.ws !== socket) return
      if (this.lastInboundAt >= askedAt) return
      if (!isNativeShell()) return
      this.resetReady()
      this.lookAgain = true
      this.reconnectNow()
      return
    } finally {
      clearTimeout(timeout)
    }
    if (this.destroyed || this.ws !== socket) return
    if (res.status === 401) {
      this.markUnauthorized(
        unauthorizedSource(res.headers.get("www-authenticate"))
      )
      return
    }
    if (!res.ok) {
      // The mobile app could not reach the computer: the way there has to be
      // made again, and `probeHealth` reads why.
      if (!isNativeShell() || this.lastInboundAt >= askedAt) return
      this.resetReady()
      this.lookAgain = true
      this.reconnectNow()
      return
    }
    if (this.lastInboundAt >= askedAt) return
    if (Date.now() - this.lastInboundAt < WAKE_SILENCE_MS) return
    this.replaceSocket()
  }

  // The current socket is unusable while the server is reachable: open a new
  // one now (no backoff, no probe). Attach subscriptions re-attach from their
  // cursors on the new socket's open.
  private replaceSocket(): void {
    if (this.destroyed) return
    if (this.reconnectTimer) {
      clearTimeout(this.reconnectTimer)
      this.reconnectTimer = null
    }
    this.teardownWs()
    this.resetReady()
    this.setConnState("reconnecting")
    if (!this.connectWs()) this.markUnauthorized()
  }

  // A v2 frame that would not inflate: the stream is no longer trustworthy
  // (a frame is missing), so start a fresh socket, whose attaches catch up
  // from each subscription's cursor.
  private handleDecodeError(error: unknown): void {
    console.warn("[WebTransport] dropping a socket after a bad frame:", error)
    this.replaceSocket()
  }

  // Bump the epoch (so a pending probe's post-await guard bails) and abort its
  // fetch. Called whenever the machine transitions out from under a live probe.
  private invalidateProbe() {
    this.probeEpoch++
    this.probeController?.abort()
    this.probeController = null
  }

  private setConnState(state: WebConnState) {
    this.updateLink({ state })
  }

  private updateLink(patch: Partial<WebLink>) {
    const next = { ...this.link, ...patch }
    if (
      next.state === this.link.state &&
      next.everReady === this.link.everReady &&
      next.opening === this.link.opening &&
      next.trying === this.link.trying &&
      next.reason === this.link.reason
    ) {
      return
    }
    this.link = next
    for (const cb of this.connListeners) {
      try {
        cb()
      } catch (err) {
        console.error("[WebTransport] connection listener threw:", err)
      }
    }
  }

  eventStream(): EventStream {
    if (!this.eventStreamInstance) {
      const host: AttachTransportHost = {
        isWsOpen: () => this.wsOpen,
        sendFrame: (frame) => this.sendWsFrame(frame),
        onWsReady: (callback) => {
          this.wsReadyCallbacks.add(callback)
          return () => {
            this.wsReadyCallbacks.delete(callback)
          }
        },
        // Fork: the browser loads images by reference and long tool bodies
        // on demand (`lib/conversation-images.ts`, `lib/tool-bodies.ts`).
        attachOptions: () => ({ wire: 2 }),
      }
      this.eventStreamInstance = new WebEventStream(host)
      // If credentials are present but the WS hasn't been opened yet (no legacy
      // subscribe has run), trigger the connect now so attach frames sent
      // by the consumer have a place to land. With none, ask the server
      // whether a proxy in front of it admits this browser.
      if (!this.ws) {
        if (hasCodegCredentials()) this.connectWs()
        else void this.discoverProxyAuth()
      }
    }
    return this.eventStreamInstance
  }

  // Signed in through a proxy, a browser that opens the workspace directly (a
  // bookmark, a restored tab, or the root page could not reach the server)
  // holds neither a token nor the proxy mark, and its HTTP calls succeed
  // without either, so nothing else would ever open the event socket. Only the
  // server can tell, so it is asked when a consumer needs the socket. A refusal
  // ends the matter without touching the connection state: the token flow
  // surfaces its own 401s, and on the login page there is nothing to reconnect.
  // An unreachable server is asked again on the reconnect backoff, quietly for
  // the same reason.
  private discoverProxyAuth(): Promise<void> {
    if (
      this.destroyed ||
      this.proxyDiscoveryRefused ||
      this.proxyDiscoveryTimer
    ) {
      return this.proxyDiscovery ?? Promise.resolve()
    }
    this.proxyDiscovery ??= probeProxyAuthentication().then((result) => {
      this.proxyDiscovery = null
      if (this.destroyed) return
      if (result === "proxy") {
        if (!this.ws) this.connectWs()
        return
      }
      if (result === "unauthorized") {
        this.proxyDiscoveryRefused = true
        return
      }
      const shift = Math.min(this.proxyDiscoveryAttempts++, 8)
      this.proxyDiscoveryTimer = setTimeout(
        () => {
          this.proxyDiscoveryTimer = null
          if (this.ws) return
          if (hasCodegCredentials()) this.connectWs()
          else void this.discoverProxyAuth()
        },
        Math.min(WS_BACKOFF_INITIAL_MS << shift, WS_BACKOFF_MAX_MS)
      )
    })
    return this.proxyDiscovery
  }

  private sendWsFrame(frame: object): boolean {
    if (!this.ws || this.ws.readyState !== WS_OPEN) return false
    try {
      this.ws.send(JSON.stringify(frame))
      return true
    } catch (err) {
      console.warn("[WebTransport] sendWsFrame failed:", err)
      return false
    }
  }

  // Inside the relay Shell, the Shell says when its tunnel is back. The socket
  // it carried was closed when the tunnel dropped and is waiting out its
  // backoff (up to WS_BACKOFF_MAX_MS); there is no reason to wait any more.
  private listenForShellTunnel(): void {
    if (this.shellTunnelListening || this.destroyed || !isRelayEmbedded()) {
      return
    }
    this.shellTunnelListening = true
    connectRelayShell().then(
      (link) => {
        if (this.destroyed) return
        this.shellTunnelOff = link.onTunnelReady(() =>
          this.onShellTunnelReady()
        )
      },
      () => {
        // Asked again on the next connect.
        this.shellTunnelListening = false
      }
    )
  }

  private onShellTunnelReady(): void {
    // Only a link that is down and between attempts: an open or opening
    // socket needs nothing, and a session-expired dialog stays.
    if (this.destroyed || this.ws || this.link.state !== "reconnecting") return
    this.reconnectNow()
  }

  // Inside the Codeg mobile app, the app says when it is back in the
  // foreground (its sockets may have gone meanwhile) and when its way to the
  // computer is there again. The reconnect's `__ready__` refetches what was
  // missed (`onReconnect`).
  private listenForNativeShell(): void {
    if (this.nativeEventsOff || this.destroyed || !isNativeShell()) return
    this.nativeEventsOff = subscribeNativeEvents(() => this.nudge())
  }

  // Returns false when there are no credentials to connect with (caller decides how to
  // surface that — probeHealth treats it as unauthorized rather than a silent
  // dead-end). Returns true once a socket has been created.
  private connectWs(): boolean {
    if (!hasCodegCredentials()) return false
    // A browser still holding the shared access token exchanges it for its own
    // device token first (`web-auth.ts`): the server ties each socket to the
    // device that opened it.
    const exchange = pendingDeviceTokenExchange()
    if (exchange) {
      void exchange.then(() => {
        if (!this.destroyed && !this.ws) this.connectWs()
      })
      return true
    }
    // Empty when a proxy signed this browser in: the socket then carries only
    // the event protocol, and the proxy's assertion rides on the upgrade.
    const token = getToken()

    // Drop any lingering socket before opening a new one. teardownWs detaches
    // handlers first, so the old socket's async onclose can't fire after we've
    // moved on and corrupt the state machine / schedule a duplicate backoff.
    this.teardownWs()
    this.listenForShellTunnel()
    this.listenForNativeShell()

    // Inside the relay Shell only the path and query reach the Host; the
    // origin is the relay's.
    const wsUrl = this.baseUrl.replace(/^http/, "ws") + "/ws/events"
    this.ws = this.createWebSocket(
      wsUrl,
      buildCodegWebSocketProtocols(token, { v2: supportsCompressedFrames() })
    )
    // v2 frames arrive as binary; read them as ArrayBuffers, not Blobs.
    this.ws.binaryType = "arraybuffer"
    this.socketReadied = false
    this.protocolV2 = false
    this.frameDecoder.reset()
    this.attemptAt = Date.now()
    this.updateLink({ opening: !this.link.everReady, trying: true })
    this.openTimer = setTimeout(() => {
      this.openTimer = null
      if (this.destroyed || this.wsOpen) return
      // Never opened: give it up and retry like any failed connect.
      this.teardownWs()
      if (!this.hasReadiedOnce) this.startFailed = true
      this.setConnState("reconnecting")
      this.scheduleReconnect()
    }, WS_OPEN_TIMEOUT_MS)

    this.ws.onopen = () => {
      this.clearOpenTimer()
      this.wsOpen = true
      this.lastInboundAt = Date.now()
      this.protocolV2 = this.ws?.protocol === CODEG_WS_PROTOCOL_V2
      this.startHeartbeat()
      // NB: connection health is NOT flipped to "connected" here. `onopen`
      // only means the socket is physically up; the application-level
      // "ready" signal is the server's `__ready__` frame (see onmessage),
      // which is also where `reconnectCallbacks` fire to re-sync state. We
      // reset `wsFailCount` and clear the dialog there so "reconnected" and
      // "data refreshed" land together — not in the sub-second gap between
      // socket-open and the ready frame.
      // Notify the EventStream so it can re-issue attach frames for any
      // active subscriptions. Fires on initial connect AND every reconnect;
      // the EventStream uses each sub's running `lastAppliedSeq` so the
      // server can pick replay vs. snapshot. Errors in callbacks must not
      // break sibling callbacks.
      for (const cb of this.wsReadyCallbacks) {
        try {
          cb()
        } catch (err) {
          console.error("[WebTransport] wsReady callback threw:", err)
        }
      }
    }

    this.ws.onmessage = (msg) => {
      // Any incoming message — each part of a split frame included — proves
      // the server-to-client path is alive.
      this.clearPongTimeout()
      this.lastInboundAt = Date.now()
      this.frameDecoder.push(msg.data)
    }

    this.ws.onclose = () => {
      const wasReady = this.socketReadied
      this.stopHeartbeat()
      this.clearOpenTimer()
      this.clearStableTimer()
      this.frameDecoder.reset()
      this.ws = null
      this.wsOpen = false
      this.socketReadied = false
      // New subscribers (and any concurrent subscribe() calls in flight)
      // must wait for the next connection's `__ready__` before resolving.
      this.resetReady()
      // A close fired by destroy()/teardownWs() detaches handlers first, so
      // this runs only for genuine drops. Surface "reconnecting" immediately
      // (honest, instant) and let the backoff loop + health probe drive
      // recovery. We never log out here — only a definitive 401 from the
      // health probe can do that (see probeHealth).
      if (this.destroyed) return
      if (!this.hasReadiedOnce) this.startFailed = true
      this.setConnState("reconnecting")
      this.scheduleReconnect(wasReady)
    }

    this.ws.onerror = () => {
      this.ws?.close()
    }

    return true
  }

  /**
   * One complete frame's JSON, in arrival order (`frameDecoder`). Attach
   * frames go to the event stream; legacy frames to channel handlers.
   */
  private handleFrameText(text: string): void {
    try {
      const parsed = JSON.parse(text) as unknown
      // Attach-protocol frames carry a `type` discriminator; legacy
      // global-broadcast frames carry a `channel` discriminator. Routing
      // by which field is present lets the two coexist on the same WS.
      if (
        parsed &&
        typeof parsed === "object" &&
        "type" in (parsed as object)
      ) {
        if ((parsed as { type?: unknown }).type === "pong") {
          return
        }
        this.eventStreamInstance?.handleServerFrame(parsed)
        return
      }
      const event = parsed as WebEvent
      if (event.channel === WS_READY_CHANNEL) {
        // Fork: a read from here on may be the one that closes the gap
        // between a snapshot and a subscription, so it goes to the server.
        dropPrimedCalls()
        this.readyResolve()
        // Application-level ready: the link is fully usable again; clear
        // the reconnect dialog. Fork: the backoff ladder starts over only
        // once this socket has stayed up `WS_STABLE_RESET_MS` (it used to
        // reset here, so a link dropping right after every connect retried
        // at full speed forever).
        this.socketReadied = true
        this.clearStableTimer()
        this.stableTimer = setTimeout(() => {
          this.stableTimer = null
          this.wsFailCount = 0
        }, WS_STABLE_RESET_MS)
        this.lookAgain = false
        this.updateLink({
          state: "connected",
          everReady: true,
          opening: false,
          trying: false,
          reason: null,
        })
        for (const waiter of [...this.firstReadyWaiters]) waiter()
        for (const cb of this.readyCallbacks) {
          try {
            cb()
          } catch (err) {
            console.error("[WebTransport] ready callback threw:", err)
          }
        }
        // A first `__ready__` after attempts that failed is one too: what
        // the page asked as it started may have failed with them.
        const missed = this.hasReadiedOnce || this.startFailed
        this.hasReadiedOnce = true
        if (missed) {
          // Reconnect path: server-side receiver_count was 0 during the
          // disconnect window, so any event fired in that gap was dropped.
          // Notify consumers to recover state (e.g. refetch snapshots).
          // Errors in user callbacks must not break sibling callbacks.
          for (const cb of this.reconnectCallbacks) {
            try {
              cb()
            } catch (err) {
              console.error("[WebTransport] reconnect callback threw:", err)
            }
          }
        }
        return
      }
      const handlers = this.handlers.get(event.channel)
      if (handlers) {
        for (const h of handlers) {
          h(event.payload)
        }
      }
    } catch {
      // ignore malformed messages
    }
  }

  // Schedule the next reconnect attempt. Fork: losing a socket that was up
  // (`afterReadySocket`) is retried once straight away, after 125–250 ms of
  // jitter and without a probe. Every other attempt backs off with jitter —
  // 1–2 s, 1–2 s, 2–4 s, 4–8 s, then 8 s while the page is looked at (up to
  // 32 s on one nobody sees); we keep retrying forever — and
  // fires a health probe (not a bare connectWs) so it re-classifies the
  // failure, crucially catching a token that expired while we were offline.
  // The ladder starts over once a socket has stayed up `WS_STABLE_RESET_MS`.
  private scheduleReconnect(afterReadySocket = false) {
    if (this.destroyed) return
    this.updateLink({ trying: false })
    this.wsFailCount++
    if (this.reconnectTimer) clearTimeout(this.reconnectTimer)
    if (afterReadySocket && this.wsFailCount === 1) {
      const delay =
        WS_FIRST_RETRY_MIN_MS + Math.random() * WS_FIRST_RETRY_JITTER_MS
      this.reconnectTimer = setTimeout(() => {
        this.reconnectTimer = null
        if (this.destroyed || this.ws) return
        if (!this.connectWs()) this.markUnauthorized()
      }, delay)
      return
    }
    const shift = Math.min(Math.max(this.wsFailCount - 2, 0), 5)
    const base = Math.min(WS_BACKOFF_INITIAL_MS << shift, WS_BACKOFF_MAX_MS)
    const longest =
      document.visibilityState === "hidden"
        ? WS_BACKOFF_MAX_MS
        : WS_BACKOFF_WATCHED_MAX_MS
    const delay = Math.min(base + Math.random() * base, longest)
    this.reconnectTimer = setTimeout(() => {
      this.reconnectTimer = null
      void this.probeHealth()
    }, delay)
  }

  // Authenticated liveness probe that classifies a dropped link into one of
  // three outcomes (see HEALTH_PROBE_TIMEOUT_MS). One at a time (a new one
  // drops the last first, `reconnectNow`); self-bounded by an AbortController
  // so a dead-but-listening server can't hang it.
  private async probeHealth(): Promise<void> {
    if (this.destroyed || this.probeController) return
    const token = getToken()
    if (!hasCodegCredentials()) {
      // No credentials to validate — treat as unauthorized rather than spin.
      this.markUnauthorized()
      return
    }
    const epoch = this.probeEpoch
    const controller = new AbortController()
    this.probeController = controller
    this.attemptAt = Date.now()
    this.updateLink({ trying: true })
    const timeout = setTimeout(
      () => controller.abort(),
      HEALTH_PROBE_TIMEOUT_MS
    )
    try {
      if (this.lookAgain) {
        this.lookAgain = false
        await reopenNativeRoute(controller.signal)
        if (this.destroyed || epoch !== this.probeEpoch) return
      }
      const res = await fetch(`${this.baseUrl}/api/health`, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          ...codegAuthHeaders(token),
        },
        body: "{}",
        signal: controller.signal,
      })
      // Bail if the machine moved on while awaiting (unauthorized / teardown):
      // a stale completion must not reopen the socket or re-arm the backoff.
      if (this.destroyed || epoch !== this.probeEpoch) return
      if (res.status === 401) {
        // Server (or the proxy in front of it) rejected the request → the
        // session genuinely expired.
        this.markUnauthorized(
          unauthorizedSource(res.headers.get("www-authenticate"))
        )
        return
      }
      if (res.ok) {
        // Server up + token valid → rebuild the WS. onopen and the `__ready__`
        // frame will flip the dialog back to "connected". If the credentials vanished
        // between probe start and now (e.g. logout in another tab), connectWs
        // reports false → surface unauthorized rather than a stuck "reconnecting".
        if (!this.connectWs()) this.markUnauthorized()
        return
      }
      const reason = res.headers.get(NATIVE_ERROR_HEADER)
      if (reason !== null && NATIVE_REFUSALS.has(reason)) {
        this.markUnauthorized("codeg", reason)
        return
      }
      // Reachable but unhealthy (5xx, proxy error), or the mobile app could
      // not reach the computer. Server's coming up or degraded; keep
      // retrying without logging the user out.
      this.updateLink({ reason })
      this.lookAgain = true
      this.scheduleReconnect()
    } catch {
      if (this.destroyed || epoch !== this.probeEpoch) return
      // Network error / probe timeout → unreachable. Stay "reconnecting" and
      // keep backing off. Never give up, never discard the token.
      this.updateLink({ reason: null })
      this.lookAgain = true
      this.scheduleReconnect()
    } finally {
      clearTimeout(timeout)
      if (this.probeController === controller) this.probeController = null
    }
  }

  private startHeartbeat() {
    this.stopHeartbeat()
    this.pingIntervalTimer = setInterval(() => {
      this.sendPing()
    }, WS_PING_INTERVAL_MS)
  }

  private clearPongTimeout() {
    if (this.pongTimeoutTimer !== null) {
      clearTimeout(this.pongTimeoutTimer)
      this.pongTimeoutTimer = null
    }
  }

  private clearOpenTimer() {
    if (this.openTimer !== null) {
      clearTimeout(this.openTimer)
      this.openTimer = null
    }
  }

  private clearStableTimer() {
    if (this.stableTimer !== null) {
      clearTimeout(this.stableTimer)
      this.stableTimer = null
    }
  }

  private stopHeartbeat() {
    if (this.pingIntervalTimer !== null) {
      clearInterval(this.pingIntervalTimer)
      this.pingIntervalTimer = null
    }
    this.clearPongTimeout()
  }

  private sendPing() {
    if (
      this.destroyed ||
      !this.wsOpen ||
      !this.ws ||
      this.ws.readyState !== WS_OPEN
    ) {
      return
    }
    // Already waiting on a pong — keep the earlier deadline.
    if (this.pongTimeoutTimer !== null) return
    if (!this.sendWsFrame({ action: "ping" })) {
      this.handleHeartbeatTimeout()
      return
    }
    this.pongTimeoutTimer = setTimeout(() => {
      this.pongTimeoutTimer = null
      this.handleHeartbeatTimeout()
    }, WS_PONG_TIMEOUT_MS)
  }

  private handleHeartbeatTimeout() {
    if (this.destroyed) return
    this.stopHeartbeat()
    this.teardownWs()
    this.resetReady()
    // Fork: no ladder reset here — a link that keeps going silent backs off.
    this.lookAgain = true
    this.setConnState("reconnecting")
    void this.probeHealth()
  }

  // Detach handlers BEFORE close() so the browser's async onclose can't see
  // this instance and drive a spurious state transition / backoff schedule.
  // Shared by connectWs (pre-rebuild), reconnectNow, markUnauthorized, and
  // destroy. Idempotent — a no-op when there's no live socket.
  private teardownWs() {
    this.stopHeartbeat()
    this.clearOpenTimer()
    this.clearStableTimer()
    if (this.wakeTimer !== null) {
      clearTimeout(this.wakeTimer)
      this.wakeTimer = null
    }
    this.frameDecoder.reset()
    this.socketReadied = false
    if (this.ws) {
      this.ws.onopen = null
      this.ws.onmessage = null
      this.ws.onclose = null
      this.ws.onerror = null
      try {
        this.ws.close()
      } catch {
        // close() can throw on a socket in CONNECTING; the handlers are
        // already detached so the failure is inert.
      }
      this.ws = null
    }
    this.wsOpen = false
  }

  destroy() {
    this.destroyed = true
    if (this.reconnectTimer) {
      clearTimeout(this.reconnectTimer)
      this.reconnectTimer = null
    }
    if (this.proxyDiscoveryTimer) {
      clearTimeout(this.proxyDiscoveryTimer)
      this.proxyDiscoveryTimer = null
    }
    // Abort any in-flight health probe; the `destroyed` guard already blocks
    // its post-await branches, but this frees the request promptly.
    this.invalidateProbe()
    this.shellTunnelOff?.()
    this.shellTunnelOff = null
    this.nativeEventsOff?.()
    this.nativeEventsOff = null
    // Detach handlers + close via the shared teardown so the browser's async
    // onclose can't resurrect the state machine on an instance the caller
    // already discarded. The `destroyed` guard covers any handler already
    // dispatched before this detach.
    this.teardownWs()
    this.handlers.clear()
    this.reconnectCallbacks.clear()
    this.readyCallbacks.clear()
    this.wsReadyCallbacks.clear()
    this.connListeners.clear()
    this.eventStreamInstance?.destroy()
    this.eventStreamInstance = null
    for (const waiter of [...this.firstReadyWaiters]) waiter()
    // Settle any in-flight `subscribe()` awaiters so their promises don't
    // leak alongside the destroyed transport. Safe to call multiple times —
    // resolving an already-settled Promise is a no-op.
    this.readyResolve?.()
  }
}
