//! Transport-blind AsterDEX V3 WebSocket session state machine built on `tidecurl_utils`.

use std::{
  boxed::Box,
  collections::{BTreeMap, VecDeque},
  vec::Vec,
};

use astercurl_types::{
  ApiError, ErrorCode, ThinVec, Utf8Bytes,
  ws::{
    WsCombinedEnvelope, WsControlRequest, WsControlResponse, WsListenKeyExpired, WsMarketEvent,
    WsStreamName, WsUserEvent,
  },
};
use tidecurl_utils::{
  HeartbeatAction, HeartbeatConfig, HeartbeatTracker, JsonCodec, SubscriptionSet,
  http::trim_ascii_whitespace, utf8_from_string,
};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError, WsProtocolError},
  network::{LISTEN_KEY_KEEPALIVE_INTERVAL_MS, WS_MAX_CONNECTION_LIFETIME_MS},
};

/// Timing and framing configuration for [`WsSession`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct WsSessionConfig {
  /// Heartbeat ping/pong idle timeouts.
  #[view(new(init(value = HeartbeatConfig::new())))]
  heartbeat: HeartbeatConfig,
  /// Maximum connection lifetime in milliseconds before triggering a proactive reconnect (`0`
  /// disables; AsterDEX enforces 24 hours).
  #[view(new(init(value = WS_MAX_CONNECTION_LIFETIME_MS)))]
  max_connection_lifetime_ms: u64,
  /// Periodic `listenKey` keepalive reminder interval in milliseconds (`0` disables; recommended
  /// 30 minutes).
  #[view(new(init(value = LISTEN_KEY_KEEPALIVE_INTERVAL_MS)))]
  listen_key_keepalive_ms: u64,
  /// Whether this session uses combined `/stream` envelope framing.
  #[view(new(init(value = false)))]
  combined: bool,
}

impl Default for WsSessionConfig {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Outbound transport action emitted by [`WsSession`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsOutbound {
  /// Send a UTF-8 JSON WebSocket text frame (`SUBSCRIBE`, `UNSUBSCRIBE`, etc.).
  SendText(Utf8Bytes),
  /// Send a WebSocket protocol Ping frame.
  SendPing,
  /// Send a WebSocket protocol Pong frame echoing the server's Ping payload.
  SendPong(Vec<u8>),
  /// Caller should issue `PUT /fapi/v3/listenKey` or `PUT /api/v3/listenKey` to extend the user
  /// stream TTL before the 60-minute expiry.
  KeepaliveListenKey,
  /// Close the current transport socket and reconnect (pong timeout or 24-hour rollover).
  Reconnect,
}

/// Inbound protocol event emitted by [`WsSession`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsEvent {
  /// Transport connection established and any desired subscriptions queued for replay.
  Connected,
  /// Transport connection closed; desired subscriptions retained for the next reconnect.
  Disconnected,
  /// Server acknowledged a control RPC request (`SUBSCRIBE`, `UNSUBSCRIBE`, `LIST_SUBSCRIPTIONS`,
  /// `SET_PROPERTY`, `GET_PROPERTY`).
  ControlAck(WsControlResponse),
  /// Server rejected a control RPC request with a structured [`ApiError`].
  ServerError {
    /// Echoed correlation ID, if present.
    id: Option<u64>,
    /// Structured server error payload.
    error: ApiError,
  },
  /// Raw public market data push event (`/ws/<stream>`).
  MarketEvent(Box<WsMarketEvent>),
  /// Raw array of public market data push events (for example, `!markPrice@arr` or `!ticker@arr`).
  MarketEvents(ThinVec<WsMarketEvent>),
  /// Combined-stream market data envelope (`/stream`).
  CombinedMarketEvent {
    /// Source stream topic name.
    stream: WsStreamName,
    /// Decoded market event payload.
    event: Box<WsMarketEvent>,
  },
  /// Combined-stream array market data envelope (`/stream` for `!arr` streams).
  CombinedMarketEvents {
    /// Source stream topic name.
    stream: WsStreamName,
    /// Decoded array of market events.
    events: ThinVec<WsMarketEvent>,
  },
  /// Private user data stream event (`ACCOUNT_UPDATE`, `ORDER_TRADE_UPDATE`, `MARGIN_CALL`, etc.).
  UserEvent(Box<WsUserEvent>),
  /// Private user data `listenKeyExpired` event; caller must recreate the listen key and
  /// reconnect.
  ListenKeyExpired(WsListenKeyExpired),
}

/// Deterministic, clock-free Sans-I/O AsterDEX V3 WebSocket session state machine.
#[derive(Debug, Clone)]
pub struct WsSession {
  config: WsSessionConfig,
  connected: bool,
  connected_at_ms: Option<u64>,
  has_listen_key: bool,
  last_keepalive_ms: Option<u64>,
  heartbeat: HeartbeatTracker,
  subscriptions: SubscriptionSet<WsStreamName>,
  next_rpc_id: u64,
  pending_subscribes: BTreeMap<u64, Vec<WsStreamName>>,
  pending_unsubscribes: BTreeMap<u64, Vec<WsStreamName>>,
  outbound: VecDeque<WsOutbound>,
  events: VecDeque<WsEvent>,
}

impl WsSession {
  /// Creates a new disconnected [`WsSession`] with `config`.
  #[inline]
  pub const fn new(config: WsSessionConfig) -> Self {
    Self {
      config,
      connected: false,
      connected_at_ms: None,
      has_listen_key: false,
      last_keepalive_ms: None,
      heartbeat: HeartbeatTracker::new(config.heartbeat(), 0),
      subscriptions: SubscriptionSet::new(),
      next_rpc_id: 1,
      pending_subscribes: BTreeMap::new(),
      pending_unsubscribes: BTreeMap::new(),
      outbound: VecDeque::new(),
      events: VecDeque::new(),
    }
  }

  /// Marks this session as carrying a private user-data `listenKey`, enabling periodic
  /// [`WsOutbound::KeepaliveListenKey`] reminders on [`WsSession::tick`].
  #[inline]
  #[must_use]
  pub const fn with_listen_key(mut self) -> Self {
    self.has_listen_key = true;
    self
  }

  /// Updates whether this session has an active `listenKey` and resets the keepalive timer to
  /// `now_ms`.
  #[inline]
  pub fn set_has_listen_key(&mut self, active: bool, now_ms: u64) {
    self.has_listen_key = active;
    self.last_keepalive_ms = if active { Some(now_ms) } else { None };
  }

  /// Returns the session configuration.
  #[inline]
  pub const fn config(&self) -> WsSessionConfig {
    self.config
  }

  /// Returns `true` when the transport is marked connected.
  #[inline]
  pub const fn is_connected(&self) -> bool {
    self.connected
  }

  /// Returns all desired stream subscriptions registered on this session.
  #[inline]
  pub fn desired_subscriptions(&self) -> &[WsStreamName] {
    self.subscriptions.desired()
  }

  /// Returns all server-confirmed stream subscriptions on the active connection.
  #[inline]
  pub fn confirmed_subscriptions(&self) -> &[WsStreamName] {
    self.subscriptions.confirmed()
  }

  /// Pops the next outbound transport action, if any.
  #[inline]
  pub fn poll_outbound(&mut self) -> Option<WsOutbound> {
    self.outbound.pop_front()
  }

  /// Pops the next decoded inbound protocol event, if any.
  #[inline]
  pub fn poll_event(&mut self) -> Option<WsEvent> {
    self.events.pop_front()
  }

  fn alloc_id(&mut self) -> u64 {
    let id = self.next_rpc_id;
    self.next_rpc_id = self.next_rpc_id.saturating_add(1);
    id
  }

  fn enqueue_control<C: JsonCodec>(
    &mut self,
    req: &WsControlRequest,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    let bytes = codec.encode_vec(req).map_err(EncodeError::from)?;
    let text = std::string::String::from_utf8(bytes)
      .map_err(|_| DecodeError::InvalidUtf8(Utf8Bytes::from_static("non-UTF-8 control frame")))?;
    self
      .outbound
      .push_back(WsOutbound::SendText(utf8_from_string(text)));
    Ok(())
  }

  /// Notifies the session that the WebSocket transport connected at `now_ms`.
  ///
  /// Resets heartbeat/lifetime timers and replays all desired stream subscriptions in a single
  /// `SUBSCRIBE` RPC frame if any are registered.
  pub fn on_connected<C: JsonCodec>(
    &mut self,
    now_ms: u64,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    self.on_connected_with_streams(now_ms, core::iter::empty(), codec)
  }

  /// Marks the transport connected with streams already selected by the connection URL.
  ///
  /// URL streams become desired and confirmed without a duplicate `SUBSCRIBE`; any other desired
  /// streams are replayed. User-data listen keys are not public stream subscriptions.
  pub fn on_connected_with_streams<C: JsonCodec>(
    &mut self,
    now_ms: u64,
    url_streams: impl IntoIterator<Item = WsStreamName>,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    self.outbound.clear();
    self.connected = true;
    self.connected_at_ms = Some(now_ms);
    if self.has_listen_key {
      self.last_keepalive_ms = Some(now_ms);
    }
    self.heartbeat.reset(now_ms);
    self.subscriptions.on_disconnected();
    self.pending_subscribes.clear();
    self.pending_unsubscribes.clear();
    self.events.push_back(WsEvent::Connected);

    for stream in url_streams {
      self.subscriptions.add_desired(stream.clone());
      self.subscriptions.mark_confirmed(stream);
    }
    let replay: Vec<WsStreamName> = self
      .subscriptions
      .desired()
      .iter()
      .filter(|stream| !self.subscriptions.is_confirmed(stream))
      .cloned()
      .collect();
    if !replay.is_empty() {
      let id = self.alloc_id();
      let req = WsControlRequest::subscribe(id, replay.clone());
      self.enqueue_control(&req, codec)?;
      self.pending_subscribes.insert(id, replay);
    }
    Ok(())
  }

  /// Notifies the session that the WebSocket transport closed.
  pub fn on_disconnected(&mut self) {
    self.outbound.clear();
    self.connected = false;
    self.connected_at_ms = None;
    self.subscriptions.on_disconnected();
    self.pending_subscribes.clear();
    self.pending_unsubscribes.clear();
    self.events.push_back(WsEvent::Disconnected);
  }

  /// Registers one or more stream topics and, when connected, queues a `SUBSCRIBE` control frame
  /// for newly added topics. Returns the assigned RPC correlation ID if a frame was queued.
  pub fn subscribe<C: JsonCodec>(
    &mut self,
    streams: impl IntoIterator<Item = WsStreamName>,
    codec: &C,
  ) -> Result<Option<u64>, WsProtocolError> {
    let mut newly_added = Vec::new();
    for stream in streams {
      if self.subscriptions.add_desired(stream.clone()) {
        newly_added.push(stream);
      }
    }
    if !self.connected || newly_added.is_empty() {
      return Ok(None);
    }
    let id = self.alloc_id();
    let req = WsControlRequest::subscribe(id, newly_added.clone());
    self.enqueue_control(&req, codec)?;
    self.pending_subscribes.insert(id, newly_added);
    Ok(Some(id))
  }

  /// Removes one or more stream topics and, when connected, queues an `UNSUBSCRIBE` control frame
  /// for removed topics. Returns the assigned RPC correlation ID if a frame was queued.
  pub fn unsubscribe<C: JsonCodec>(
    &mut self,
    streams: impl IntoIterator<Item = WsStreamName>,
    codec: &C,
  ) -> Result<Option<u64>, WsProtocolError> {
    let mut removed = Vec::new();
    for stream in streams {
      if let Some(old) = self.subscriptions.remove_desired(&stream) {
        removed.push(old);
      }
    }
    if !self.connected || removed.is_empty() {
      return Ok(None);
    }
    let id = self.alloc_id();
    let req = WsControlRequest::unsubscribe(id, removed.clone());
    self.enqueue_control(&req, codec)?;
    self.pending_unsubscribes.insert(id, removed);
    Ok(Some(id))
  }

  /// Records an inbound server WebSocket Ping frame at `now_ms` and queues a matching Pong reply.
  pub fn on_ping(&mut self, payload: Vec<u8>, now_ms: u64) {
    self.heartbeat.on_activity(now_ms);
    self.outbound.push_back(WsOutbound::SendPong(payload));
  }

  /// Records an inbound server WebSocket Pong frame at `now_ms`.
  #[inline]
  pub fn on_pong(&mut self, now_ms: u64) {
    self.heartbeat.on_activity(now_ms);
  }

  /// Evaluates heartbeat, 24-hour connection rollover, and 30-minute `listenKey` keepalive timers
  /// at `now_ms`.
  pub fn tick(&mut self, now_ms: u64) {
    if !self.connected {
      return;
    }
    if let Some(connected_at) = self.connected_at_ms
      && self.config.max_connection_lifetime_ms() > 0
      && now_ms.saturating_sub(connected_at) >= self.config.max_connection_lifetime_ms()
    {
      self.outbound.push_back(WsOutbound::Reconnect);
      return;
    }

    match self.heartbeat.tick(now_ms) {
      HeartbeatAction::None => {}
      HeartbeatAction::SendPing => self.outbound.push_back(WsOutbound::SendPing),
      HeartbeatAction::Reconnect => {
        self.outbound.push_back(WsOutbound::Reconnect);
        return;
      }
    }

    if self.has_listen_key && self.config.listen_key_keepalive_ms() > 0 {
      let anchor = self
        .last_keepalive_ms
        .or(self.connected_at_ms)
        .unwrap_or(now_ms);
      if now_ms.saturating_sub(anchor) >= self.config.listen_key_keepalive_ms() {
        self.last_keepalive_ms = Some(now_ms);
        self.outbound.push_back(WsOutbound::KeepaliveListenKey);
      }
    }
  }

  /// Processes an inbound UTF-8 WebSocket text frame received at `now_ms`.
  pub fn on_text<C: JsonCodec>(
    &mut self,
    text: &str,
    now_ms: u64,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    self.heartbeat.on_activity(now_ms);
    let trimmed = trim_ascii_whitespace(text.as_bytes());
    if trimmed.is_empty() {
      return Ok(());
    }

    if trimmed[0] == b'[' {
      let events: ThinVec<WsMarketEvent> =
        codec.decode_slice(trimmed).map_err(DecodeError::from)?;
      self.events.push_back(WsEvent::MarketEvents(events));
      return Ok(());
    }

    if let Ok(event) = codec.decode_slice::<WsMarketEvent>(trimmed) {
      self.events.push_back(WsEvent::MarketEvent(Box::new(event)));
      return Ok(());
    }

    if let Ok(event) = codec.decode_slice::<WsUserEvent>(trimmed) {
      match event {
        WsUserEvent::ListenKeyExpired(expired) => {
          self.events.push_back(WsEvent::ListenKeyExpired(expired));
        }
        other => self.events.push_back(WsEvent::UserEvent(Box::new(other))),
      }
      return Ok(());
    }

    if let Ok(env) = codec.decode_slice::<WsCombinedEnvelope<WsMarketEvent>>(trimmed) {
      let stream = env.stream().clone();
      let event = env.data().clone();
      self.events.push_back(WsEvent::CombinedMarketEvent {
        stream,
        event: Box::new(event),
      });
      return Ok(());
    }

    if let Ok(env) = codec.decode_slice::<WsCombinedEnvelope<ThinVec<WsMarketEvent>>>(trimmed) {
      let stream = env.stream().clone();
      let events = env.data().clone();
      self
        .events
        .push_back(WsEvent::CombinedMarketEvents { stream, events });
      return Ok(());
    }

    #[derive(serde::Deserialize)]
    #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
    struct FlatError {
      #[serde(default)]
      id: Option<u64>,
      code: ErrorCode,
      msg: Utf8Bytes,
    }

    if let Ok(error) = codec.decode_slice::<FlatError>(trimmed) {
      self.handle_server_error(error.id, ApiError::new(error.code, error.msg));
      return Ok(());
    }

    match codec.decode_slice::<WsControlResponse>(trimmed) {
      Ok(resp) if resp.result().is_some() || resp.error().is_some() => {
        self.handle_control_response(resp);
        Ok(())
      }
      Ok(_) => Err(WsProtocolError::Decode(DecodeError::from(
        tidecurl_utils::JsonError::new("unrecognized AsterDEX WebSocket JSON object"),
      ))),
      Err(err) => Err(WsProtocolError::Decode(DecodeError::from(err))),
    }
  }

  fn handle_control_response(&mut self, resp: WsControlResponse) {
    if let Some(error) = resp.error() {
      self.handle_server_error(resp.id(), error.clone());
      return;
    }

    if let Some(id) = resp.id() {
      if let Some(streams) = self.pending_subscribes.remove(&id) {
        for stream in streams {
          if self.subscriptions.is_desired(&stream) {
            self.subscriptions.mark_confirmed(stream);
          }
        }
      }
      self.pending_unsubscribes.remove(&id);
    }
    self.events.push_back(WsEvent::ControlAck(resp));
  }

  fn handle_server_error(&mut self, id: Option<u64>, error: ApiError) {
    if let Some(id) = id {
      self.pending_subscribes.remove(&id);
      self.pending_unsubscribes.remove(&id);
    }
    self.events.push_back(WsEvent::ServerError { id, error });
  }
}

#[cfg(test)]
mod tests;
