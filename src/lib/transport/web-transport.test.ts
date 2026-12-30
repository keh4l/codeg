import {
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
  vi,
  type Mock,
} from "vitest"
import { deflateSync } from "node:zlib"
import { WebTransport } from "./web-transport"
import {
  BOOT_PREFETCH_CALLS,
  __resetPrimedCallsForTests,
} from "../boot/boot-prefetch"

const pendingExchange = vi.hoisted(() => ({
  current: null as Promise<void> | null,
}))

// The mobile app's event stream: the handler the transport subscribed.
const nativeEvents = vi.hoisted(() => ({
  handler: null as ((event: "resumed" | "tunnel-ready") => void) | null,
}))

const reopenNativeRoute = vi.hoisted(() => vi.fn(async () => {}))

vi.mock("../native-shell", () => ({
  reopenNativeRoute,
  subscribeNativeEvents: (
    handler: (event: "resumed" | "tunnel-ready") => void
  ) => {
    nativeEvents.handler = handler
    return () => {
      nativeEvents.handler = null
    }
  },
}))

vi.mock("./web-auth", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./web-auth")>()),
  pendingDeviceTokenExchange: () => pendingExchange.current,
}))

// Minimal controllable WebSocket stand-in: records instances and lets the test
// drive the lifecycle (open / __ready__ frame / drop) deterministically. The
// real browser WS is event-driven and opaque; this exposes the transitions the
// state machine reacts to.
class MockWebSocket {
  static OPEN = 1
  static CONNECTING = 0
  static CLOSING = 2
  static CLOSED = 3
  static instances: MockWebSocket[] = []
  readyState = MockWebSocket.CONNECTING
  binaryType = "blob"
  // The subprotocol the server selected; set by a test before `open()`.
  protocol = ""
  onopen: (() => void) | null = null
  onmessage: ((ev: { data: string | ArrayBuffer }) => void) | null = null
  onclose: (() => void) | null = null
  onerror: (() => void) | null = null
  sent: string[] = []
  constructor(
    public url: string,
    public protocols?: string | string[]
  ) {
    MockWebSocket.instances.push(this)
  }
  send(data: string) {
    this.sent.push(data)
  }
  close() {
    this.readyState = MockWebSocket.CLOSED
  }
  // ── test drivers ──
  open() {
    this.readyState = MockWebSocket.OPEN
    this.onopen?.()
  }
  ready() {
    this.onmessage?.({
      data: JSON.stringify({ channel: "__ready__", payload: null }),
    })
  }
  drop() {
    this.readyState = MockWebSocket.CLOSED
    this.onclose?.()
  }
}

function lastWs(): MockWebSocket {
  return MockWebSocket.instances[MockWebSocket.instances.length - 1]
}

let fetchMock: Mock

beforeEach(() => {
  vi.useFakeTimers()
  MockWebSocket.instances = []
  vi.stubGlobal("WebSocket", MockWebSocket)
  localStorage.setItem("codeg_token", "tok")
  fetchMock = vi.fn()
  vi.stubGlobal("fetch", fetchMock)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.useRealTimers()
  localStorage.clear()
})

// Bring a fresh transport to the application-ready "connected" state.
// `eventStream()` synchronously triggers the WS connect (no await, unlike
// `subscribe()`), which keeps the timer/promise interleaving simple.
function connectReady() {
  const t = new WebTransport("http://localhost")
  t.eventStream()
  const ws = lastWs()
  ws.open()
  ws.ready()
  return { t, ws }
}

const ok200 = () => ({ status: 200, ok: true, json: async () => ({}) })

// Fork: losing a socket that was up is retried once straight away (125–250 ms,
// no probe). Let that retry fail before it opens, so the next attempt is the
// backed-off one that probes `/api/health` (after 1–2 s).
async function dropAndFailTheQuickRetry(ws: MockWebSocket) {
  ws.drop()
  await vi.advanceTimersByTimeAsync(250)
  const retry = lastWs()
  expect(retry).not.toBe(ws)
  expect(fetchMock).not.toHaveBeenCalled()
  retry.drop()
}
// Codeg's own 401 carries its bearer challenge (`web/auth.rs`); a 401 from an
// identity-aware proxy in front of it carries the proxy's challenge instead.
const resp401 = () => ({
  status: 401,
  ok: false,
  headers: new Headers({ "WWW-Authenticate": 'Bearer realm="codeg"' }),
  json: async () => ({}),
})
const proxy401 = () => ({
  status: 401,
  ok: false,
  headers: new Headers({
    "WWW-Authenticate":
      'Cloudflare-Access resource_metadata="https://example.test/.well-known/x"',
  }),
  json: async () => ({}),
})

describe("WebTransport connection state machine", () => {
  it("starts connected and the first __ready__ does not fire reconnect callbacks", () => {
    const t = new WebTransport("http://localhost")
    const onReconnect = vi.fn()
    const onReady = vi.fn()
    t.onReconnect(onReconnect)
    t.onReady(onReady)
    expect(t.getConnectionSnapshot()).toBe("connected")

    t.eventStream()
    const ws = lastWs()
    ws.open()
    ws.ready()

    expect(t.getConnectionSnapshot()).toBe("connected")
    // First ready = initial connect, not a reconnect.
    expect(onReconnect).not.toHaveBeenCalled()
    expect(onReady).toHaveBeenCalledTimes(1)
  })

  it("treats a dropped socket as reconnecting — never logs out or wipes the token", () => {
    const { t, ws } = connectReady()

    ws.drop()

    expect(t.getConnectionSnapshot()).toBe("reconnecting")
    // The token survives a transient drop (this is the whole point of the fix).
    expect(localStorage.getItem("codeg_token")).toBe("tok")
    // Probe is scheduled on backoff, not fired synchronously.
    expect(fetchMock).not.toHaveBeenCalled()
  })

  it("goes straight back after losing a socket that was up; the 2nd ready fires reconnect callbacks", async () => {
    const { t, ws } = connectReady()
    const onReconnect = vi.fn()
    const onReady = vi.fn()
    t.onReconnect(onReconnect)
    t.onReady(onReady)

    ws.drop()
    await vi.advanceTimersByTimeAsync(124)
    expect(lastWs()).toBe(ws) // jittered, not instant
    await vi.advanceTimersByTimeAsync(126)
    // No health probe first: the server was just there.
    expect(fetchMock).not.toHaveBeenCalled()
    const ws2 = lastWs()
    expect(ws2).not.toBe(ws)

    ws2.open()
    ws2.ready()
    expect(t.getConnectionSnapshot()).toBe("connected")
    expect(onReconnect).toHaveBeenCalledTimes(1)
    expect(onReady).toHaveBeenCalledTimes(1)
  })

  it("probes /api/health on backoff and reconnects on 200 when the quick retry fails", async () => {
    const { t, ws } = connectReady()
    const onReconnect = vi.fn()
    const onReady = vi.fn()
    t.onReconnect(onReconnect)
    t.onReady(onReady)
    fetchMock.mockResolvedValue(ok200())

    await dropAndFailTheQuickRetry(ws)
    await vi.advanceTimersByTimeAsync(2000) // backoff (1–2 s) → probe

    expect(fetchMock).toHaveBeenCalledWith(
      "http://localhost/api/health",
      expect.objectContaining({ method: "POST" })
    )
    const ws3 = lastWs()
    expect(MockWebSocket.instances).toHaveLength(3) // a fresh socket was opened

    ws3.open()
    ws3.ready()
    expect(t.getConnectionSnapshot()).toBe("connected")
    // Reconnect (2nd ready) refreshes consumer state exactly once.
    expect(onReconnect).toHaveBeenCalledTimes(1)
    expect(onReady).toHaveBeenCalledTimes(1)
  })

  it("starts the ladder over only once a socket has stayed up 30 s", async () => {
    const { ws } = connectReady()
    fetchMock.mockResolvedValue(ok200())

    ws.drop()
    await vi.advanceTimersByTimeAsync(250)
    const ws2 = lastWs()
    ws2.open()
    ws2.ready()
    for (let i = 0; i < 2; i++) {
      await vi.advanceTimersByTimeAsync(5_000)
      ws2.onmessage?.({ data: JSON.stringify({ type: "pong" }) })
    }

    // Up 10 s, then gone again: no second quick retry, a backed-off probe.
    ws2.drop()
    await vi.advanceTimersByTimeAsync(250)
    expect(lastWs()).toBe(ws2)
    await vi.advanceTimersByTimeAsync(1750)
    expect(fetchMock).toHaveBeenCalledTimes(1)
    const ws3 = lastWs()
    expect(ws3).not.toBe(ws2)
    ws3.open()
    ws3.ready()

    // Up 30 s (answering pings): the next loss is a quick retry again.
    for (let i = 0; i < 6; i++) {
      await vi.advanceTimersByTimeAsync(5_000)
      ws3.onmessage?.({ data: JSON.stringify({ type: "pong" }) })
    }
    ws3.drop()
    await vi.advanceTimersByTimeAsync(250)
    expect(lastWs()).not.toBe(ws3)
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })

  it("enters unauthorized on a 401 probe and stops retrying (token left intact)", async () => {
    const { t, ws } = connectReady()
    fetchMock.mockResolvedValue(resp401())

    await dropAndFailTheQuickRetry(ws)
    await vi.advanceTimersByTimeAsync(2000)

    expect(t.getConnectionSnapshot()).toBe("unauthorized")
    // markUnauthorized must NOT clear the token — only the user's "Go to
    // login" action does, so a spurious 401 can't silently wipe a session.
    expect(localStorage.getItem("codeg_token")).toBe("tok")

    const callsSoFar = fetchMock.mock.calls.length
    await vi.advanceTimersByTimeAsync(60_000)
    expect(fetchMock.mock.calls.length).toBe(callsSoFar) // no further probing
  })

  it("stays reconnecting on an unreachable probe and keeps backing off", async () => {
    const { t, ws } = connectReady()
    fetchMock.mockRejectedValue(new TypeError("Failed to fetch"))

    await dropAndFailTheQuickRetry(ws)
    await vi.advanceTimersByTimeAsync(2000) // first probe fails
    expect(t.getConnectionSnapshot()).toBe("reconnecting")
    const calls1 = fetchMock.mock.calls.length

    await vi.advanceTimersByTimeAsync(4000) // next backoff tick (2–4 s)
    expect(fetchMock.mock.calls.length).toBeGreaterThan(calls1)
    expect(t.getConnectionSnapshot()).toBe("reconnecting")
  })

  it("asks at least every 8s while the page is looked at, rarely while it is not", async () => {
    const { ws } = connectReady()
    fetchMock.mockRejectedValue(new TypeError("Failed to fetch"))

    ws.drop()
    await vi.advanceTimersByTimeAsync(63_000) // 1 + 2 + 4 + 8 + 8 …
    const calls = fetchMock.mock.calls.length
    await vi.advanceTimersByTimeAsync(8_000)
    expect(fetchMock.mock.calls.length).toBe(calls + 1)

    const seen = vi
      .spyOn(document, "visibilityState", "get")
      .mockReturnValue("hidden")
    await vi.advanceTimersByTimeAsync(8_000) // the one already due
    const hidden = fetchMock.mock.calls.length
    await vi.advanceTimersByTimeAsync(24_000)
    expect(fetchMock.mock.calls.length).toBe(hidden)
    seen.mockRestore()
  })

  it("reconnectNow() probes immediately without waiting for backoff", async () => {
    const { t, ws } = connectReady()
    fetchMock.mockResolvedValue(ok200())

    ws.drop() // schedules a probe at 1s
    t.reconnectNow() // should fire one now and cancel the scheduled one
    await vi.advanceTimersByTimeAsync(0)

    expect(fetchMock).toHaveBeenCalledTimes(1)
    const ws2 = lastWs()
    ws2.open()
    ws2.ready()
    expect(t.getConnectionSnapshot()).toBe("connected")
  })

  it("drops an attempt under way for a new one, so only the last counts", async () => {
    const { t, ws } = connectReady()
    // One that never settles: a request on a network the phone has left.
    fetchMock.mockReturnValueOnce(new Promise(() => {}))
    fetchMock.mockResolvedValue(ok200())

    ws.drop()
    t.reconnectNow()
    const signal = fetchMock.mock.calls[0][1].signal as AbortSignal
    expect(signal.aborted).toBe(false)
    t.reconnectNow()
    expect(signal.aborted).toBe(true)
    expect(fetchMock).toHaveBeenCalledTimes(2)
    await vi.advanceTimersByTimeAsync(0)
    expect(MockWebSocket.instances).toHaveLength(2)
  })

  it("asks a quiet link for a sign of life, and makes a new one without any", async () => {
    const { t, ws } = connectReady()
    fetchMock.mockResolvedValue(ok200())
    // Exactly what the server reads (`ClientMsg` in `web/ws_attach.rs`): it
    // drops anything else without an answer.
    const pings = () => ws.sent.filter((f) => f === '{"action":"ping"}').length

    // The heartbeat: answered, the link stays.
    await vi.advanceTimersByTimeAsync(20_000)
    expect(pings()).toBe(1)
    ws.onmessage?.({ data: '{"type":"pong"}' })
    await vi.advanceTimersByTimeAsync(8_000)
    expect(t.getConnectionSnapshot()).toBe("connected")

    // The network changed: asked at once, and given up on soon.
    t.nudge()
    expect(pings()).toBe(2)
    t.nudge()
    expect(pings()).toBe(2)
    await vi.advanceTimersByTimeAsync(2_500)
    expect(t.getConnectionSnapshot()).toBe("reconnecting")
    expect(lastWs()).not.toBe(ws)
    lastWs().open()
    lastWs().ready()
    expect(t.getConnectionSnapshot()).toBe("connected")
    t.destroy()
  })

  it("waits longer for a sign of life on a slow link", async () => {
    fetchMock.mockResolvedValue(ok200())
    const t = new WebTransport("http://localhost")
    t.eventStream()
    const ws = lastWs()
    // TCP, TLS and the upgrade at three seconds a round trip.
    await vi.advanceTimersByTimeAsync(9_000)
    ws.open()
    ws.ready()

    t.nudge()
    await vi.advanceTimersByTimeAsync(8_999)
    expect(t.getConnectionSnapshot()).toBe("connected")
    await vi.advanceTimersByTimeAsync(1)
    expect(t.getConnectionSnapshot()).toBe("reconnecting")
    t.destroy()
  })

  it("doesn't wait for minutes after a page that was suspended", async () => {
    fetchMock.mockResolvedValue(ok200())
    const t = new WebTransport("http://localhost")
    t.eventStream()
    const ws = lastWs()
    // Opened, and got ready only once the page was back.
    ws.open()
    vi.setSystemTime(Date.now() + 5 * 60_000)
    ws.ready()

    t.nudge()
    await vi.advanceTimersByTimeAsync(20_000)
    expect(t.getConnectionSnapshot()).toBe("reconnecting")
    t.destroy()
  })

  it("gives up a socket that never gets ready, and the next one later", async () => {
    fetchMock.mockResolvedValue(ok200())
    const t = new WebTransport("http://localhost")
    t.eventStream()
    const first = lastWs()

    await vi.advanceTimersByTimeAsync(19_999)
    expect(t.getConnectionSnapshot()).toBe("connected")
    await vi.advanceTimersByTimeAsync(1)
    expect(t.getConnectionSnapshot()).toBe("reconnecting")
    // Fork: the backoff has jitter (1–2 s).
    let waited = 0
    while (lastWs() === first && waited < 2_000) {
      await vi.advanceTimersByTimeAsync(100)
      waited += 100
    }
    const second = lastWs()
    expect(second).not.toBe(first)

    // Its handshake limit is 40 s (slowHandshakes = 1), not the first 20 s.
    await vi.advanceTimersByTimeAsync(39_000)
    second.open()
    second.ready()
    expect(t.getConnectionSnapshot()).toBe("connected")
    t.destroy()
  })

  it("tells what the link is at", async () => {
    const t = new WebTransport("http://localhost")
    const seen = vi.fn()
    t.subscribeConnection(seen)
    expect(t.getLinkSnapshot()).toMatchObject({
      state: "connected",
      everReady: false,
      opening: false,
    })
    t.eventStream()
    expect(t.getLinkSnapshot()).toMatchObject({ opening: true, trying: true })
    expect(t.getLinkSnapshot()).toBe(t.getLinkSnapshot())
    lastWs().open()
    lastWs().ready()
    expect(t.getLinkSnapshot()).toEqual({
      state: "connected",
      everReady: true,
      opening: false,
      trying: false,
      reason: null,
    })
    expect(seen).toHaveBeenCalledTimes(2)
    t.destroy()
  })

  it("aborts a hung probe at the timeout and resumes reconnecting", async () => {
    const { t, ws } = connectReady()
    fetchMock.mockImplementation(
      (_url: string, opts: { signal: AbortSignal }) =>
        new Promise((_resolve, reject) => {
          opts.signal.addEventListener("abort", () =>
            reject(new DOMException("Aborted", "AbortError"))
          )
        })
    )

    await dropAndFailTheQuickRetry(ws)
    await vi.advanceTimersByTimeAsync(2000) // probe starts, fetch hangs
    expect(t.getConnectionSnapshot()).toBe("reconnecting")

    await vi.advanceTimersByTimeAsync(8000) // HEALTH_PROBE_TIMEOUT_MS → abort
    expect(t.getConnectionSnapshot()).toBe("reconnecting") // recovered, not hung
  })

  it("gives a probe twice the time after one that ran out of it", async () => {
    const { t, ws } = connectReady()
    const probes: AbortSignal[] = []
    fetchMock.mockImplementation(
      (_url: string, opts: { signal: AbortSignal }) =>
        new Promise((_resolve, reject) => {
          probes.push(opts.signal)
          opts.signal.addEventListener("abort", () =>
            reject(new DOMException("Aborted", "AbortError"))
          )
        })
    )

    await dropAndFailTheQuickRetry(ws)
    await vi.advanceTimersByTimeAsync(2_000) // probe starts (1–2 s)
    await vi.advanceTimersByTimeAsync(8_000)
    expect(probes[0].aborted).toBe(true)
    let waited = 0
    while (probes.length < 2 && waited < 4_000) {
      await vi.advanceTimersByTimeAsync(100)
      waited += 100
    }
    expect(probes).toHaveLength(2)
    await vi.advanceTimersByTimeAsync(12_000)
    expect(probes[1].aborted).toBe(false)
    await vi.advanceTimersByTimeAsync(4_000)
    expect(probes[1].aborted).toBe(true)
    t.destroy()
  })

  it("ignores a late onclose after destroy() and schedules nothing", async () => {
    const { t, ws } = connectReady()
    const lateClose = ws.onclose // capture before destroy detaches it

    t.destroy()
    lateClose?.() // simulate the browser's async close landing post-destroy

    expect(t.getConnectionSnapshot()).toBe("connected") // guard short-circuits
    await vi.advanceTimersByTimeAsync(60_000)
    expect(fetchMock).not.toHaveBeenCalled() // no backoff was scheduled
  })

  it("notifies subscribers on state change and stops after unsubscribe", () => {
    const { t, ws } = connectReady()
    const listener = vi.fn()
    const unsub = t.subscribeConnection(listener)

    ws.drop()
    expect(listener).toHaveBeenCalledTimes(1) // connected → reconnecting

    unsub()
    t.reconnectNow() // would transition, but we're unsubscribed
    expect(listener).toHaveBeenCalledTimes(1)
  })

  it("ignores a probe that resolves 200 after a definitive 401 (no resurrection)", async () => {
    const { t, ws } = connectReady()
    let resolveProbe: (v: unknown) => void = () => {}
    fetchMock.mockReturnValue(
      new Promise((resolve) => {
        resolveProbe = resolve
      })
    )

    await dropAndFailTheQuickRetry(ws)
    await vi.advanceTimersByTimeAsync(2000) // probe starts, stays pending
    expect(t.getConnectionSnapshot()).toBe("reconnecting")

    // A definitive 401 arrives via another path while the probe is in flight.
    t.markUnauthorized()
    expect(t.getConnectionSnapshot()).toBe("unauthorized")

    // The stale probe now resolves 200 — it must NOT reopen the socket.
    resolveProbe(ok200())
    await vi.advanceTimersByTimeAsync(0)
    expect(t.getConnectionSnapshot()).toBe("unauthorized")
    // No socket after the failed quick retry.
    expect(MockWebSocket.instances).toHaveLength(2)

    const calls = fetchMock.mock.calls.length
    await vi.advanceTimersByTimeAsync(60_000)
    expect(fetchMock.mock.calls.length).toBe(calls) // no further probing
  })

  it("treats a token cleared between probe and reconnect as unauthorized", async () => {
    const { t, ws } = connectReady()
    // The probe succeeds, but the token is gone by the time connectWs runs
    // (e.g. a logout in another tab landed mid-probe).
    fetchMock.mockImplementation(async () => {
      localStorage.removeItem("codeg_token")
      return ok200()
    })

    await dropAndFailTheQuickRetry(ws)
    await vi.advanceTimersByTimeAsync(2000)

    // Must not dead-end in "reconnecting" with no socket and no timer.
    expect(t.getConnectionSnapshot()).toBe("unauthorized")
  })

  it("enters reconnecting when the very first connect fails (server unreachable at load)", () => {
    const t = new WebTransport("http://localhost")
    t.eventStream() // opens the socket
    const ws = lastWs()

    ws.drop() // closes before it ever opened or readied
    expect(t.getConnectionSnapshot()).toBe("reconnecting")
    expect(localStorage.getItem("codeg_token")).toBe("tok") // token preserved
  })

  it("sends X-Requested-With on health probes so a proxy answers 401, not a redirect", async () => {
    const { ws } = connectReady()
    fetchMock.mockResolvedValue(ok200())

    await dropAndFailTheQuickRetry(ws)
    await vi.advanceTimersByTimeAsync(2000)

    const [, init] = fetchMock.mock.calls[0]
    expect(init.headers).toMatchObject({
      Authorization: "Bearer tok",
      "X-Requested-With": "XMLHttpRequest",
    })
  })

  it("enters proxyUnauthorized on a 401 without Codeg's challenge, keeps the token, stops retrying", async () => {
    const { t, ws } = connectReady()
    fetchMock.mockResolvedValue(proxy401())

    await dropAndFailTheQuickRetry(ws)
    await vi.advanceTimersByTimeAsync(2000)

    expect(t.getConnectionSnapshot()).toBe("proxyUnauthorized")
    // The Codeg token is still valid; only the proxy's session expired.
    expect(localStorage.getItem("codeg_token")).toBe("tok")

    const callsSoFar = fetchMock.mock.calls.length
    await vi.advanceTimersByTimeAsync(60_000)
    expect(fetchMock.mock.calls.length).toBe(callsSoFar)
  })
})

describe("WebTransport inside the mobile app", () => {
  beforeEach(() => {
    ;(window as unknown as Record<string, unknown>).__CODEG_MOBILE__ = {
      shell: 1,
      platform: "ios",
      version: "2.0.0",
    }
  })
  afterEach(() => {
    delete (window as unknown as Record<string, unknown>).__CODEG_MOBILE__
    nativeEvents.handler = null
  })

  it("reconnects at once when the app is back, rather than after its backoff", async () => {
    const { t, ws } = connectReady()
    expect(nativeEvents.handler).not.toBeNull()
    // An open socket stays.
    nativeEvents.handler?.("resumed")
    expect(fetchMock).not.toHaveBeenCalled()
    expect(t.getConnectionSnapshot()).toBe("connected")
    ws.drop()
    expect(t.getConnectionSnapshot()).toBe("reconnecting")
    fetchMock.mockResolvedValue(ok200())
    nativeEvents.handler?.("tunnel-ready")
    // The health probe goes out now, not on the backoff timer.
    await vi.advanceTimersByTimeAsync(0)
    expect(fetchMock).toHaveBeenCalledTimes(1)
    const ws2 = lastWs()
    expect(ws2).not.toBe(ws)
    ws2.open()
    ws2.ready()
    expect(t.getConnectionSnapshot()).toBe("connected")
    t.destroy()
    expect(nativeEvents.handler).toBeNull()
  })

  const fromApp = (code: string) =>
    new Response("", { status: 502, headers: { "x-codeg-native-error": code } })

  it("holds what the page asks as it starts until the computer is reached", async () => {
    const t = new WebTransport("http://localhost")
    const unsent = fromApp("host_offline")
    unsent.headers.set("x-codeg-native-unsent", "1")
    fetchMock.mockResolvedValueOnce(unsent)
    fetchMock.mockResolvedValue(new Response('"answer"'))
    const answer = t.call("get_thing")
    const settled = vi.fn()
    void answer.then(settled)
    await vi.advanceTimersByTimeAsync(5_000)
    expect(settled).not.toHaveBeenCalled()
    expect(fetchMock).toHaveBeenCalledTimes(1)
    lastWs().open()
    lastWs().ready()
    await expect(answer).resolves.toBe("answer")
    expect(fetchMock).toHaveBeenCalledTimes(2)
    // Once it was reached, a failure is the caller's to deal with.
    fetchMock.mockResolvedValueOnce(fromApp("host_offline"))
    await expect(t.call("get_thing")).rejects.toMatchObject({
      code: "network_error",
    })
    t.destroy()
  })

  it("never repeats a request that the computer may have got", async () => {
    const t = new WebTransport("http://localhost")
    // The tunnel broke with the request on its way.
    fetchMock.mockResolvedValueOnce(fromApp("unreachable"))
    await expect(t.call("do_thing")).rejects.toMatchObject({
      code: "network_error",
    })
    fetchMock.mockRejectedValueOnce(new TypeError("Failed to fetch"))
    await expect(t.call("do_thing")).rejects.toThrow("Failed to fetch")
    await vi.advanceTimersByTimeAsync(5_000)
    expect(fetchMock).toHaveBeenCalledTimes(2)
    t.destroy()
  })

  it("says that the computer no longer takes the phone", async () => {
    const { t } = connectReady()
    fetchMock.mockResolvedValue(fromApp("revoked"))
    await expect(t.call("get_thing")).rejects.toThrow("Unauthorized")
    expect(t.getLinkSnapshot()).toMatchObject({
      state: "unauthorized",
      reason: "revoked",
    })
    t.destroy()
  })

  it("asks the app for another way before trying a failed one again", async () => {
    reopenNativeRoute.mockClear()
    const { t, ws } = connectReady()
    fetchMock.mockResolvedValue(fromApp("host_offline"))
    ws.drop()
    // Fork: a socket that was up is first opened again, with no probe.
    await vi.advanceTimersByTimeAsync(250)
    expect(fetchMock).not.toHaveBeenCalled()
    lastWs().drop()
    await vi.advanceTimersByTimeAsync(2_000)
    // A drop alone does not say the way is gone.
    expect(reopenNativeRoute).not.toHaveBeenCalled()
    expect(t.getLinkSnapshot().reason).toBe("host_offline")
    await vi.advanceTimersByTimeAsync(4_000)
    expect(reopenNativeRoute).toHaveBeenCalledTimes(1)
    t.retryNow()
    await vi.advanceTimersByTimeAsync(0)
    expect(reopenNativeRoute).toHaveBeenCalledTimes(2)
    t.destroy()
  })

  it("makes another way when a woken page cannot reach the computer", async () => {
    reopenNativeRoute.mockClear()
    const { t } = connectReady()
    fetchMock.mockResolvedValue(fromApp("host_offline"))
    await vi.advanceTimersByTimeAsync(3_000)
    nativeEvents.handler?.("resumed")
    // Fork: the wake check waits SUSPECT_WAIT_MS (2.5 s) for an answer first.
    await vi.advanceTimersByTimeAsync(2_500)
    expect(reopenNativeRoute).toHaveBeenCalledTimes(1)
    expect(t.getLinkSnapshot()).toMatchObject({
      state: "reconnecting",
      reason: "host_offline",
    })
    t.destroy()
  })

  it("leaves a session-expired dialog alone", async () => {
    const { t, ws } = connectReady()
    fetchMock.mockResolvedValue(resp401())
    await dropAndFailTheQuickRetry(ws)
    await vi.advanceTimersByTimeAsync(2000)
    expect(t.getConnectionSnapshot()).toBe("unauthorized")
    const calls = fetchMock.mock.calls.length
    nativeEvents.handler?.("resumed")
    expect(fetchMock.mock.calls.length).toBe(calls)
    expect(t.getConnectionSnapshot()).toBe("unauthorized")
    t.destroy()
  })
})

describe("WebTransport.call", () => {
  it("sends X-Requested-With alongside the bearer token", async () => {
    const t = new WebTransport("http://localhost")
    fetchMock.mockResolvedValue({
      status: 200,
      ok: true,
      text: async () => "{}",
    })

    await t.call("list_things")

    const [url, init] = fetchMock.mock.calls[0]
    expect(url).toBe("http://localhost/api/list_things")
    expect(init.headers).toMatchObject({
      Authorization: "Bearer tok",
      "X-Requested-With": "XMLHttpRequest",
    })
  })

  it("states the timeout it waits for in a header", async () => {
    const t = new WebTransport("http://localhost")
    fetchMock.mockResolvedValue({
      status: 200,
      ok: true,
      text: async () => "{}",
    })

    await t.call("quick")
    await t.call("slow", {}, { timeoutMs: 16 * 60_000 })

    expect(fetchMock.mock.calls[0][1].headers).toMatchObject({
      "x-codeg-timeout-ms": "60000",
    })
    expect(fetchMock.mock.calls[1][1].headers).toMatchObject({
      "x-codeg-timeout-ms": String(16 * 60_000),
    })
  })

  /** A token typed to confirm one action: only that request carries it,
   *  and nothing keeps it. */
  it("sends a confirming token on that one call only, without storing it", async () => {
    const t = new WebTransport("http://localhost")
    fetchMock.mockResolvedValue({
      status: 200,
      ok: true,
      text: async () => "{}",
    })

    await t.call("relay_set_srn_enabled", {}, { authToken: "shared" })
    await t.call("relay_get_status")

    expect(fetchMock.mock.calls[0][1].headers).toMatchObject({
      Authorization: "Bearer shared",
    })
    expect(fetchMock.mock.calls[1][1].headers).toMatchObject({
      Authorization: "Bearer tok",
    })
    expect(localStorage.getItem("codeg_token")).toBe("tok")
  })

  /** A wrong typed token is the person's typo, not a lost session. */
  it("fails a confirming call the server refuses without signing the browser out", async () => {
    const t = new WebTransport("http://localhost")
    fetchMock.mockResolvedValueOnce(resp401())
    await expect(
      t.call("relay_set_srn_enabled", {}, { authToken: "wrong" })
    ).rejects.toMatchObject({ detail: "auth_token_rejected" })
    expect(t.getConnectionSnapshot()).toBe("connected")
    expect(localStorage.getItem("codeg_token")).toBe("tok")
  })

  it("classifies a 401 by its challenge: Codeg's → unauthorized, a proxy's → proxyUnauthorized", async () => {
    const codeg = new WebTransport("http://localhost")
    fetchMock.mockResolvedValueOnce(resp401())
    await expect(codeg.call("x")).rejects.toThrow("Unauthorized")
    expect(codeg.getConnectionSnapshot()).toBe("unauthorized")

    const proxied = new WebTransport("http://localhost")
    fetchMock.mockResolvedValueOnce(proxy401())
    await expect(proxied.call("x")).rejects.toThrow("Unauthorized")
    expect(proxied.getConnectionSnapshot()).toBe("proxyUnauthorized")
  })

  it("aborts the request when the caller cancels it, rejecting with the cancel, not a timeout", async () => {
    const t = new WebTransport("http://localhost")
    let requestSignal: AbortSignal | undefined
    fetchMock.mockImplementation(
      (_url: string, opts: { signal: AbortSignal }) =>
        new Promise((_resolve, reject) => {
          requestSignal = opts.signal
          opts.signal.addEventListener("abort", () =>
            reject(new DOMException("Aborted", "AbortError"))
          )
        })
    )
    const controller = new AbortController()
    const pending = t.call("extensions_logs", {}, { signal: controller.signal })
    const outcome = pending.catch((error: unknown) => error)
    await vi.advanceTimersByTimeAsync(0)
    expect(requestSignal?.aborted).toBe(false)

    controller.abort()
    const error = await outcome
    expect(requestSignal?.aborted).toBe(true)
    // The cancel's own reason, not "Request timed out".
    expect(error).toMatchObject({ name: "AbortError" })

    // Cancelled before it was sent: nothing is sent.
    const early = new AbortController()
    early.abort()
    await expect(
      t.call("extensions_logs", {}, { signal: early.signal })
    ).rejects.toMatchObject({ name: "AbortError" })
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })

  const answers = (body: string) => ({
    status: 200,
    ok: true,
    text: async () => body,
  })
  const failsWith = (status: number, error: unknown = null) => ({
    status,
    ok: false,
    headers: new Headers(),
    json: async () => error,
  })

  it("asks again for an answer that got lost, when told that it may", async () => {
    const t = new WebTransport("http://localhost")
    fetchMock
      .mockRejectedValueOnce(new TypeError("Failed to fetch"))
      // A proxy that did not reach the server.
      .mockResolvedValueOnce(failsWith(502))
      .mockResolvedValue(answers('"here"'))

    const answer = t.call("find", { id: 1 }, { untilAnswered: true })
    await vi.advanceTimersByTimeAsync(3_000)

    await expect(answer).resolves.toBe("here")
    expect(fetchMock).toHaveBeenCalledTimes(3)
    const bodies = fetchMock.mock.calls.map(([, init]) => init.body)
    expect(new Set(bodies)).toEqual(new Set(['{"id":1}']))
  })

  it.each([
    ["an error of its own", failsWith(500, { code: "x", message: "no" })],
    ["a command it does not know", failsWith(404)],
  ])("does not ask the server again after %s", async (_what, refusal) => {
    const t = new WebTransport("http://localhost")
    fetchMock.mockResolvedValue(refusal)

    await expect(
      t.call("find", {}, { untilAnswered: true })
    ).rejects.toBeTruthy()
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })

  it("never repeats a call that was not said to bear it", async () => {
    const t = new WebTransport("http://localhost")
    fetchMock.mockRejectedValue(new TypeError("Failed to fetch"))

    await expect(t.call("acp_prompt")).rejects.toBeInstanceOf(TypeError)
    await vi.advanceTimersByTimeAsync(60_000)
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })

  it("asks again at once over the new link, not when the old request runs out", async () => {
    const { t, ws } = connectReady()
    const asks: AbortSignal[] = []
    fetchMock.mockImplementation(
      async (url: string, opts: { signal: AbortSignal }) => {
        if (url.endsWith("/api/health")) return ok200()
        asks.push(opts.signal)
        return asks.length === 1 ? new Promise(() => {}) : answers('"here"')
      }
    )
    const answer = t.call("find", {}, { untilAnswered: true })
    await vi.advanceTimersByTimeAsync(0)

    ws.drop()
    await vi.advanceTimersByTimeAsync(1_000)
    lastWs().open()
    lastWs().ready()

    await expect(answer).resolves.toBe("here")
    expect(asks).toHaveLength(2)
    expect(asks[0].aborted).toBe(true)
    t.destroy()
  })

  it("gives a body that keeps coming in all its time, and one that stopped its limit", async () => {
    const t = new WebTransport("http://localhost")
    let body!: ReadableStreamDefaultController<Uint8Array>
    fetchMock.mockImplementation(
      async (_url: string, opts: { signal: AbortSignal }) => ({
        status: 200,
        ok: true,
        body: new ReadableStream<Uint8Array>({
          start(controller) {
            body = controller
            opts.signal.addEventListener("abort", () =>
              controller.error(new DOMException("Aborted", "AbortError"))
            )
          },
        }),
      })
    )
    const piece = (text: string) => body.enqueue(new TextEncoder().encode(text))

    const slow = t.call("history", {}, { timeoutMs: 1_000 })
    await vi.advanceTimersByTimeAsync(900)
    piece("[1,")
    await vi.advanceTimersByTimeAsync(900)
    piece("2,")
    await vi.advanceTimersByTimeAsync(900)
    piece("3]")
    body.close()
    await expect(slow).resolves.toEqual([1, 2, 3])

    const stopped = t
      .call("history", {}, { timeoutMs: 1_000 })
      .catch((error: unknown) => error)
    await vi.advanceTimersByTimeAsync(0)
    piece("[1,")
    await vi.advanceTimersByTimeAsync(1_000)
    // By its name a sender knows that the server may have the message.
    expect(await stopped).toMatchObject({
      name: "TimeoutError",
      message: "Request timed out",
    })
  })
})

describe("WebTransport retrying a call (CallOptions.retry)", () => {
  const ok = (body: unknown) => ({
    status: 200,
    ok: true,
    text: async () => JSON.stringify(body),
  })
  type Outcome = { value: unknown } | { error: unknown }
  const outcome = (p: Promise<unknown>): Promise<Outcome> =>
    p.then(
      (value) => ({ value }),
      (error: unknown) => ({ error })
    )

  it("sends a call that failed on the network again, with the same key", async () => {
    const t = new WebTransport("http://localhost")
    fetchMock
      .mockRejectedValueOnce(new TypeError("Failed to fetch"))
      .mockResolvedValueOnce({
        status: 502,
        ok: false,
        json: async () => {
          throw new SyntaxError("html")
        },
      })
      .mockResolvedValueOnce(ok({ done: true }))

    const call = t.call(
      "update_conversation_title",
      { conversationId: 1, title: "x" },
      { idempotencyKey: "k-1", retry: { attempts: 2 } }
    )
    await vi.advanceTimersByTimeAsync(2_100)
    expect(await call).toEqual({ done: true })
    expect(fetchMock).toHaveBeenCalledTimes(3)
    for (const [, init] of fetchMock.mock.calls) {
      expect(init.headers["X-Codeg-Idempotency-Key"]).toBe("k-1")
    }
  })

  it("gives up after its attempts, or once the result is no longer wanted", async () => {
    const t = new WebTransport("http://localhost")
    fetchMock.mockRejectedValue(new TypeError("Failed to fetch"))
    const spent = outcome(t.call("x", {}, { retry: { attempts: 1 } }))
    await vi.advanceTimersByTimeAsync(2_100)
    expect(String(((await spent) as { error: unknown }).error)).toContain(
      "Failed to fetch"
    )
    expect(fetchMock).toHaveBeenCalledTimes(2)

    fetchMock.mockClear()
    let wanted = true
    const dropped = outcome(
      t.call("x", {}, { retry: { attempts: 2, stillWanted: () => wanted } })
    )
    await vi.advanceTimersByTimeAsync(100)
    wanted = false
    await vi.advanceTimersByTimeAsync(2_100)
    expect("error" in (await dropped)).toBe(true)
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })

  it("does not send again what the server answered, or without retry", async () => {
    const t = new WebTransport("http://localhost")
    fetchMock.mockResolvedValue({
      status: 500,
      ok: false,
      json: async () => ({ code: "io_error", message: "disk" }),
    })
    const answered = outcome(t.call("x", {}, { retry: { attempts: 2 } }))
    await vi.advanceTimersByTimeAsync(2_100)
    expect(await answered).toEqual({
      error: { code: "io_error", message: "disk" },
    })
    expect(fetchMock).toHaveBeenCalledTimes(1)

    fetchMock.mockClear()
    fetchMock.mockRejectedValue(new TypeError("Failed to fetch"))
    const plain = outcome(t.call("x", {}, { timeoutMs: 1_000 }))
    await vi.advanceTimersByTimeAsync(2_100)
    expect("error" in (await plain)).toBe(true)
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })
})

describe("WebTransport answering from the head script's batch", () => {
  type BootWindow = { __CODEG_BOOT__?: unknown }
  function prime(answer: (cmd: string) => unknown) {
    ;(window as unknown as BootWindow).__CODEG_BOOT__ = {
      at: Date.now(),
      calls: BOOT_PREFETCH_CALLS,
      batch: Promise.resolve(BOOT_PREFETCH_CALLS.map(({ cmd }) => answer(cmd))),
    }
  }
  beforeEach(() => __resetPrimedCallsForTests())
  afterEach(() => {
    delete (window as unknown as BootWindow).__CODEG_BOOT__
    __resetPrimedCallsForTests()
  })
  const text = (body: unknown) => ({
    status: 200,
    ok: true,
    text: async () => JSON.stringify(body),
  })

  it("answers a primed call without a request, once", async () => {
    prime((cmd) => ({ s: 200, b: { from: "boot", cmd } }))
    const t = new WebTransport("http://localhost")
    fetchMock.mockResolvedValue(text({ from: "server" }))

    expect(await t.call("list_folder_groups", {})).toEqual({
      from: "boot",
      cmd: "list_folder_groups",
    })
    expect(fetchMock).not.toHaveBeenCalled()

    const again = t.call("list_folder_groups", {})
    await vi.advanceTimersByTimeAsync(10)
    expect(await again).toEqual({ from: "server" })
  })

  it("asks the server when the primed answer is not a success", async () => {
    prime(() => ({ s: 500, b: { code: "io_error", message: "disk" } }))
    const t = new WebTransport("http://localhost")
    fetchMock.mockResolvedValue(text([1]))

    const read = t.call("list_folder_groups", {})
    await vi.advanceTimersByTimeAsync(10)
    expect(await read).toEqual([1])
    expect(fetchMock.mock.calls[0][0]).toBe(
      "http://localhost/api/list_folder_groups"
    )
  })

  it("asks the server once the event socket is ready", async () => {
    prime((cmd) => ({ s: 200, b: cmd }))
    const { t } = connectReady()
    fetchMock.mockResolvedValue(text("server"))

    const read = t.call("list_opened_tabs")
    await vi.advanceTimersByTimeAsync(10)
    expect(await read).toBe("server")
  })
})

describe("WebTransport signed in through a proxy (no token)", () => {
  beforeEach(() => {
    localStorage.removeItem("codeg_token")
    localStorage.setItem("codeg_proxy_auth", "1")
  })

  it("opens the event socket without a token protocol", () => {
    const t = new WebTransport("http://localhost")
    t.eventStream()
    expect(MockWebSocket.instances).toHaveLength(1)
    expect(lastWs().protocols).toEqual(["codeg-events.v2", "codeg-events"])
  })

  it("calls the API without an Authorization header", async () => {
    const t = new WebTransport("http://localhost")
    fetchMock.mockResolvedValue({
      status: 200,
      ok: true,
      text: async () => "{}",
    })
    await t.call("list_things")
    const [, init] = fetchMock.mock.calls[0]
    expect(init.headers).not.toHaveProperty("Authorization")
  })

  it("probes health after a drop instead of declaring the session gone", async () => {
    const { t, ws } = connectReady()
    fetchMock.mockResolvedValue(ok200())
    await dropAndFailTheQuickRetry(ws)
    await vi.advanceTimersByTimeAsync(2000)
    expect(fetchMock).toHaveBeenCalled()
    expect(t.getConnectionSnapshot()).toBe("reconnecting")
  })

  it("treats any 401 as the proxy's: a reload is the only way back in", async () => {
    const { t, ws } = connectReady()
    fetchMock.mockResolvedValue(resp401())
    await dropAndFailTheQuickRetry(ws)
    await vi.advanceTimersByTimeAsync(2000)
    expect(t.getConnectionSnapshot()).toBe("proxyUnauthorized")
  })
})

// A browser that opens the workspace directly (a bookmark, a restored tab)
// holds neither a token nor the proxy mark, though a proxy in front of the
// server may already vouch for it: HTTP calls then succeed without either,
// so only asking the server can tell whether to open the event socket.
describe("WebTransport opened without any credential", () => {
  beforeEach(() => {
    localStorage.removeItem("codeg_token")
    localStorage.removeItem("codeg_proxy_auth")
  })

  it("asks the server, and opens the socket once a proxy admits the browser", async () => {
    fetchMock.mockResolvedValue(ok200())
    const t = new WebTransport("http://localhost")
    const handler = vi.fn()
    let resolved = false
    const subscribed = t.subscribe("folders", handler).then(() => {
      resolved = true
    })
    await vi.advanceTimersByTimeAsync(0)

    const [url, init] = fetchMock.mock.calls[0]
    expect(url).toBe("/api/health")
    expect(init.headers).not.toHaveProperty("Authorization")
    expect(localStorage.getItem("codeg_proxy_auth")).toBe("1")
    expect(MockWebSocket.instances).toHaveLength(1)
    expect(lastWs().protocols).toEqual(["codeg-events.v2", "codeg-events"])

    // subscribe() still resolves only once the server-side receiver is in.
    lastWs().open()
    await vi.advanceTimersByTimeAsync(0)
    expect(resolved).toBe(false)
    lastWs().ready()
    await subscribed
    expect(resolved).toBe(true)
    lastWs().onmessage?.({
      data: JSON.stringify({ channel: "folders", payload: 1 }),
    })
    expect(handler).toHaveBeenCalledWith(1)
  })

  it("changes nothing when the server wants a token, and asks only once", async () => {
    fetchMock.mockResolvedValue(resp401())
    const t = new WebTransport("http://localhost")
    t.eventStream()
    await vi.advanceTimersByTimeAsync(0)
    await t.subscribe("folders", () => {})
    await vi.advanceTimersByTimeAsync(60_000)

    expect(fetchMock).toHaveBeenCalledTimes(1)
    expect(MockWebSocket.instances).toHaveLength(0)
    // No dialog: on the login page there is nothing to sign back in to.
    expect(t.getConnectionSnapshot()).toBe("connected")
    expect(localStorage.getItem("codeg_proxy_auth")).toBeNull()
  })

  it("asks again, quietly, while the server cannot be reached", async () => {
    fetchMock
      .mockRejectedValueOnce(new TypeError("Failed to fetch"))
      .mockResolvedValue(ok200())
    const t = new WebTransport("http://localhost")
    t.eventStream()
    await vi.advanceTimersByTimeAsync(0)
    expect(MockWebSocket.instances).toHaveLength(0)
    expect(t.getConnectionSnapshot()).toBe("connected")

    await vi.advanceTimersByTimeAsync(1000)
    expect(fetchMock).toHaveBeenCalledTimes(2)
    expect(MockWebSocket.instances).toHaveLength(1)
  })

  it("stops asking once destroyed", async () => {
    fetchMock.mockRejectedValue(new TypeError("Failed to fetch"))
    const t = new WebTransport("http://localhost")
    t.eventStream()
    await vi.advanceTimersByTimeAsync(0)
    t.destroy()
    await vi.advanceTimersByTimeAsync(60_000)
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })
})

describe("WebTransport nudge", () => {
  it("nudge() keeps a socket that answers the ping", async () => {
    const { t, ws } = connectReady()
    fetchMock.mockResolvedValue(ok200())

    vi.setSystemTime(Date.now() + 60_000)
    t.nudge()
    await vi.advanceTimersByTimeAsync(300)
    ws.onmessage?.({ data: JSON.stringify({ type: "pong" }) })
    await vi.advanceTimersByTimeAsync(5_000)

    expect(fetchMock).not.toHaveBeenCalled()
    expect(lastWs()).toBe(ws)
    expect(t.getConnectionSnapshot()).toBe("connected")
    t.destroy()
  })

  it("nudge() immediately probes when already reconnecting and ignores unauthorized", async () => {
    const { t, ws } = connectReady()
    fetchMock.mockResolvedValue(ok200())

    ws.drop()
    t.nudge()
    await vi.advanceTimersByTimeAsync(0)
    expect(fetchMock).toHaveBeenCalledTimes(1)

    t.markUnauthorized()
    fetchMock.mockClear()
    t.nudge()
    await vi.advanceTimersByTimeAsync(0)
    expect(fetchMock).not.toHaveBeenCalled()
    t.destroy()
  })
})

describe("WebTransport on protocol v2", () => {
  function zlibFrame(value: unknown): ArrayBuffer {
    const stream = deflateSync(Buffer.from(JSON.stringify(value), "utf8"))
    const out = new Uint8Array(stream.length + 1)
    out[0] = 0x01
    out.set(stream, 1)
    return out.buffer
  }

  it("offers v2, reads compressed frames, and keeps their order with text", async () => {
    const t = new WebTransport("http://localhost")
    const seen: unknown[] = []
    const subscribed = t.subscribe<number>("numbers", (n) => seen.push(n))
    const ws = lastWs()
    expect(ws.protocols?.slice(0, 2)).toEqual([
      "codeg-events.v2",
      "codeg-events",
    ])
    expect(ws.binaryType).toBe("arraybuffer")
    ws.protocol = "codeg-events.v2"
    ws.open()
    ws.ready()
    await subscribed
    expect(t.usesProtocolV2()).toBe(true)

    ws.onmessage?.({ data: zlibFrame({ channel: "numbers", payload: 1 }) })
    ws.onmessage?.({
      data: JSON.stringify({ channel: "numbers", payload: 2 }),
    })
    ws.onmessage?.({ data: zlibFrame({ channel: "numbers", payload: 3 }) })
    await vi.waitFor(() => expect(seen).toEqual([1, 2, 3]))
    t.destroy()
  })

  it("stays on v1 with a server that selects it", () => {
    const { t } = connectReady()
    expect(t.usesProtocolV2()).toBe(false)
    t.destroy()
  })

  it("asks for the slim snapshot shape on attach (fork, wire 2)", () => {
    const { t, ws } = connectReady()
    t.eventStream().attach(
      "c1",
      {},
      {
        onSnapshot: () => {},
        onReplay: () => {},
        onEvent: () => {},
        onDetached: () => {},
      }
    )
    const attach = ws.sent
      .map((text) => JSON.parse(text))
      .find((frame) => frame.action === "attach")
    expect(attach).toMatchObject({ connection_id: "c1", wire: 2 })
    t.destroy()
  })
})

describe("WebTransport while the device token is exchanged", () => {
  afterEach(() => {
    pendingExchange.current = null
  })

  it("starts the ready bound only once the exchange settles", async () => {
    let settle!: () => void
    pendingExchange.current = new Promise<void>((resolve) => {
      settle = () => {
        pendingExchange.current = null
        resolve()
      }
    })
    const t = new WebTransport("http://localhost")
    let subscribed = false
    void t
      .subscribe("evt", () => {})
      .then(() => {
        subscribed = true
      })

    // Longer than the ready bound: still waiting, and no socket yet.
    await vi.advanceTimersByTimeAsync(10_000)
    expect(MockWebSocket.instances).toHaveLength(0)
    expect(subscribed).toBe(false)

    settle()
    await vi.advanceTimersByTimeAsync(0)
    const ws = lastWs()
    expect(ws).toBeDefined()
    await vi.advanceTimersByTimeAsync(4_000)
    expect(subscribed).toBe(false)

    ws.open()
    ws.ready()
    await vi.advanceTimersByTimeAsync(0)
    expect(subscribed).toBe(true)
    t.destroy()
  })
})
