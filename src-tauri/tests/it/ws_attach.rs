//! WebSocket `/ws/events` attach-protocol integration tests.
//!
//! Mounts the real router via `web::router::build_router`, drives the
//! `axum-test` HTTP transport (required for WS upgrade), and exercises the
//! attach handshake end-to-end: auth, cold snapshot, live event delivery,
//! re-attach replay, and the ConnectionGone detach reason; and the delivery
//! of the transcript's events beside it. Phase 4 in the test rollout plan.

use std::sync::Arc;
use std::time::Duration;

use axum_test::TestServer;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use codeg_lib::acp::emit::emit_with_state;
use codeg_lib::acp::types::AcpEvent;
use codeg_lib::app_state::AppState;
use codeg_lib::db::test_helpers::fresh_in_memory_db;
use codeg_lib::driver::shell::AGENT_EVENT_CHANNEL;
use codeg_lib::models::agent::AgentType;
use codeg_lib::web::event_bridge::emit_event;
use codeg_lib::web::router::build_router;
use codeg_lib::web::shutdown::ShutdownSignal;
use codeg_protocol::agent::{AgentEvent, EventEnvelope, ItemId, TextChannel};
use serde_json::{json, Value};

const SEC_WEBSOCKET_PROTOCOL: &str = "sec-websocket-protocol";

const TEST_TOKEN: &str = "ws-test-token";

/// Builds an HTTP-transport TestServer wired to the real router, plus a live
/// `Arc<AppState>` for tests that need to manipulate the connection manager.
/// Both tempdirs are returned so they outlive the server.
async fn build_ws_server() -> (
    TestServer,
    Arc<AppState>,
    tempfile::TempDir,
    tempfile::TempDir,
) {
    let data_dir = tempfile::tempdir().expect("data dir");
    let static_dir = tempfile::tempdir().expect("static dir");

    let db = fresh_in_memory_db().await;
    let state = Arc::new(AppState::new_for_test(db, data_dir.path().to_path_buf()));
    let shutdown = Arc::new(ShutdownSignal::new());

    let router = build_router(
        Arc::clone(&state),
        TEST_TOKEN.to_string(),
        static_dir.path().to_path_buf(),
        shutdown,
    );

    let server = TestServer::builder()
        .http_transport()
        .build(router)
        .expect("test server");
    (server, state, data_dir, static_dir)
}

fn ws_auth_protocol(token: &str) -> String {
    let encoded = URL_SAFE_NO_PAD.encode(token);
    format!("codeg-events, codeg-token.{encoded}")
}

/// Reply text: a client has it from the transcript (`agent://event`), so the
/// attach stream neither carries it nor counts it.
fn words(text: &str) -> AcpEvent {
    AcpEvent::ContentDelta {
        text: text.into(),
        parent_tool_use_id: None,
        message_id: None,
    }
}

/// Connection state, which the attach stream does carry.
fn usage(used: u64) -> AcpEvent {
    AcpEvent::UsageUpdate { used, size: 1000 }
}

/// Receive the next text frame, with a hard timeout so a missing frame fails
/// the test fast instead of hanging.
async fn next_text(ws: &mut axum_test::TestWebSocket) -> String {
    tokio::time::timeout(Duration::from_secs(3), ws.receive_text())
        .await
        .expect("ws frame within 3s")
}

async fn next_json(ws: &mut axum_test::TestWebSocket) -> Value {
    let text = next_text(ws).await;
    serde_json::from_str(&text).expect("frame is valid json")
}

// ───────────────────────────────────────────────────────────────────────────
// 1. Unauthenticated upgrade is rejected.
// ───────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn ws_upgrade_without_token_is_rejected() {
    let (server, _state, _d, _s) = build_ws_server().await;
    // No Sec-WebSocket-Protocol containing the token, no Authorization header.
    let resp = server.get_websocket("/ws/events").await;
    // Auth middleware returns 401 before the upgrade handshake completes.
    assert_eq!(
        resp.status_code(),
        401,
        "expected 401 without token, got {}",
        resp.status_code()
    );
}

// ───────────────────────────────────────────────────────────────────────────
// 2. Authenticated upgrade delivers the legacy __ready__ handshake frame.
// ───────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn ws_authenticated_receives_ready_frame() {
    let (server, _state, _d, _s) = build_ws_server().await;
    let mut ws = server
        .get_websocket("/ws/events")
        .add_header(SEC_WEBSOCKET_PROTOCOL, ws_auth_protocol(TEST_TOKEN))
        .await
        .into_websocket()
        .await;

    let frame = next_json(&mut ws).await;
    assert_eq!(frame["channel"], "__ready__");
}

// ───────────────────────────────────────────────────────────────────────────
// 3. Attach to an unknown connection_id detaches with ConnectionGone.
// ───────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn ws_attach_unknown_connection_detaches() {
    let (server, _state, _d, _s) = build_ws_server().await;
    let mut ws = server
        .get_websocket("/ws/events")
        .add_header(SEC_WEBSOCKET_PROTOCOL, ws_auth_protocol(TEST_TOKEN))
        .await
        .into_websocket()
        .await;

    // Drain the legacy ready frame first.
    let _ready = next_json(&mut ws).await;

    ws.send_json(&json!({
        "action": "attach",
        "subscription_id": "sub-1",
        "connection_id": "does-not-exist",
        "since_seq": null,
        "reads_transcript": true
    }))
    .await;

    let resp = next_json(&mut ws).await;
    assert_eq!(resp["type"], "detached");
    assert_eq!(resp["subscription_id"], "sub-1");
    assert_eq!(resp["reason"], "connection_gone");
}

// ───────────────────────────────────────────────────────────────────────────
// 4. Cold attach to a live connection returns snapshot, then live events
//    flow through as `event` frames.
// ───────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn ws_cold_attach_receives_snapshot_then_live_events() {
    let (server, state, _d, _s) = build_ws_server().await;

    // Pre-register a synthetic connection bound to the same emitter the
    // router serves from, so events emitted via `emit_with_state` reach the
    // per-connection broadcaster the WS attach handler subscribes to.
    let conn_id = "test-conn-1";
    state
        .connection_manager
        .insert_test_connection(conn_id, AgentType::ClaudeCode, None, state.emitter.clone())
        .await;

    let mut ws = server
        .get_websocket("/ws/events")
        .add_header(SEC_WEBSOCKET_PROTOCOL, ws_auth_protocol(TEST_TOKEN))
        .await
        .into_websocket()
        .await;
    let _ready = next_json(&mut ws).await;

    ws.send_json(&json!({
        "action": "attach",
        "subscription_id": "sub-cold",
        "connection_id": conn_id,
        "since_seq": null,
        "reads_transcript": true
    }))
    .await;

    let snapshot = next_json(&mut ws).await;
    assert_eq!(snapshot["type"], "snapshot");
    assert_eq!(snapshot["subscription_id"], "sub-cold");
    assert_eq!(snapshot["connection_id"], conn_id);
    assert_eq!(snapshot["event_seq"], 0, "fresh state has seq 0");

    // Drive real events through the same path production uses. This
    // numbers them under the SessionState write lock, pushes what clients
    // get to the recent_events buffer, and broadcasts it to the
    // per-connection broadcaster — which the WS attach forwarder reads from.
    let state_arc = state
        .connection_manager
        .get_state(conn_id)
        .await
        .expect("registered connection");
    emit_with_state(&state_arc, &state.emitter, words("hello-world")).await;
    emit_with_state(&state_arc, &state.emitter, usage(42)).await;

    let live = next_json(&mut ws).await;
    assert_eq!(live["type"], "event");
    assert_eq!(live["subscription_id"], "sub-cold");
    let envelope = &live["envelope"];
    assert_eq!(envelope["connection_id"], conn_id);
    assert_eq!(envelope["seq"], 1, "the words before it leave no gap");
    assert_eq!(envelope["type"], "usage_update");
    assert_eq!(envelope["used"], 42);
}

/// A client of Codeg 0.60 looks for the reply in the attach stream, which no
/// longer carries it, and doesn't say that it reads the transcript. It is told
/// to update, and given nothing it would let the user send messages with.
#[tokio::test]
async fn ws_tells_an_old_client_to_update() {
    let (server, state, _d, _s) = build_ws_server().await;
    let conn_id = "test-conn-old";
    state
        .connection_manager
        .insert_test_connection(conn_id, AgentType::ClaudeCode, None, state.emitter.clone())
        .await;
    let mut ws = server
        .get_websocket("/ws/events")
        .add_header(SEC_WEBSOCKET_PROTOCOL, ws_auth_protocol(TEST_TOKEN))
        .await
        .into_websocket()
        .await;
    let _ready = next_json(&mut ws).await;

    let attach = |subscription: &str, connection: &str| {
        json!({
            "action": "attach",
            "subscription_id": subscription,
            "connection_id": connection,
            "since_seq": null
        })
    };
    ws.send_json(&attach("sub-old", conn_id)).await;
    let told = next_json(&mut ws).await;
    assert_eq!(told["type"], "event");
    assert_eq!(told["subscription_id"], "sub-old");
    let envelope = &told["envelope"];
    assert_eq!(envelope["connection_id"], conn_id);
    assert_eq!(envelope["seq"], 1, "a new connection there is at 0");
    assert_eq!(envelope["type"], "error");
    let message = envelope["message"].as_str().expect("message");
    assert!(message.contains("Update Codeg"), "{message}");

    // Nothing of the connection follows.
    let state_arc = state
        .connection_manager
        .get_state(conn_id)
        .await
        .expect("registered connection");
    emit_with_state(&state_arc, &state.emitter, usage(42)).await;
    ws.send_json(&json!({ "action": "ping" })).await;
    assert_eq!(next_json(&mut ws).await["type"], "pong");

    // A connection that ended with the server's update is still reported gone.
    ws.send_json(&attach("sub-gone", "ended")).await;
    let gone = next_json(&mut ws).await;
    assert_eq!(gone["type"], "detached");
    assert_eq!(gone["reason"], "connection_gone");
}

// ───────────────────────────────────────────────────────────────────────────
// 5. The transcript's events reach the same socket on their own channel, for
//    the connections it is attached to.
// ───────────────────────────────────────────────────────────────────────────

/// Reply text of `connection_id`, as its shell sends what it publishes.
fn publish_text(state: &AppState, connection_id: &str, seq: u64, text: &str) {
    let envelope = EventEnvelope {
        seq,
        connection_id: connection_id.into(),
        event: AgentEvent::ItemAppendText {
            item_id: ItemId::new("reply"),
            channel: TextChannel::Text,
            from: 0,
            text: text.into(),
        },
    };
    emit_event(&state.emitter, AGENT_EVENT_CHANNEL, &envelope);
}

/// A socket on `state`'s server, past the ready frame and attached to the
/// new connection `conn_id`.
async fn attached_socket(
    server: &TestServer,
    state: &AppState,
    conn_id: &str,
) -> axum_test::TestWebSocket {
    state
        .connection_manager
        .insert_test_connection(conn_id, AgentType::ClaudeCode, None, state.emitter.clone())
        .await;
    let mut ws = server
        .get_websocket("/ws/events")
        .add_header(SEC_WEBSOCKET_PROTOCOL, ws_auth_protocol(TEST_TOKEN))
        .await
        .into_websocket()
        .await;
    let _ready = next_json(&mut ws).await;
    ws.send_json(&json!({
        "action": "attach",
        "subscription_id": "sub",
        "connection_id": conn_id,
        "since_seq": null,
        "reads_transcript": true
    }))
    .await;
    let snapshot = next_json(&mut ws).await;
    assert_eq!(snapshot["type"], "snapshot");
    ws
}

#[tokio::test]
async fn ws_carries_the_transcripts_events() {
    let (server, state, _d, _s) = build_ws_server().await;
    let mut ws = attached_socket(&server, &state, "test-conn-1").await;

    publish_text(&state, "test-conn-1", 7, "hello-world");

    let frame = next_json(&mut ws).await;
    assert_eq!(frame["channel"], "agent://event");
    let payload = &frame["payload"];
    assert_eq!(payload["seq"], 7);
    assert_eq!(payload["connection_id"], "test-conn-1");
    assert_eq!(payload["type"], "item.append_text");
    assert_eq!(payload["text"], "hello-world");
}

/// Of a conversation the client doesn't show it gets the requests, which
/// mark its row and are announced, and nothing else.
#[tokio::test]
async fn ws_keeps_other_connections_transcripts_back() {
    let (server, state, _d, _s) = build_ws_server().await;
    let mut ws = attached_socket(&server, &state, "shown").await;

    publish_text(&state, "elsewhere", 1, "not for this socket");
    for (seq, event) in [
        json!({ "type": "request.open", "request": { "request_id": "r1" } }),
        json!({ "type": "request.withdrawn", "request_id": "r1" }),
    ]
    .into_iter()
    .enumerate()
    {
        let mut envelope = event;
        envelope["seq"] = json!(seq + 2);
        envelope["connection_id"] = json!("elsewhere");
        emit_event(&state.emitter, AGENT_EVENT_CHANNEL, &envelope);
    }
    publish_text(&state, "shown", 1, "for this one");

    let mut kinds = Vec::new();
    for _ in 0..3 {
        let frame = next_json(&mut ws).await;
        kinds.push(frame["payload"]["type"].as_str().unwrap_or_default().to_string());
        assert_ne!(frame["payload"]["text"], "not for this socket");
    }
    assert_eq!(
        kinds,
        ["request.open", "request.withdrawn", "item.append_text"]
    );

    // Detached: what follows is no longer shown here either.
    ws.send_json(&json!({ "action": "detach", "subscription_id": "sub" }))
        .await;
    ws.send_json(&json!({ "action": "ping" })).await;
    assert_eq!(next_json(&mut ws).await["type"], "pong");
    publish_text(&state, "shown", 2, "after the detach");
    ws.send_json(&json!({ "action": "ping" })).await;
    assert_eq!(next_json(&mut ws).await["type"], "pong");
}

/// The last words of a connection that ends right after them still arrive.
#[tokio::test]
async fn ws_delivers_the_last_words_of_a_connection_that_ended() {
    // Which of the two the socket hears of first is up to the runtime. A
    // server each: sockets of one server hear of each other.
    for _ in 0..8 {
        let (server, state, _d, _s) = build_ws_server().await;
        let mut ws = attached_socket(&server, &state, "ending").await;

        publish_text(&state, "ending", 1, "last words");
        state
            .connection_manager
            .connections
            .lock()
            .await
            .remove("ending");

        loop {
            let frame = next_json(&mut ws).await;
            if frame["channel"] == "agent://event" {
                assert_eq!(frame["payload"]["text"], "last words");
                break;
            }
            assert_eq!(frame["type"], "detached");
        }
    }
}

/// A socket the broadcast outran has lost events it can't name: it is closed,
/// so that the client connects again and reads everything afresh.
#[tokio::test]
async fn ws_closes_a_socket_that_fell_behind() {
    let (server, state, _d, _s) = build_ws_server().await;
    let mut ws = attached_socket(&server, &state, "busy").await;

    // More than the broadcast holds, with no chance to read in between.
    for seq in 1..=5000 {
        publish_text(&state, "busy", seq, "x");
    }

    let closed = tokio::time::timeout(Duration::from_secs(10), async {
        while !matches!(ws.receive_message().await, axum_test::WsMessage::Close(_)) {}
    })
    .await;
    assert!(closed.is_ok(), "the socket must close");
}

// ───────────────────────────────────────────────────────────────────────────
// 6. Hot attach with a cursor older than the head returns a replay frame
//    containing the events the client missed.
// ───────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn ws_hot_attach_with_cursor_receives_replay() {
    let (server, state, _d, _s) = build_ws_server().await;

    let conn_id = "test-conn-replay";
    state
        .connection_manager
        .insert_test_connection(conn_id, AgentType::ClaudeCode, None, state.emitter.clone())
        .await;

    // Emit three events a client gets, and words between them, BEFORE the
    // WS even connects. The recent_events ring buffer should hold all three
    // (well under capacity).
    let state_arc = state
        .connection_manager
        .get_state(conn_id)
        .await
        .expect("conn");
    for used in 1..=3 {
        emit_with_state(&state_arc, &state.emitter, usage(used)).await;
        emit_with_state(&state_arc, &state.emitter, words("more")).await;
    }

    let mut ws = server
        .get_websocket("/ws/events")
        .add_header(SEC_WEBSOCKET_PROTOCOL, ws_auth_protocol(TEST_TOKEN))
        .await
        .into_websocket()
        .await;
    let _ready = next_json(&mut ws).await;

    // since_seq = 1 → client claims to have seen seq 1, wants 2 and 3.
    ws.send_json(&json!({
        "action": "attach",
        "subscription_id": "sub-replay",
        "connection_id": conn_id,
        "since_seq": 1,
        "reads_transcript": true
    }))
    .await;

    let frame = next_json(&mut ws).await;
    assert_eq!(frame["type"], "replay");
    assert_eq!(frame["subscription_id"], "sub-replay");
    assert_eq!(frame["connection_id"], conn_id);
    let events = frame["events"].as_array().expect("events array");
    assert_eq!(
        events.len(),
        2,
        "expected 2 missed events, got {:?}",
        events
    );
    for (event, seq) in events.iter().zip([2, 3]) {
        assert_eq!(event["type"], "usage_update");
        assert_eq!(event["seq"], seq);
        assert_eq!(event["used"], seq, "the event the client missed");
    }
    assert_eq!(frame["high_water_seq"], 3);
}

// ───────────────────────────────────────────────────────────────────────────
// 6. Re-attach with a cursor already at the head (an idle reconnect) gets an
//    empty replay, not a snapshot of the whole live turn (fork).
// ───────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn ws_reattach_at_head_receives_empty_replay() {
    let (server, state, _d, _s) = build_ws_server().await;

    let conn_id = "test-conn-head";
    state
        .connection_manager
        .insert_test_connection(conn_id, AgentType::ClaudeCode, None, state.emitter.clone())
        .await;
    let state_arc = state
        .connection_manager
        .get_state(conn_id)
        .await
        .expect("conn");
    for i in 1..=3 {
        emit_with_state(&state_arc, &state.emitter, usage(i)).await;
    }

    let mut ws = server
        .get_websocket("/ws/events")
        .add_header(SEC_WEBSOCKET_PROTOCOL, ws_auth_protocol(TEST_TOKEN))
        .await
        .into_websocket()
        .await;
    let _ready = next_json(&mut ws).await;

    ws.send_json(&json!({
        "action": "attach",
        "subscription_id": "sub-head",
        "connection_id": conn_id,
        "since_seq": 3,
        "reads_transcript": true
    }))
    .await;

    let frame = next_json(&mut ws).await;
    assert_eq!(
        frame["type"], "replay",
        "caught-up client gets a replay: {frame}"
    );
    assert_eq!(frame["events"].as_array().map(Vec::len), Some(0));
    assert_eq!(frame["high_water_seq"], 3);
    assert_eq!(
        state
            .acp_event_bus
            .metrics()
            .replay_empty_count
            .load(std::sync::atomic::Ordering::Relaxed),
        1
    );

    // Live events keep flowing after the empty replay.
    emit_with_state(&state_arc, &state.emitter, usage(4)).await;
    let live = next_json(&mut ws).await;
    assert_eq!(live["type"], "event");
    assert_eq!(live["envelope"]["seq"], 4);
    assert_eq!(live["envelope"]["type"], "usage_update");

    // A cursor PAST the head is still treated as a fresh attach.
    ws.send_json(&json!({
        "action": "attach",
        "subscription_id": "sub-past",
        "connection_id": conn_id,
        "since_seq": 99,
        "reads_transcript": true
    }))
    .await;
    let frame = next_json(&mut ws).await;
    assert_eq!(frame["type"], "snapshot");
}

// ───────────────────────────────────────────────────────────────────────────
// Compile-time sanity: the types we serialize against actually exist and
// the AcpEvent variant we use serializes the way we asserted.
// ───────────────────────────────────────────────────────────────────────────

#[test]
fn content_delta_envelope_serializes_to_expected_shape() {
    let env = codeg_lib::acp::types::EventEnvelope {
        seq: 7,
        connection_id: "c".into(),
        payload: AcpEvent::ContentDelta {
            text: "x".into(),
            parent_tool_use_id: None,
            message_id: None,
        },
    };
    let v = serde_json::to_value(&env).unwrap();
    assert_eq!(v["seq"], 7);
    assert_eq!(v["connection_id"], "c");
    assert_eq!(v["type"], "content_delta");
    assert_eq!(v["text"], "x");
}

// ───────────────────────────────────────────────────────────────────────────
// 7. Protocol v2 (fork): offered first, it is selected, and a large frame
//    arrives compressed in tagged binary parts; a client offering only v1
//    still gets one text frame.
// ───────────────────────────────────────────────────────────────────────────

/// A live connection whose snapshot is large: 30 commands with 40 KB of
/// output each.
async fn connection_with_a_big_snapshot(state: &Arc<AppState>, conn_id: &str) {
    state
        .connection_manager
        .insert_test_connection(conn_id, AgentType::ClaudeCode, None, state.emitter.clone())
        .await;
    let state_arc = state
        .connection_manager
        .get_state(conn_id)
        .await
        .expect("conn");
    for i in 0..30 {
        let id = format!("bash-{i}");
        emit_with_state(
            &state_arc,
            &state.emitter,
            AcpEvent::ToolCall {
                tool_call_id: id.clone(),
                title: "pnpm test".into(),
                kind: "execute".into(),
                status: "in_progress".into(),
                content: None,
                raw_input: Some("{\"command\":\"pnpm test\"}".into()),
                raw_output: None,
                locations: None,
                meta: None,
                images: None,
            },
        )
        .await;
        let output: String = (0..800)
            .map(|l| format!("  test {i}.{l} passes ({l} ms)\n"))
            .collect();
        emit_with_state(
            &state_arc,
            &state.emitter,
            AcpEvent::ToolCallUpdate {
                tool_call_id: id,
                title: None,
                status: Some("completed".into()),
                content: None,
                raw_input: None,
                raw_output: Some(output),
                raw_output_append: None,
                locations: None,
                meta: None,
                images: None,
            },
        )
        .await;
    }
}

#[tokio::test]
async fn ws_v2_sends_large_frames_compressed_in_parts() {
    use axum_test::WsMessage;
    use std::io::Read as _;

    let (server, state, _d, _s) = build_ws_server().await;
    connection_with_a_big_snapshot(&state, "test-conn-v2").await;

    let response = server
        .get_websocket("/ws/events")
        .add_header(
            SEC_WEBSOCKET_PROTOCOL,
            format!("codeg-events.v2, {}", ws_auth_protocol(TEST_TOKEN)),
        )
        .await;
    assert_eq!(response.header(SEC_WEBSOCKET_PROTOCOL), "codeg-events.v2");
    let mut ws = response.into_websocket().await;
    let ready = next_json(&mut ws).await;
    assert_eq!(ready["channel"], "__ready__", "small frames stay text");

    ws.send_json(&json!({
        "action": "attach",
        "subscription_id": "sub-v2",
        "connection_id": "test-conn-v2",
        "since_seq": null,
        "coalesce_ms": 250,
        "reads_transcript": true
    }))
    .await;
    let mut stream = Vec::new();
    let mut parts = 0;
    loop {
        let message = tokio::time::timeout(Duration::from_secs(5), ws.receive_message())
            .await
            .expect("a message within 5s");
        let WsMessage::Binary(bytes) = message else {
            panic!("expected a binary part, got {message:?}");
        };
        parts += 1;
        assert!(bytes.len() <= 32 * 1024 + 1, "a part is at most 32 KB");
        stream.extend_from_slice(&bytes[1..]);
        match bytes[0] {
            0x02 => continue,
            0x01 | 0x03 => break,
            tag => panic!("unknown tag {tag}"),
        }
    }
    let mut json = String::new();
    flate2::read::ZlibDecoder::new(&stream[..])
        .read_to_string(&mut json)
        .expect("zlib");
    let frame: Value = serde_json::from_str(&json).expect("json");
    assert_eq!(frame["type"], "snapshot");
    assert_eq!(frame["subscription_id"], "sub-v2");
    println!(
        "v2 snapshot: {} bytes of JSON in {} bytes over {parts} parts",
        json.len(),
        stream.len()
    );
    assert!(parts > 1, "a snapshot this size is split");
    assert!(stream.len() * 4 < json.len(), "and compressed");
}

#[tokio::test]
async fn ws_v1_client_gets_large_frames_as_one_text_frame() {
    let (server, state, _d, _s) = build_ws_server().await;
    connection_with_a_big_snapshot(&state, "test-conn-v1").await;

    let response = server
        .get_websocket("/ws/events")
        .add_header(SEC_WEBSOCKET_PROTOCOL, ws_auth_protocol(TEST_TOKEN))
        .await;
    assert_eq!(response.header(SEC_WEBSOCKET_PROTOCOL), "codeg-events");
    let mut ws = response.into_websocket().await;
    let _ready = next_json(&mut ws).await;
    ws.send_json(&json!({
        "action": "attach",
        "subscription_id": "sub-v1",
        "connection_id": "test-conn-v1",
        "since_seq": null,
        "reads_transcript": true
    }))
    .await;
    let frame = next_json(&mut ws).await;
    assert_eq!(frame["type"], "snapshot");
}
