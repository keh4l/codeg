use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket};
use axum::{
    extract::{Extension, WebSocketUpgrade},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use futures_util::{Sink, SinkExt, StreamExt};
use serde::Serialize;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::auth::{unauthorized, AuthKind};
use super::direct_devices::{DeviceConnection, DirectDevices};
use super::event_bridge::{emit_event, EventEmitter, WebEvent};
use super::relay_guard::RequestChannel;
use super::shutdown::ShutdownSignal;
use super::ws_attach::{self, ClientMsg, DetachReason, ServerMsg, OUTBOUND_CAPACITY};
use super::ws_coalesce;
use super::ws_frame::{self, Codec};
use crate::app_state::AppState;
use crate::driver::shell::AGENT_EVENT_CHANNEL;

/// Announces a change in the number of direct-access browsers (live event
/// sockets on the web service, relay tunnels not counted). Payload:
/// [`DirectClients`]. A count and nothing else, so it is fine on the web
/// broadcaster too.
pub const WEB_SERVICE_CLIENTS_CHANGED_EVENT: &str = "web-service://clients-changed";

/// Events a socket that came in through a relay is not sent. A pairing
/// approval carries the code the person at this computer compares, and the
/// new device's name and user agent: a device paired over a relay does not
/// decide approvals (the `relay_*` routes are refused through a relay), so
/// it has no business seeing them. Nor the direct-access pairing: its code
/// lets a device ask to come in, and its approvals are the same business.
/// Prefixes of event names.
const RELAY_HIDDEN_EVENTS: &[&str] = &["relay://approval-", "direct-pairing://"];

/// Events a direct-access device's own socket is not sent: the direct-access
/// pairing code, which lets another device ask to come in. The approvals are
/// sent, as the relay's are: a browser signed in as a device shows them, and
/// answering one takes the shared token (`direct_devices_decide_approval`).
const DEVICE_HIDDEN_EVENTS: &[&str] = &["direct-pairing://code"];

/// Whether `event` is kept from a socket that came in through `channel`
/// (`device`: signed in with a direct-access device's own token).
fn hidden_from(channel: RequestChannel, device: bool, event: &str) -> bool {
    let hidden: &[&str] = if channel == RequestChannel::Relay {
        RELAY_HIDDEN_EVENTS
    } else if device {
        DEVICE_HIDDEN_EVENTS
    } else {
        &[]
    };
    hidden.iter().any(|prefix| event.starts_with(prefix))
}

/// The transcript events a client reads of connections it is not attached to:
/// a request of a sub-agent nobody opened marks its conversation's row and is
/// announced, and an agent may ask something as it starts, before the client
/// that started it is attached. What other clients' connections ask, a client
/// leaves alone. Everything else goes to the sockets attached to the connection.
const UNATTACHED_AGENT_EVENTS: &[&str] =
    &["request.open", "request.resolved", "request.withdrawn"];

/// Whether `event` is a piece of a transcript this socket is not showing: a
/// client shows a connection's transcript only while attached to it, and
/// loads the snapshot again once the attach is answered, so what is held
/// back before that leaves no gap.
fn is_unshown_transcript(
    event: &WebEvent,
    subscriptions: &HashMap<String, ActiveSubscription>,
) -> bool {
    if event.channel != AGENT_EVENT_CHANNEL {
        return false;
    }
    let field = |name: &str| event.payload.get(name).and_then(|value| value.as_str());
    if field("type").is_some_and(|kind| UNATTACHED_AGENT_EVENTS.contains(&kind)) {
        return false;
    }
    let connection = field("connection_id");
    !subscriptions
        .values()
        .any(|sub| Some(sub.connection_id.as_str()) == connection)
}

/// How many browsers are connected through direct access.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DirectClients {
    pub online: usize,
}

/// Live direct-access event sockets, process-wide: on the desktop the web
/// service may stop and start again, and codeg-server has just the one.
/// A mutex rather than an atomic so the announcements go out in the order
/// the count changed.
static DIRECT_CLIENTS: Mutex<usize> = Mutex::new(0);

fn direct_client_count() -> MutexGuard<'static, usize> {
    DIRECT_CLIENTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// The number of direct-access browsers connected right now.
pub fn direct_clients() -> DirectClients {
    DirectClients {
        online: *direct_client_count(),
    }
}

/// Counts one direct-access event socket for as long as it lives.
struct DirectClientGuard {
    emitter: EventEmitter,
}

impl DirectClientGuard {
    fn new(emitter: EventEmitter) -> Self {
        let mut count = direct_client_count();
        *count += 1;
        announce_direct_clients(&emitter, *count);
        drop(count);
        Self { emitter }
    }
}

impl Drop for DirectClientGuard {
    fn drop(&mut self) {
        let mut count = direct_client_count();
        *count = count.saturating_sub(1);
        announce_direct_clients(&self.emitter, *count);
    }
}

fn announce_direct_clients(emitter: &EventEmitter, online: usize) {
    emit_event(
        emitter,
        WEB_SERVICE_CLIENTS_CHANGED_EVENT,
        DirectClients { online },
    );
}

/// One entry per live attach subscription. The `epoch` is the per-WS-session
/// monotonic counter assigned at spawn time; it threads through the cleanup
/// channel so a stale exit signal from a now-replaced handle cannot
/// accidentally remove the fresh handle. See the `cleanup_tx` comment in
/// `handle_ws_connection` for full rationale.
struct ActiveSubscription {
    /// The connection attached to.
    connection_id: String,
    handle: JoinHandle<()>,
    epoch: u64,
}

/// Apply a forwarder self-cleanup signal: remove the handle for `sub_id`
/// only if the stored epoch matches `signal_epoch`. Extracted from the
/// select! branch so the epoch-matching invariant has a unit test.
fn apply_cleanup_signal(
    subscriptions: &mut HashMap<String, ActiveSubscription>,
    sub_id: &str,
    signal_epoch: u64,
) {
    if let Some(sub) = subscriptions.get(sub_id) {
        if sub.epoch == signal_epoch {
            subscriptions.remove(sub_id);
        }
    }
}

// MUST match `WS_READY_CHANNEL` in `src/lib/transport/constants.ts`.
// Drift between the two values silently breaks the handshake (the client
// keeps waiting and falls back to the timeout warning path after 5 s).
//
// Phase 1: kept active in parallel with the new attach protocol so existing
// clients (web / remote desktop) continue to work while transports migrate.
// Phase 4 will retire this channel.
const WS_READY_CHANNEL: &str = "__ready__";

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    Extension(state): Extension<Arc<AppState>>,
    Extension(shutdown_signal): Extension<Arc<ShutdownSignal>>,
    channel: Option<Extension<RequestChannel>>,
    auth: Option<Extension<AuthKind>>,
) -> Response {
    // Every router inserts the channel; a bare router (tests) is direct.
    let channel = channel.map_or(RequestChannel::Direct, |Extension(channel)| channel);
    // A direct-access device's socket is let in only once its row is marked
    // as seen (none left to mark: it was removed), and stays registered
    // under the device so removing it closes the socket.
    let device = match auth.and_then(|Extension(kind)| kind.device_id()) {
        None => None,
        Some(id) => match DirectDevices::global()
            .admit_connection(&state.db.conn, id)
            .await
        {
            Ok(Some(connection)) => Some(connection),
            Ok(None) => return unauthorized("Invalid or missing token"),
            Err(err) => {
                tracing::warn!("[WS][WARN] could not record a direct device's socket: {err}");
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Authentication is temporarily unavailable",
                )
                    .into_response();
            }
        },
    };
    // Fork: a client that offers `codeg-events.v2` gets large frames
    // compressed and split (`ws_frame`); the server's list is in preference
    // order, so v2 wins when both are offered.
    let ws = ws.protocols([
        ws_frame::WS_EVENT_PROTOCOL_V2,
        super::auth::WS_EVENT_PROTOCOL,
    ]);
    let codec = Codec::from_selected(ws.selected_protocol().and_then(|p| p.to_str().ok()));
    ws.on_upgrade(move |socket| {
        handle_ws_connection(socket, state, shutdown_signal, codec, channel, device)
    })
    .into_response()
}

/// A WebSocket protocol-level ping goes out this often (fork). Browsers answer
/// it on their own, even from a throttled background tab, so it proves the
/// client is there without any page code running.
const SERVER_PING_INTERVAL: Duration = Duration::from_secs(30);

/// Close a socket the client has sent nothing on — no message, no pong — for
/// this long (fork). Frees the forwarders of a half-open socket (a laptop
/// that slept, a phone that changed networks) instead of feeding it forever.
const CLIENT_SILENCE_LIMIT: Duration = Duration::from_secs(90);

/// Capacity of the control lane. Pongs and shutdown detaches only; a full lane
/// means a pong is already waiting, so dropping another loses nothing.
const CONTROL_CAPACITY: usize = 64;

/// A frame for the writer's control lane, written ahead of queued data.
enum Control {
    Msg(ServerMsg),
    /// Write a close frame and stop.
    Close,
}

/// When the client last sent anything, as milliseconds since the socket
/// opened. Shared by the reader (which records) and the writer (which closes a
/// silent socket).
struct LastHeard {
    // tokio's clock, so paused-time tests can drive it.
    opened: tokio::time::Instant,
    ms: AtomicU64,
}

impl LastHeard {
    fn new() -> Self {
        Self {
            opened: tokio::time::Instant::now(),
            ms: AtomicU64::new(0),
        }
    }

    fn touch(&self) {
        self.ms
            .store(self.opened.elapsed().as_millis() as u64, Ordering::Relaxed);
    }

    fn silent_for(&self) -> Duration {
        self.opened
            .elapsed()
            .saturating_sub(Duration::from_millis(self.ms.load(Ordering::Relaxed)))
    }
}

/// One WebSocket client: a reader (this task) and a writer task (fork).
///
/// They used to be one loop that both read the socket and wrote it, so a
/// large frame being written stopped the reading — a ping waited behind a
/// snapshot that, over a slow link, takes longer to send than the client's
/// pong deadline, and the client tore the socket down and asked for the
/// snapshot again. Now the reader never waits on a write: it answers pings
/// through the writer's control lane, which is written ahead of queued data,
/// and an attach's snapshot or replay is queued by its own forwarder.
async fn handle_ws_connection(
    mut socket: WebSocket,
    state: Arc<AppState>,
    shutdown_signal: Arc<ShutdownSignal>,
    codec: Codec,
    channel: RequestChannel,
    device: Option<DeviceConnection<'static>>,
) {
    // Late handshake guard: if shutdown already fired before this task
    // even started, exit before subscribing to anything else.
    if shutdown_signal.is_triggered() {
        let _ = socket.send(Message::Close(None)).await;
        return;
    }

    // Fires when the device this socket belongs to is removed. `device`
    // stays registered until this function returns.
    let removed = device.as_ref().map(DeviceConnection::closed);

    // Counted until this function returns, however it returns.
    let _direct_client =
        (channel == RequestChannel::Direct).then(|| DirectClientGuard::new(state.emitter.clone()));

    // Legacy global firehose subscriber. Removed in Phase 4 once all
    // transports use the attach protocol.
    let global_rx = state.event_broadcaster.subscribe();

    // Data lane: per-attach forwarders push their snapshot/replay and then
    // `Event`/`Detached` frames here; the writer drains it.
    let (outbound_tx, outbound_rx) = mpsc::channel::<ServerMsg>(OUTBOUND_CAPACITY);
    // Control lane: pongs and shutdown, written before anything queued above.
    let (control_tx, control_rx) = mpsc::channel::<Control>(CONTROL_CAPACITY);

    // Cleanup channel: forwarders signal `(subscription_id, epoch)` here
    // when they self-exit (lagged / channel closed) so the reader drops
    // the now-completed `JoinHandle` from `subscriptions`. Without this,
    // dead handles would sit in the map until socket close. Sized at
    // OUTBOUND_CAPACITY which comfortably covers a burst of simultaneous
    // forwarder exits; on overflow the forwarder's `try_send` no-ops and
    // the socket-close drain still reaps everything.
    //
    // The epoch is what makes the cleanup race-free. `JoinHandle::is_finished()`
    // looked tempting but is racy on multi-threaded Tokio — the cleanup
    // signal can land before the runtime has marked the JoinHandle's slot
    // finished. Instead, each Attach allocates a fresh u64 epoch (monotonic
    // per WS session) and stores it alongside the handle. The cleanup
    // branch only removes when the stored epoch matches the signal's
    // epoch — re-attaching with the same subscription_id stamps a new
    // epoch so any stale signal from the previous handle becomes a no-op.
    let (cleanup_tx, cleanup_rx) = mpsc::channel::<(String, u64)>(OUTBOUND_CAPACITY);

    // Track active attach subscriptions on this socket so a `detach`
    // message can abort the matching forwarder task and so we can clean
    // them all up on socket close. Each entry stores the forwarder's
    // epoch (see cleanup channel above) alongside the JoinHandle.
    let subscriptions: Arc<Mutex<HashMap<String, ActiveSubscription>>> =
        Arc::new(Mutex::new(HashMap::new()));
    let mut next_epoch: u64 = 0;
    // Whether this socket asked for `wire: 2` on an attach (fork): its
    // `agent://event` frames then carry images by reference and finished tool
    // calls' long bodies shortened (`web::body_caps::slim_agent_event`).
    let wire2 = Arc::new(AtomicBool::new(false));

    // Server→client ready handshake (legacy `__ready__` frame). Phase 1
    // keeps this so unmigrated transports still gate `acp_connect` on the
    // server-side receiver being subscribed. New attach-protocol clients
    // ignore this frame (channel name doesn't match any attach payload).
    let ready_payload = serde_json::json!({
        "channel": WS_READY_CHANNEL,
        "payload": null,
    });
    match serde_json::to_string(&ready_payload) {
        Ok(text) => {
            if let Err(e) = socket.send(Message::Text(text.into())).await {
                tracing::warn!("[WS][WARN] failed to send __ready__ frame: {e}");
                return;
            }
        }
        Err(e) => {
            tracing::warn!("[WS][WARN] failed to serialize __ready__ frame: {e}");
            return;
        }
    }

    let (sink, mut stream) = socket.split();
    let last_heard = Arc::new(LastHeard::new());
    let mut writer = tokio::spawn(run_writer(
        sink,
        control_rx,
        outbound_rx,
        global_rx,
        cleanup_rx,
        Arc::clone(&subscriptions),
        Arc::clone(&last_heard),
        SERVER_PING_INTERVAL,
        CLIENT_SILENCE_LIMIT,
        codec,
        Audience {
            channel,
            device: device.is_some(),
        },
        Arc::clone(&wire2),
    ));
    let mut writer_done = false;

    loop {
        tokio::select! {
            // Server-initiated shutdown: notify any active attach
            // subscriptions before closing so the client can decide
            // whether to retry on the next reconnect.
            _ = shutdown_signal.wait() => {
                let ids: Vec<String> = subscriptions
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .keys()
                    .cloned()
                    .collect();
                for sub_id in ids {
                    let frame = ServerMsg::Detached {
                        subscription_id: sub_id,
                        reason: DetachReason::ServerShutdown,
                    };
                    let _ = control_tx.send(Control::Msg(frame)).await;
                }
                let _ = control_tx.send(Control::Close).await;
                break;
            }

            // The writer stopped: the socket is gone, or it closed a silent one.
            _ = &mut writer => {
                writer_done = true;
                break;
            }

            // The device was removed (here, or found gone by the recheck):
            // its credential no longer counts, so neither does this socket.
            // The client's reconnect then meets a 401 and goes to the login.
            _ = async {
                match &removed {
                    Some(removed) => removed.cancelled().await,
                    None => std::future::pending::<()>().await,
                }
            } => {
                let _ = control_tx.send(Control::Close).await;
                break;
            }

            // Client-→-server messages. Text frames are parsed as
            // `ClientMsg`; every frame, pongs included, counts as the client
            // being there.
            msg = stream.next() => {
                match msg {
                    Some(Ok(message)) => {
                        last_heard.touch();
                        match message {
                            Message::Text(text) => match serde_json::from_str::<ClientMsg>(&text) {
                                Ok(cmsg) => {
                                    handle_client_msg(
                                        cmsg,
                                        &state,
                                        &outbound_tx,
                                        &control_tx,
                                        &cleanup_tx,
                                        &subscriptions,
                                        &mut next_epoch,
                                        &wire2,
                                    )
                                    .await;
                                }
                                Err(e) => {
                                    tracing::warn!("[WS][WARN] malformed client message: {e}");
                                }
                            },
                            Message::Close(_) => break,
                            // Binary / ping / pong: nothing to do beyond the
                            // liveness stamp (axum answers pings itself).
                            _ => {}
                        }
                    }
                    _ => break,
                }
            }
        }
    }

    // Cleanup: abort all active forwarder tasks. Their broadcast receivers
    // will be dropped, freeing the per-connection broadcaster slot.
    let leftover: Vec<ActiveSubscription> = subscriptions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .drain()
        .map(|(_, sub)| sub)
        .collect();
    for sub in leftover {
        sub.handle.abort();
    }
    // With every sender gone the writer drains what is queued (the shutdown
    // detaches and close, if any) and stops; give it a moment, then stop it.
    drop(control_tx);
    drop(outbound_tx);
    drop(cleanup_tx);
    if !writer_done
        && tokio::time::timeout(Duration::from_secs(2), &mut writer)
            .await
            .is_err()
    {
        writer.abort();
    }
}

/// Who a socket's firehose events go to, for [`hidden_from`].
#[derive(Clone, Copy)]
struct Audience {
    channel: RequestChannel,
    /// Signed in with a direct-access device's own token.
    device: bool,
}

/// What this socket is not to see of the global broadcast: events hidden
/// from its channel or device, and transcript events of connections it is not
/// attached to.
fn kept_back(
    event: &WebEvent,
    audience: Audience,
    subscriptions: &Mutex<HashMap<String, ActiveSubscription>>,
) -> bool {
    if hidden_from(audience.channel, audience.device, &event.channel) {
        return true;
    }
    let subscriptions = subscriptions
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    is_unshown_transcript(event, &subscriptions)
}

/// The socket's only writer (fork). Control frames go first; then queued
/// attach frames and the legacy firehose, fairly; a protocol ping every
/// `ping_every`; and the socket is closed once the client has been silent for
/// `silence_limit`. Returns when the socket is gone, on `Control::Close`, or
/// when both lanes have no senders left. Frames are written in `codec`; a v2
/// frame split into parts lets queued control frames through between parts.
#[allow(clippy::too_many_arguments)]
async fn run_writer<S>(
    mut sink: S,
    mut control_rx: mpsc::Receiver<Control>,
    mut outbound_rx: mpsc::Receiver<ServerMsg>,
    mut global_rx: tokio::sync::broadcast::Receiver<super::event_bridge::WebEvent>,
    mut cleanup_rx: mpsc::Receiver<(String, u64)>,
    subscriptions: Arc<Mutex<HashMap<String, ActiveSubscription>>>,
    last_heard: Arc<LastHeard>,
    ping_every: Duration,
    silence_limit: Duration,
    codec: Codec,
    audience: Audience,
    wire2: Arc<AtomicBool>,
) where
    S: Sink<Message> + Unpin,
{
    let mut ping = tokio::time::interval_at(tokio::time::Instant::now() + ping_every, ping_every);
    ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut outbound_open = true;
    // Fork: streamed text on `agent://event` is merged per socket the same
    // way the attach stream merges `content_delta` (`ws_coalesce`).
    let coalesce = ws_attach::default_coalesce_window();
    let mut held: Option<HeldAppend> = None;
    let mut last_sent: Option<tokio::time::Instant> = None;

    loop {
        // Everything on the control lane goes before anything else.
        loop {
            match control_rx.try_recv() {
                Ok(control) => {
                    if !flush_held(&mut sink, &mut held, codec, &mut control_rx).await {
                        return;
                    }
                    if !write_control(&mut sink, control, codec).await {
                        return;
                    }
                }
                Err(mpsc::error::TryRecvError::Empty) => break,
                Err(mpsc::error::TryRecvError::Disconnected) => return,
            }
        }

        let flush_at = held.as_ref().map(|(_, at)| *at);
        tokio::select! {
            control = control_rx.recv() => match control {
                Some(control) => {
                    if !flush_held(&mut sink, &mut held, codec, &mut control_rx).await {
                        return;
                    }
                    if !write_control(&mut sink, control, codec).await {
                        return;
                    }
                }
                None => return,
            },

            outgoing = outbound_rx.recv(), if outbound_open => match outgoing {
                Some(msg) => {
                    if !flush_held(&mut sink, &mut held, codec, &mut control_rx).await {
                        return;
                    }
                    if let Some(text) = serialize_server_msg(msg) {
                        if !write_data(&mut sink, text, codec, &mut control_rx).await {
                            return;
                        }
                    }
                }
                None => outbound_open = false,
            },

            // Held streamed text goes out when its window closes.
            _ = tokio::time::sleep_until(flush_at.unwrap_or_else(tokio::time::Instant::now)), if flush_at.is_some() => {
                if held.is_none() {
                    continue;
                }
                if !flush_held(&mut sink, &mut held, codec, &mut control_rx).await {
                    return;
                }
                last_sent = Some(tokio::time::Instant::now());
            },

            // Forwarder self-cleanup: a per-attach task that exited (Lagged
            // or broadcast Closed) reports `(sub_id, epoch)` so we can
            // drop the dead JoinHandle. The epoch match guarantees we
            // only remove the handle the signal was actually for —
            // a re-attach between the dead forwarder's exit and this
            // recv would have stamped a new epoch, making the stale
            // signal a no-op.
            cleanup = cleanup_rx.recv() => {
                let Some((sub_id, signal_epoch)) = cleanup else {
                    return;
                };
                // A connection that ended may have its last words waiting
                // in the broadcast: they go out while it still counts as
                // attached.
                if !flush_held(&mut sink, &mut held, codec, &mut control_rx).await {
                    return;
                }
                let mut sent = true;
                for _ in 0..global_rx.len() {
                    sent = match global_rx.try_recv() {
                        Ok(event) if kept_back(&event, audience, &subscriptions) => true,
                        Ok(event) => {
                            forward_global(
                                &mut sink,
                                &event,
                                wire2.load(Ordering::Relaxed),
                                coalesce,
                                &mut held,
                                &mut last_sent,
                                codec,
                                &mut control_rx,
                            )
                            .await
                        }
                        Err(tokio::sync::broadcast::error::TryRecvError::Lagged(missed)) => {
                            tracing::warn!(
                                "[WS][WARN] a socket fell {missed} events behind; closing it to resync"
                            );
                            let _ = sink.send(Message::Close(None)).await;
                            false
                        }
                        Err(_) => break,
                    };
                    if !sent {
                        break;
                    }
                }
                if sent {
                    sent = flush_held(&mut sink, &mut held, codec, &mut control_rx).await;
                }
                if !sent {
                    return;
                }
                apply_cleanup_signal(
                    &mut subscriptions
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner),
                    &sub_id,
                    signal_epoch,
                );
            },

            // Legacy global firehose. Forwarded as-is (uses the old
            // `WebEvent { channel, payload }` shape, not the attach
            // protocol's `ServerMsg`).
            result = global_rx.recv() => match result {
                Ok(event) if kept_back(&event, audience, &subscriptions) => {}
                Ok(event) => {
                    if !forward_global(
                        &mut sink,
                        &event,
                        wire2.load(Ordering::Relaxed),
                        coalesce,
                        &mut held,
                        &mut last_sent,
                        codec,
                        &mut control_rx,
                    )
                    .await
                    {
                        return;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(missed)) => {
                    tracing::warn!(
                        "[WS][WARN] a socket fell {missed} events behind; closing it to resync"
                    );
                    let _ = sink.send(Message::Close(None)).await;
                    return;
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            },

            _ = ping.tick() => {
                if last_heard.silent_for() >= silence_limit {
                    tracing::info!(
                        "[WS] closing a socket silent for {}s",
                        last_heard.silent_for().as_secs()
                    );
                    let _ = sink.send(Message::Close(None)).await;
                    return;
                }
                if sink.send(Message::Ping(Default::default())).await.is_err() {
                    return;
                }
            }
        }
    }
}

/// Streamed text held back for merging on this socket (`ws_coalesce::AppendRun`)
/// and the instant it must go out.
type HeldAppend = (ws_coalesce::AppendRun, tokio::time::Instant);

/// Send whatever streamed text is held as one `agent://event` frame. `false`
/// once the socket is gone.
async fn flush_held<S>(
    sink: &mut S,
    held: &mut Option<HeldAppend>,
    codec: Codec,
    control_rx: &mut mpsc::Receiver<Control>,
) -> bool
where
    S: Sink<Message> + Unpin,
{
    let Some((run, _)) = held.take() else {
        return true;
    };
    let frame = serde_json::json!({
        "channel": AGENT_EVENT_CHANNEL,
        "payload": run.finish(),
    });
    match serde_json::to_string(&frame) {
        Ok(text) => write_data(sink, text, codec, control_rx).await,
        Err(_) => true,
    }
}

/// Send one global event (fork): merged with the text held before it when it
/// continues that run, sent after the held text otherwise; streamed text
/// arriving within `coalesce` of the last frame is held for the next one.
/// `false` once the socket is gone.
#[allow(clippy::too_many_arguments)]
async fn forward_global<S>(
    sink: &mut S,
    event: &super::event_bridge::WebEvent,
    wire2: bool,
    coalesce: Duration,
    held: &mut Option<HeldAppend>,
    last_sent: &mut Option<tokio::time::Instant>,
    codec: Codec,
    control_rx: &mut mpsc::Receiver<Control>,
) -> bool
where
    S: Sink<Message> + Unpin,
{
    let now = tokio::time::Instant::now();
    if event.channel == AGENT_EVENT_CHANNEL {
        if let Some((run, _)) = held.as_mut() {
            if run.try_push(&event.payload) {
                return true;
            }
        }
    }
    if held.is_some() {
        if !flush_held(sink, held, codec, control_rx).await {
            return false;
        }
        *last_sent = Some(now);
    }
    if event.channel == AGENT_EVENT_CHANNEL && !coalesce.is_zero() {
        let quiet = last_sent.is_none_or(|at| now.duration_since(at) >= coalesce);
        if !quiet {
            if let Some(run) = ws_coalesce::AppendRun::new(&event.payload) {
                let at = last_sent.map_or(now, |at| at + coalesce);
                *held = Some((run, at));
                return true;
            }
        }
    }
    if let Some(msg) = serialize_web_event(event, wire2) {
        if !write_data(sink, msg, codec, control_rx).await {
            return false;
        }
        *last_sent = Some(tokio::time::Instant::now());
    }
    true
}

/// Write one control-lane item. `false` means stop: the socket is gone or the
/// item was a close.
async fn write_control<S>(sink: &mut S, control: Control, codec: Codec) -> bool
where
    S: Sink<Message> + Unpin,
{
    match control {
        Control::Msg(msg) => match serialize_server_msg(msg) {
            Some(text) => {
                for message in ws_frame::encode(text, codec).await {
                    if sink.send(message).await.is_err() {
                        return false;
                    }
                }
                true
            }
            None => true,
        },
        Control::Close => {
            let _ = sink.send(Message::Close(None)).await;
            false
        }
    }
}

/// Write one data frame in `codec`. Between the parts of a split frame, control
/// frames already queued go out first, so a pong never waits for the rest of
/// a large frame. `false` once the socket is gone or a close was written.
async fn write_data<S>(
    sink: &mut S,
    text: String,
    codec: Codec,
    control_rx: &mut mpsc::Receiver<Control>,
) -> bool
where
    S: Sink<Message> + Unpin,
{
    for (i, message) in ws_frame::encode(text, codec).await.into_iter().enumerate() {
        if i > 0 {
            while let Ok(control) = control_rx.try_recv() {
                if !write_control(sink, control, codec).await {
                    return false;
                }
            }
        }
        if sink.send(message).await.is_err() {
            return false;
        }
    }
    true
}

/// A global event's JSON, slimmed for a `wire: 2` socket when it is a
/// transcript event with an inline image or a finished tool call's long body
/// (fork, `web::body_caps::slim_agent_event`).
fn serialize_web_event(event: &super::event_bridge::WebEvent, wire2: bool) -> Option<String> {
    if wire2
        && event.channel == AGENT_EVENT_CHANNEL
        && super::body_caps::agent_event_needs_slimming(&event.payload)
    {
        if let Some(store) = super::blob_store::global() {
            let mut payload = (*event.payload).clone();
            super::body_caps::slim_agent_event(&mut payload, store);
            let slim = serde_json::json!({ "channel": event.channel, "payload": payload });
            return serde_json::to_string(&slim).ok();
        }
    }
    serde_json::to_string(event).ok()
}

/// A frame's JSON; `None` (logged) if it fails to serialize, which skips it.
fn serialize_server_msg(msg: ServerMsg) -> Option<String> {
    if let ServerMsg::Raw(text) = msg {
        return Some(text);
    }
    match serde_json::to_string(&msg) {
        Ok(text) => Some(text),
        Err(e) => {
            tracing::warn!("[WS][WARN] failed to serialize ServerMsg: {e}");
            None
        }
    }
}

/// Handle one client message. Never waits on the socket: frames go to the
/// writer's lanes (fork).
#[allow(clippy::too_many_arguments)]
async fn handle_client_msg(
    msg: ClientMsg,
    state: &Arc<AppState>,
    outbound_tx: &mpsc::Sender<ServerMsg>,
    control_tx: &mpsc::Sender<Control>,
    cleanup_tx: &mpsc::Sender<(String, u64)>,
    subscriptions: &Mutex<HashMap<String, ActiveSubscription>>,
    next_epoch: &mut u64,
    wire2: &AtomicBool,
) {
    match msg {
        ClientMsg::Attach {
            subscription_id,
            connection_id,
            since_seq,
            coalesce_ms,
            wire,
            reads_transcript,
        } => {
            if wire == Some(2) {
                wire2.store(true, Ordering::Relaxed);
            }
            // Re-attach with the same subscription_id replaces the prior
            // forwarder. Abort the old one first so its receiver drops
            // and we don't leak a broadcaster slot.
            let old = subscriptions
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&subscription_id);
            if let Some(old) = old {
                old.handle.abort();
            }

            if !reads_transcript {
                let refusal = ws_attach::refuse_old_client(
                    &state.connection_manager,
                    &subscription_id,
                    &connection_id,
                )
                .await;
                if let Some(msg) = refusal {
                    let _ = outbound_tx.send(msg).await;
                    return;
                }
            }

            match ws_attach::handle_attach(
                &state.connection_manager,
                state.acp_event_bus.metrics(),
                subscription_id.clone(),
                connection_id.clone(),
                since_seq,
            )
            .await
            {
                Ok(outcome) => {
                    // Allocate a fresh epoch for this spawn. wrapping_add is
                    // defensive — u64 overflow per WS session is impossible
                    // in practice (would require ~10^19 attaches on one
                    // socket) but the wrap behavior is well-defined and
                    // matches our epoch-equality semantics.
                    *next_epoch = next_epoch.wrapping_add(1);
                    let epoch = *next_epoch;
                    // The forwarder queues the snapshot/replay first, so the
                    // client sees state before the first live event.
                    let handle = ws_attach::spawn_forwarder(
                        subscription_id.clone(),
                        epoch,
                        state.acp_event_bus.metrics().clone(),
                        Some(outcome.initial_msg),
                        outcome.receiver,
                        outbound_tx.clone(),
                        cleanup_tx.clone(),
                        ws_attach::coalesce_window(coalesce_ms),
                        wire == Some(2),
                    );
                    subscriptions
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(
                            subscription_id,
                            ActiveSubscription {
                                connection_id,
                                handle,
                                epoch,
                            },
                        );
                }
                Err(reason) => {
                    let frame = ServerMsg::Detached {
                        subscription_id,
                        reason,
                    };
                    let tx = outbound_tx.clone();
                    tokio::spawn(async move {
                        let _ = tx.send(frame).await;
                    });
                }
            }
        }
        ClientMsg::Detach { subscription_id } => {
            let sub = subscriptions
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&subscription_id);
            if let Some(sub) = sub {
                sub.handle.abort();
            }
        }
        ClientMsg::Ping => {
            // A full control lane already holds a pong for this client.
            let _ = control_tx.try_send(Control::Msg(ServerMsg::Pong));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web::event_bridge::WebEventBroadcaster;

    /// Each socket's guard announces the count it leaves behind, on the
    /// app's emitter. Other tests may hold sockets of their own (the count is
    /// process-wide), so only what this one changes is checked.
    #[tokio::test]
    async fn a_direct_client_is_counted_while_it_lives() {
        let broadcaster = Arc::new(WebEventBroadcaster::new());
        let mut rx = broadcaster.subscribe();
        let emitter = EventEmitter::test_web_only(broadcaster.clone());

        let guard = DirectClientGuard::new(emitter);
        let joined = rx.recv().await.unwrap();
        assert_eq!(joined.channel, WEB_SERVICE_CLIENTS_CHANGED_EVENT);
        let online = joined.payload["online"].as_u64().unwrap();
        assert!(online >= 1);
        assert!(direct_clients().online >= 1);

        drop(guard);
        let left = rx.recv().await.unwrap();
        assert_eq!(left.channel, WEB_SERVICE_CLIENTS_CHANGED_EVENT);
        assert!(left.payload["online"].is_u64());
    }

    #[test]
    fn approvals_are_kept_from_relayed_sockets_only() {
        use crate::relay::dto::{
            RELAY_APPROVAL_REQUESTED_EVENT, RELAY_APPROVAL_RESOLVED_EVENT,
            RELAY_DEVICES_CHANGED_EVENT, RELAY_STATUS_CHANGED_EVENT,
        };
        for event in [RELAY_APPROVAL_REQUESTED_EVENT, RELAY_APPROVAL_RESOLVED_EVENT] {
            assert!(hidden_from(RequestChannel::Relay, false, event), "{event}");
            assert!(!hidden_from(RequestChannel::Direct, false, event), "{event}");
        }
        for event in [RELAY_STATUS_CHANGED_EVENT, RELAY_DEVICES_CHANGED_EVENT] {
            assert!(!hidden_from(RequestChannel::Relay, false, event), "{event}");
        }
        use crate::web::direct_pairing::{
            DIRECT_APPROVAL_REQUESTED_EVENT, DIRECT_APPROVAL_RESOLVED_EVENT,
            DIRECT_PAIRING_CODE_EVENT,
        };
        for event in [
            DIRECT_PAIRING_CODE_EVENT,
            DIRECT_APPROVAL_REQUESTED_EVENT,
            DIRECT_APPROVAL_RESOLVED_EVENT,
        ] {
            assert!(hidden_from(RequestChannel::Relay, false, event), "{event}");
            assert!(!hidden_from(RequestChannel::Direct, false, event), "{event}");
        }
        // A direct-access device is not sent the code that lets a device ask
        // in; it is sent the approvals (answering one takes the token).
        assert!(hidden_from(
            RequestChannel::Direct,
            true,
            DIRECT_PAIRING_CODE_EVENT
        ));
        for event in [
            DIRECT_APPROVAL_REQUESTED_EVENT,
            DIRECT_APPROVAL_RESOLVED_EVENT,
        ] {
            assert!(!hidden_from(RequestChannel::Direct, true, event), "{event}");
        }
    }

    #[test]
    fn the_count_is_sent_as_online() {
        let wire = serde_json::to_value(DirectClients { online: 2 }).unwrap();
        assert_eq!(wire, serde_json::json!({ "online": 2 }));
    }

    /// Build an ActiveSubscription wrapping a no-op spawned task. The
    /// JoinHandle is real so abort() in cleanup paths is realistic.
    async fn dummy_sub(epoch: u64) -> ActiveSubscription {
        let handle = tokio::spawn(async {
            // Park forever; aborted by cleanup paths or dropped at test end.
            std::future::pending::<()>().await;
        });
        ActiveSubscription {
            connection_id: "conn".into(),
            handle,
            epoch,
        }
    }

    #[tokio::test]
    async fn cleanup_signal_with_matching_epoch_removes_entry() {
        let mut subs = HashMap::new();
        subs.insert("sub-A".to_string(), dummy_sub(1).await);

        apply_cleanup_signal(&mut subs, "sub-A", 1);

        assert!(!subs.contains_key("sub-A"));
    }

    #[tokio::test]
    async fn cleanup_signal_with_stale_epoch_keeps_fresh_handle() {
        // Simulate the race: old forwarder exited with epoch=1; client
        // re-attached and a new forwarder was spawned with epoch=2 in the
        // same map slot. The old cleanup signal must NOT remove the fresh
        // handle, otherwise the new forwarder is orphaned.
        let mut subs = HashMap::new();
        let fresh = dummy_sub(2).await;
        subs.insert("sub-A".to_string(), fresh);

        apply_cleanup_signal(&mut subs, "sub-A", 1);

        assert!(
            subs.contains_key("sub-A"),
            "stale cleanup must not evict the freshly re-attached handle"
        );
        assert_eq!(subs.get("sub-A").unwrap().epoch, 2);
    }

    /// A direct-access device's event socket closes the moment the device is
    /// removed, and a removed device's next socket is refused.
    #[tokio::test]
    async fn removing_a_device_closes_its_event_socket() {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};

        use crate::commands::direct_devices::{
            direct_devices_register_core, direct_devices_remove_core,
        };
        use crate::db::test_helpers::fresh_in_memory_db;

        let db = fresh_in_memory_db().await;
        let dir = tempfile::tempdir().unwrap();
        let static_dir = dir.path().join("static");
        std::fs::create_dir_all(&static_dir).unwrap();
        std::fs::write(static_dir.join("index.html"), "<html></html>").unwrap();
        let state = Arc::new(AppState::new_for_test(db, dir.path().join("app")));
        let router = crate::web::router::build_router(
            state.clone(),
            "shared".to_string(),
            static_dir,
            Arc::new(ShutdownSignal::new()),
        );
        let server = axum_test::TestServer::builder()
            .http_transport()
            .build(router)
            .unwrap();

        let registry = DirectDevices::global();
        let device = direct_devices_register_core(
            &state.db.conn,
            registry,
            AuthKind::SharedToken,
            Some("Phone"),
            "UA",
        )
        .await
        .unwrap();
        let protocols = format!(
            "{}, codeg-token.{}",
            super::super::auth::WS_EVENT_PROTOCOL,
            URL_SAFE_NO_PAD.encode(&device.token)
        );

        let mut socket = server
            .get_websocket("/ws/events")
            .add_header("sec-websocket-protocol", protocols.clone())
            .await
            .into_websocket()
            .await;
        let ready = socket.receive_text().await;
        assert!(ready.contains(WS_READY_CHANNEL), "{ready}");
        assert!(registry.is_online(device.id));

        direct_devices_remove_core(
            &state.db.conn,
            registry,
            None,
            AuthKind::DesktopApp,
            device.id,
        )
        .await
        .unwrap();
        let closed = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            loop {
                if let axum_test::WsMessage::Close(_) = socket.receive_message().await {
                    break;
                }
            }
        })
        .await;
        assert!(closed.is_ok(), "the socket must close on removal");

        server
            .get("/ws/events")
            .add_header("sec-websocket-protocol", protocols)
            .await
            .assert_status_unauthorized();
    }

    #[tokio::test]
    async fn cleanup_signal_for_unknown_sub_id_is_noop() {
        let mut subs = HashMap::new();
        subs.insert("other".to_string(), dummy_sub(1).await);

        apply_cleanup_signal(&mut subs, "missing", 1);

        assert!(subs.contains_key("other"));
    }

    fn detached(subscription_id: &str) -> ServerMsg {
        ServerMsg::Detached {
            subscription_id: subscription_id.to_string(),
            reason: DetachReason::Lagged,
        }
    }

    fn frame_text(frame: &Message) -> &str {
        match frame {
            Message::Text(text) => text.as_str(),
            other => panic!("expected a text frame, got {other:?}"),
        }
    }

    struct Writer {
        control: mpsc::Sender<Control>,
        outbound: mpsc::Sender<ServerMsg>,
        frames: futures::channel::mpsc::UnboundedReceiver<Message>,
        task: JoinHandle<()>,
        last_heard: Arc<LastHeard>,
        _cleanup: mpsc::Sender<(String, u64)>,
        _global: tokio::sync::broadcast::Sender<super::super::event_bridge::WebEvent>,
    }

    /// A writer over a channel sink, with `queued` data frames already waiting
    /// when it starts.
    fn writer(
        queued: Vec<ServerMsg>,
        control: Vec<Control>,
        ping: Duration,
        silence: Duration,
    ) -> Writer {
        let (control_tx, control_rx) = mpsc::channel(CONTROL_CAPACITY);
        let (outbound_tx, outbound_rx) = mpsc::channel(OUTBOUND_CAPACITY);
        for msg in queued {
            outbound_tx.try_send(msg).unwrap();
        }
        for c in control {
            control_tx
                .try_send(c)
                .unwrap_or_else(|_| panic!("control lane full"));
        }
        let (global_tx, global_rx) = tokio::sync::broadcast::channel(16);
        let (sink, frames) = futures::channel::mpsc::unbounded::<Message>();
        let last_heard = Arc::new(LastHeard::new());
        let (cleanup_tx, cleanup_rx) = mpsc::channel(4);
        let subscriptions = Arc::new(Mutex::new(HashMap::new()));
        let task = tokio::spawn(run_writer(
            sink,
            control_rx,
            outbound_rx,
            global_rx,
            cleanup_rx,
            subscriptions,
            Arc::clone(&last_heard),
            ping,
            silence,
            Codec::V1,
            Audience {
                channel: RequestChannel::Direct,
                device: false,
            },
                    Arc::new(AtomicBool::new(false)),
        ));
        Writer {
            control: control_tx,
            outbound: outbound_tx,
            frames,
            task,
            last_heard,
            _cleanup: cleanup_tx,
            _global: global_tx,
        }
    }

    async fn next<F>(frames: &mut F) -> Message
    where
        F: futures::Stream<Item = Message> + Unpin,
    {
        tokio::time::timeout(Duration::from_secs(5), frames.next())
            .await
            .expect("a frame within 5s")
            .expect("writer still open")
    }

    /// A pong for the client's heartbeat must not wait behind a full queue of
    /// data (on a slow link, behind a snapshot that takes longer to send than
    /// the client waits).
    #[tokio::test]
    async fn a_pong_goes_out_before_frames_already_queued() {
        let queued = (0..OUTBOUND_CAPACITY)
            .map(|i| detached(&format!("sub-{i}")))
            .collect();
        let mut w = writer(
            queued,
            vec![Control::Msg(ServerMsg::Pong)],
            Duration::from_secs(3600),
            Duration::from_secs(3600),
        );
        let first = next(&mut w.frames).await;
        assert!(frame_text(&first).contains("\"pong\""), "{first:?}");
        let second = next(&mut w.frames).await;
        assert!(frame_text(&second).contains("\"sub-0\""));
        w.task.abort();
    }

    /// Mid-stream, a pong queued after data overtakes everything not yet
    /// written.
    #[tokio::test]
    async fn a_pong_overtakes_data_queued_before_it() {
        let mut w = writer(
            Vec::new(),
            Vec::new(),
            Duration::from_secs(3600),
            Duration::from_secs(3600),
        );
        for i in 0..10 {
            w.outbound
                .send(detached(&format!("sub-{i}")))
                .await
                .unwrap();
        }
        w.control.send(Control::Msg(ServerMsg::Pong)).await.unwrap();
        let mut seen = Vec::new();
        for _ in 0..11 {
            seen.push(frame_text(&next(&mut w.frames).await).to_string());
        }
        let pong_at = seen.iter().position(|f| f.contains("\"pong\"")).unwrap();
        assert!(pong_at < 10, "pong written at {pong_at} of 11: {seen:?}");
        w.task.abort();
    }

    #[tokio::test]
    async fn close_on_the_control_lane_closes_and_stops() {
        let mut w = writer(
            vec![detached("queued")],
            vec![Control::Close],
            Duration::from_secs(3600),
            Duration::from_secs(3600),
        );
        assert!(matches!(next(&mut w.frames).await, Message::Close(_)));
        tokio::time::timeout(Duration::from_secs(5), &mut w.task)
            .await
            .expect("writer stops after a close")
            .unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn pings_while_the_client_answers_and_closes_a_silent_socket() {
        let mut w = writer(
            Vec::new(),
            Vec::new(),
            Duration::from_secs(30),
            Duration::from_secs(90),
        );
        // Let the writer start (and arm its ping timer) before time moves.
        for _ in 0..5 {
            tokio::task::yield_now().await;
        }
        // The client answers each ping: the socket stays.
        for _ in 0..4 {
            tokio::time::advance(Duration::from_secs(30)).await;
            assert!(matches!(next(&mut w.frames).await, Message::Ping(_)));
            w.last_heard.touch();
        }
        // Then nothing: after 90 s of silence the writer closes and stops.
        let mut closed = false;
        for _ in 0..5 {
            tokio::time::advance(Duration::from_secs(30)).await;
            match next(&mut w.frames).await {
                Message::Ping(_) => {}
                Message::Close(_) => {
                    closed = true;
                    break;
                }
                other => panic!("unexpected {other:?}"),
            }
        }
        assert!(closed, "a silent socket is closed");
        tokio::time::timeout(Duration::from_secs(5), &mut w.task)
            .await
            .expect("writer stops")
            .unwrap();
    }

    #[tokio::test]
    async fn writer_stops_when_the_socket_is_gone() {
        let w = writer(
            Vec::new(),
            Vec::new(),
            Duration::from_secs(3600),
            Duration::from_secs(3600),
        );
        drop(w.frames);
        w.outbound.send(detached("x")).await.unwrap();
        tokio::time::timeout(Duration::from_secs(5), w.task)
            .await
            .expect("writer notices the socket is gone")
            .unwrap();
    }

    /// v2: a large frame goes out compressed in parts, and a pong queued
    /// while it is being written goes out between two of its parts instead
    /// of after the last one.
    #[tokio::test]
    async fn v2_lets_a_pong_through_between_the_parts_of_a_large_frame() {
        use std::io::Read as _;

        let (control_tx, control_rx) = mpsc::channel(CONTROL_CAPACITY);
        let (outbound_tx, outbound_rx) = mpsc::channel(OUTBOUND_CAPACITY);
        let (_global_tx, global_rx) = tokio::sync::broadcast::channel(16);
        // A rendezvous sink: the writer waits on every message until it is
        // read here, the way a slow socket holds it.
        let (sink, mut frames) = futures::channel::mpsc::channel::<Message>(0);
        let (_cleanup_tx, cleanup_rx) = mpsc::channel(4);
        let subscriptions = Arc::new(Mutex::new(HashMap::new()));
        let task = tokio::spawn(run_writer(
            sink,
            control_rx,
            outbound_rx,
            global_rx,
            cleanup_rx,
            subscriptions,
            Arc::new(LastHeard::new()),
            Duration::from_secs(3600),
            Duration::from_secs(3600),
            Codec::V2,
            Audience {
                channel: RequestChannel::Direct,
                device: false,
            },
                    Arc::new(AtomicBool::new(false)),
        ));

        // Pseudo-random letters: compresses to several 32 KB parts.
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        let noise: String = (0..400 * 1024)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                char::from(b'a' + (x % 26) as u8)
            })
            .collect();
        outbound_tx.send(detached(&noise)).await.unwrap();

        let first = next(&mut frames).await;
        let Message::Binary(first) = first else {
            panic!("a large v2 frame is binary: {first:?}")
        };
        assert_eq!(first[0], ws_frame::TAG_PART);
        control_tx
            .send(Control::Msg(ServerMsg::Pong))
            .await
            .unwrap();

        let mut stream = first[1..].to_vec();
        let mut pong_between_parts = false;
        loop {
            match next(&mut frames).await {
                Message::Text(text) => {
                    assert!(text.contains("\"pong\""), "{text}");
                    pong_between_parts = true;
                }
                Message::Binary(bytes) => {
                    stream.extend_from_slice(&bytes[1..]);
                    if bytes[0] == ws_frame::TAG_LAST {
                        break;
                    }
                    assert_eq!(bytes[0], ws_frame::TAG_PART);
                }
                other => panic!("unexpected {other:?}"),
            }
        }
        assert!(pong_between_parts, "the pong waited for the whole frame");

        let mut json = String::new();
        flate2::read::ZlibDecoder::new(&stream[..])
            .read_to_string(&mut json)
            .unwrap();
        let frame: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(frame["type"], "detached");
        assert_eq!(
            frame["subscription_id"].as_str().map(str::len),
            Some(noise.len())
        );
        task.abort();
    }
}
