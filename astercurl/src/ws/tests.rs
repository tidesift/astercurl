use core::fmt;
use std::sync::{Arc, Mutex};

use astercurl_proto::{JsonCodec, ws::HeartbeatConfig};
use astercurl_types::Symbol;
use tidecurl_transport::BoxWsFuture;

use super::*;

#[derive(Debug)]
struct MockError;

impl fmt::Display for MockError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("mock transport error")
  }
}

impl std::error::Error for MockError {}

#[derive(Debug, Default)]
struct State {
  sent: Vec<WsFrame>,
  fail_write: bool,
  fail_read: bool,
  reads: usize,
  last_timeout: Option<Duration>,
  url: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct MockConnector(Arc<Mutex<State>>);

#[derive(Debug)]
struct MockTransport(Arc<Mutex<State>>);

impl SyncWsConnector for MockConnector {
  type Transport = MockTransport;

  fn connect(&self, options: &ResolvedWsConnectOptions) -> Result<Self::Transport, MockError> {
    self.0.lock().unwrap().url = Some(options.ws_url().to_owned());
    Ok(MockTransport(self.0.clone()))
  }
}

impl AsyncWsConnector for MockConnector {
  type Transport = MockTransport;

  fn connect<'a>(
    &'a self,
    options: &'a ResolvedWsConnectOptions,
  ) -> BoxWsFuture<'a, Result<Self::Transport, MockError>> {
    let result = SyncWsConnector::connect(self, options);
    Box::pin(async move { result })
  }
}

impl SyncWsTransport for MockTransport {
  type Error = MockError;

  fn send_frame(&mut self, frame: WsFrame) -> Result<(), MockError> {
    let mut state = self.0.lock().unwrap();
    state.sent.push(frame);
    if core::mem::take(&mut state.fail_write) {
      Err(MockError)
    } else {
      Ok(())
    }
  }

  fn read_frame(&mut self, timeout: Option<Duration>) -> Result<Option<WsFrame>, MockError> {
    let mut state = self.0.lock().unwrap();
    state.reads += 1;
    state.last_timeout = timeout;
    if state.fail_read {
      Err(MockError)
    } else {
      Ok(None)
    }
  }

  fn close(&mut self) -> Result<(), MockError> {
    Ok(())
  }
}

impl AsyncWsTransport for MockTransport {
  type Error = MockError;

  fn send_frame(&mut self, frame: WsFrame) -> BoxWsFuture<'_, Result<(), MockError>> {
    let result = SyncWsTransport::send_frame(self, frame);
    Box::pin(async move { result })
  }

  fn read_frame(&mut self) -> BoxWsFuture<'_, Result<Option<WsFrame>, MockError>> {
    let fail = {
      let mut state = self.0.lock().unwrap();
      state.reads += 1;
      state.fail_read
    };
    Box::pin(async move {
      if fail {
        Err(MockError)
      } else {
        core::future::pending().await
      }
    })
  }

  fn close(&mut self) -> BoxWsFuture<'_, Result<(), MockError>> {
    Box::pin(async { Ok(()) })
  }
}

fn streams() -> [WsStreamName; 2] {
  [
    WsStreamName::book_ticker(&Symbol::from("BTCUSDT")),
    WsStreamName::book_ticker(&Symbol::from("ETHUSDT")),
  ]
}

fn queue_two(session: &mut WsSession, streams: &[WsStreamName; 2]) {
  for stream in streams {
    session
      .subscribe([stream.clone()], &SerdeJson)
      .unwrap()
      .unwrap();
  }
}

fn assert_replays_only_first(session: &mut WsSession, streams: &[WsStreamName; 2]) {
  assert!(!session.is_connected());
  assert!(session.confirmed_subscriptions().is_empty());
  assert!(session.poll_outbound().is_none());
  assert_eq!(
    session
      .unsubscribe([streams[1].clone()], &SerdeJson)
      .unwrap(),
    None
  );
  session.on_connected(10, &SerdeJson).unwrap();
  let Some(WsOutbound::SendText(text)) = session.poll_outbound() else {
    panic!("expected one replay");
  };
  let request: serde_json::Value = SerdeJson.decode_slice(text.as_str().as_bytes()).unwrap();
  assert_eq!(request["method"], "SUBSCRIBE");
  assert_eq!(request["params"], serde_json::json!([streams[0].as_str()]));
  assert!(session.poll_outbound().is_none());
}

#[test]
fn sync_failure_discards_connection_controls_and_replays_remaining_intent() {
  for fail_read in [false, true] {
    let connector = MockConnector::default();
    let mut client =
      SyncWsClient::connect(&connector, &WsClientOptions::futures_mainnet()).unwrap();
    let streams = streams();
    queue_two(client.session_mut(), &streams);
    if fail_read {
      connector.0.lock().unwrap().fail_read = true;
      let _ = client.session_mut().poll_event();
      assert!(client.next_event(None).unwrap_err().is_transport());
      assert_eq!(connector.0.lock().unwrap().sent.len(), 2);
    } else {
      connector.0.lock().unwrap().fail_write = true;
      assert!(client.flush_outbound().unwrap_err().is_transport());
      assert_eq!(client.flush_outbound().unwrap(), 0);
      assert_eq!(connector.0.lock().unwrap().sent.len(), 1);
    }
    assert_replays_only_first(client.session_mut(), &streams);
  }
}

#[tokio::test]
async fn async_failure_discards_connection_controls_and_replays_remaining_intent() {
  for fail_read in [false, true] {
    let connector = MockConnector::default();
    let mut client = AsyncWsClient::connect(&connector, &WsClientOptions::futures_mainnet())
      .await
      .unwrap();
    let streams = streams();
    queue_two(client.session_mut(), &streams);
    if fail_read {
      connector.0.lock().unwrap().fail_read = true;
      let _ = client.session_mut().poll_event();
      assert!(client.next_event().await.unwrap_err().is_transport());
      assert_eq!(connector.0.lock().unwrap().sent.len(), 2);
    } else {
      connector.0.lock().unwrap().fail_write = true;
      assert!(client.flush_outbound().await.unwrap_err().is_transport());
      assert_eq!(client.flush_outbound().await.unwrap(), 0);
      assert_eq!(connector.0.lock().unwrap().sent.len(), 1);
    }
    assert_replays_only_first(client.session_mut(), &streams);
  }
}

#[test]
fn url_streams_are_confirmed_without_duplicate_subscribe() {
  let streams = streams();
  for options in [
    WsClientOptions::futures_mainnet().with_raw_stream(streams[0].clone()),
    WsClientOptions::futures_mainnet()
      .with_combined_streams([streams[0].clone(), streams[0].clone()]),
  ] {
    let connector = MockConnector::default();
    let mut client = SyncWsClient::connect(&connector, &options).unwrap();
    assert_eq!(client.session().desired_subscriptions(), &streams[..1]);
    assert_eq!(client.session().confirmed_subscriptions(), &streams[..1]);
    assert!(connector.0.lock().unwrap().sent.is_empty());
    assert_eq!(
      connector
        .0
        .lock()
        .unwrap()
        .url
        .as_ref()
        .unwrap()
        .matches(streams[0].as_str())
        .count(),
      1
    );
    assert_eq!(client.subscribe([streams[0].clone()]).unwrap(), None);
    assert!(client.unsubscribe([streams[0].clone()]).unwrap().is_some());
    assert_eq!(client.unsubscribe([streams[0].clone()]).unwrap(), None);
    let state = connector.0.lock().unwrap();
    assert_eq!(state.sent.len(), 1);
    let WsFrame::Text(text) = &state.sent[0] else {
      panic!("expected unsubscribe")
    };
    let request: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(request["method"], "UNSUBSCRIBE");
    assert_eq!(request["params"], serde_json::json!([streams[0].as_str()]));
  }
  let options = WsClientOptions::futures_mainnet().with_user_stream(ListenKey::from("private"));
  let session = build_connected_session(&options, options.session_config(), 0, &SerdeJson).unwrap();
  assert!(session.desired_subscriptions().is_empty());
  assert!(session.confirmed_subscriptions().is_empty());
}

#[tokio::test]
async fn async_url_streams_unsubscribe_once() {
  let streams = streams();
  for options in [
    WsClientOptions::futures_mainnet().with_raw_stream(streams[0].clone()),
    WsClientOptions::futures_mainnet().with_combined_streams([streams[0].clone()]),
  ] {
    let connector = MockConnector::default();
    let mut client = AsyncWsClient::connect(&connector, &options).await.unwrap();
    assert_eq!(client.session().desired_subscriptions(), &streams[..1]);
    assert_eq!(client.session().confirmed_subscriptions(), &streams[..1]);
    assert!(connector.0.lock().unwrap().sent.is_empty());
    assert_eq!(client.subscribe([streams[0].clone()]).await.unwrap(), None);
    assert!(
      client
        .unsubscribe([streams[0].clone()])
        .await
        .unwrap()
        .is_some()
    );
    assert_eq!(
      client.unsubscribe([streams[0].clone()]).await.unwrap(),
      None
    );
    let state = connector.0.lock().unwrap();
    assert_eq!(state.sent.len(), 1);
    let WsFrame::Text(text) = &state.sent[0] else {
      panic!("expected unsubscribe")
    };
    let request: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(request["method"], "UNSUBSCRIBE");
    assert_eq!(request["params"], serde_json::json!([streams[0].as_str()]));
  }
}

#[test]
fn sync_idle_read_uses_bounded_session_timeout() {
  let heartbeat = HeartbeatConfig::new()
    .with_ping_interval_ms(30_000)
    .with_pong_timeout_ms(10_000);
  let cfg = WsSessionConfig::new()
    .with_heartbeat(heartbeat)
    .with_max_connection_lifetime_ms(0);
  let connector = MockConnector::default();
  let mut client = SyncWsClient::connect(
    &connector,
    &WsClientOptions::futures_mainnet().with_session_config(cfg),
  )
  .unwrap();
  assert_eq!(
    client.next_event(None).unwrap(),
    Some(WsClientEvent::Protocol(WsEvent::Connected))
  );
  assert_eq!(client.next_event(None).unwrap(), None);
  assert_eq!(
    connector.0.lock().unwrap().last_timeout,
    Some(Duration::from_millis(10_000))
  );
}

#[tokio::test]
async fn pending_next_event_sends_ping_and_reports_silence() {
  let heartbeat = HeartbeatConfig::new()
    .with_ping_interval_ms(10)
    .with_pong_timeout_ms(10);
  let cfg = WsSessionConfig::new()
    .with_heartbeat(heartbeat)
    .with_max_connection_lifetime_ms(0);
  let connector = MockConnector::default();
  let mut client = AsyncWsClient::connect(
    &connector,
    &WsClientOptions::futures_mainnet().with_session_config(cfg),
  )
  .await
  .unwrap();
  assert_eq!(
    client.next_event().await.unwrap(),
    WsClientEvent::Protocol(WsEvent::Connected)
  );
  let event = tokio::time::timeout(Duration::from_secs(2), client.next_event())
    .await
    .unwrap()
    .unwrap();
  assert_eq!(event, WsClientEvent::ReconnectRequired);
  let state = connector.0.lock().unwrap();
  assert_eq!(state.sent, [WsFrame::Ping(Vec::new())]);
  assert!(state.reads <= 10);
}

#[test]
fn disabled_timers_leave_the_read_unbounded() {
  let heartbeat = HeartbeatConfig::new().with_ping_interval_ms(0);
  let cfg = WsSessionConfig::new()
    .with_heartbeat(heartbeat)
    .with_max_connection_lifetime_ms(0)
    .with_listen_key_keepalive_ms(0);
  assert_eq!(timer_poll_interval(cfg, false), None);
  assert_eq!(timer_poll_interval(cfg, true), None);
}

#[tokio::test]
async fn idle_next_event_preserves_disabled_keepalive_and_rollover_timers() {
  let heartbeat = HeartbeatConfig::new().with_ping_interval_ms(0);
  let disabled = WsSessionConfig::new()
    .with_heartbeat(heartbeat)
    .with_max_connection_lifetime_ms(0)
    .with_listen_key_keepalive_ms(0);
  let connector = MockConnector::default();
  let mut client = AsyncWsClient::connect(
    &connector,
    &WsClientOptions::futures_mainnet().with_session_config(disabled),
  )
  .await
  .unwrap();
  client.next_event().await.unwrap();
  assert!(
    tokio::time::timeout(Duration::from_millis(30), client.next_event())
      .await
      .is_err()
  );
  let state = connector.0.lock().unwrap();
  assert_eq!(state.reads, 1);
  assert!(state.sent.is_empty());
  drop(state);

  let keepalive = disabled.with_listen_key_keepalive_ms(10);
  let connector = MockConnector::default();
  let options = WsClientOptions::futures_mainnet()
    .with_user_stream(ListenKey::from("private"))
    .with_session_config(keepalive);
  let mut client = AsyncWsClient::connect(&connector, &options).await.unwrap();
  client.next_event().await.unwrap();
  assert_eq!(
    tokio::time::timeout(Duration::from_secs(2), client.next_event())
      .await
      .unwrap()
      .unwrap(),
    WsClientEvent::KeepaliveListenKey
  );
  assert!(connector.0.lock().unwrap().sent.is_empty());

  let rollover = disabled.with_max_connection_lifetime_ms(10);
  let connector = MockConnector::default();
  let options = WsClientOptions::futures_mainnet().with_session_config(rollover);
  let mut client = AsyncWsClient::connect(&connector, &options).await.unwrap();
  client.next_event().await.unwrap();
  assert_eq!(
    tokio::time::timeout(Duration::from_secs(2), client.next_event())
      .await
      .unwrap()
      .unwrap(),
    WsClientEvent::ReconnectRequired
  );
  assert!(connector.0.lock().unwrap().sent.is_empty());
}
