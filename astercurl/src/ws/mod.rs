//! Synchronous and asynchronous WebSocket clients for AsterDEX V3 market and user data streams
//! (`fstream` and `sstream`) built on [`tidecurl_transport`] and [`astercurl_proto::ws`].

use core::{future::Future, task::Poll, time::Duration};
use std::{collections::VecDeque, time::Instant};

use astercurl_proto::{
  DecodeError, EncodeError, EndpointConfigError, EndpointHost, EndpointOptions, Endpoints,
  JsonCodec, Network, SerdeJson, WsEvent, WsOutbound, WsProtocolError, WsSession, WsSessionConfig,
};
use astercurl_types::{ListenKey, Utf8Bytes, ws::WsStreamName};
use tidecurl_transport::{
  AsyncWsConnector, AsyncWsTransport, ResolvedWsConnectOptions, SyncWsConnector, SyncWsTransport,
  WsConnectOptions, WsFrame, WsOptionsError,
};
#[cfg(feature = "tokio-tungstenite")]
use tidecurl_transport::{TokioTungsteniteConnector, TokioTungsteniteTransport};
#[cfg(feature = "tungstenite")]
use tidecurl_transport::{TungsteniteConnector, TungsteniteTransport};
use vitrina::View;

/// Error returned by [`SyncWsClient`] and [`AsyncWsClient`].
#[derive(Debug, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsClientError<E> {
  /// AsterDEX endpoint configuration validation failed.
  #[error("invalid AsterDEX endpoint configuration: {0}")]
  EndpointConfig(#[from] EndpointConfigError),

  /// WebSocket connection option validation failed.
  #[error("invalid WebSocket connection options: {0}")]
  Options(#[from] WsOptionsError),

  /// AsterDEX WebSocket protocol encoding, decoding, or server RPC error occurred.
  #[error("AsterDEX WebSocket protocol error: {0}")]
  Protocol(#[from] WsProtocolError),

  /// The backing WebSocket transport failed.
  #[error("WebSocket transport failed: {0}")]
  Transport(#[source] E),

  /// The WebSocket stream closed cleanly or reached EOF.
  #[error("WebSocket connection closed")]
  Closed,
}

/// Event delivered by [`SyncWsClient`] and [`AsyncWsClient`], combining decoded [`WsEvent`] values
/// with lifecycle actions signaled by [`WsSession`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsClientEvent {
  /// Decoded protocol event emitted by [`WsSession`].
  Protocol(WsEvent),
  /// The `listenKey` keepalive interval elapsed; caller should issue `PUT /fapi/v3/listenKey` or
  /// `PUT /api/v3/listenKey` before the 60-minute TTL expires.
  KeepaliveListenKey,
  /// Heartbeat pong timeout or 24-hour maximum connection lifetime elapsed; caller should close
  /// the socket and reconnect.
  ReconnectRequired,
}

impl WsClientEvent {
  /// Returns the inner [`WsEvent`] reference if this event is [`WsClientEvent::Protocol`].
  #[inline]
  pub const fn as_protocol(&self) -> Option<&WsEvent> {
    match self {
      Self::Protocol(ev) => Some(ev),
      Self::KeepaliveListenKey | Self::ReconnectRequired => None,
    }
  }

  /// Consumes `self` and returns the inner [`WsEvent`] if this event is
  /// [`WsClientEvent::Protocol`].
  #[inline]
  pub fn into_protocol(self) -> Option<WsEvent> {
    match self {
      Self::Protocol(ev) => Some(ev),
      Self::KeepaliveListenKey | Self::ReconnectRequired => None,
    }
  }
}

impl From<WsEvent> for WsClientEvent {
  #[inline]
  fn from(event: WsEvent) -> Self {
    Self::Protocol(event)
  }
}

/// Target AsterDEX WebSocket stream mode selected by [`WsClientOptions`].
///
/// [`ListenKey`] redacts itself in `Debug` output.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsTarget {
  /// Combined stream endpoint (`/stream` or `/stream?streams=<s1>/<s2>`) supporting dynamic
  /// `SUBSCRIBE` / `UNSUBSCRIBE` RPC control frames.
  Combined(Vec<WsStreamName>),
  /// Raw single-stream endpoint (`/ws/<stream>`).
  RawStream(WsStreamName),
  /// Private user-data stream endpoint (`/ws/<listen_key>`), enabling periodic `listenKey`
  /// keepalive reminders on [`WsSession`].
  UserStream(ListenKey),
}

/// Configuration bundle for connecting a [`SyncWsClient`] or [`AsyncWsClient`] to AsterDEX Futures
/// (`fstream`) or Spot (`sstream`) WebSocket streams.
///
/// Both [`ListenKey`] and [`WsConnectOptions`] redact secret credentials and raw URLs in `Debug`
/// output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WsClientOptions {
  endpoints: EndpointOptions,
  host: EndpointHost,
  target: WsTarget,
  connect: WsConnectOptions,
  session: WsSessionConfig,
}

impl Default for WsClientOptions {
  #[inline]
  fn default() -> Self {
    Self::mainnet()
  }
}

impl WsClientOptions {
  /// Creates combined-stream WebSocket options targeting AsterDEX Mainnet Futures (`fstream`).
  #[inline]
  pub fn mainnet() -> Self {
    Self::futures_mainnet()
  }

  /// Creates combined-stream WebSocket options targeting AsterDEX Testnet Futures (`fstream`).
  #[inline]
  pub fn testnet() -> Self {
    Self::futures_testnet()
  }

  /// Creates combined-stream WebSocket options targeting AsterDEX Mainnet Futures (`fstream`).
  #[inline]
  pub fn futures_mainnet() -> Self {
    Self::futures(Network::Mainnet)
  }

  /// Creates combined-stream WebSocket options targeting AsterDEX Testnet Futures (`fstream`).
  #[inline]
  pub fn futures_testnet() -> Self {
    Self::futures(Network::Testnet)
  }

  /// Creates combined-stream WebSocket options targeting AsterDEX Futures (`fstream`) on
  /// `network`.
  #[inline]
  pub fn futures(network: Network) -> Self {
    Self::official(network, EndpointHost::FuturesWs)
  }

  /// Creates combined-stream WebSocket options targeting AsterDEX Mainnet Spot (`sstream`).
  #[inline]
  pub fn spot_mainnet() -> Self {
    Self::spot(Network::Mainnet)
  }

  /// Creates combined-stream WebSocket options targeting AsterDEX Testnet Spot (`sstream`).
  #[inline]
  pub fn spot_testnet() -> Self {
    Self::spot(Network::Testnet)
  }

  /// Creates combined-stream WebSocket options targeting AsterDEX Spot (`sstream`) on `network`.
  #[inline]
  pub fn spot(network: Network) -> Self {
    Self::official(network, EndpointHost::SpotWs)
  }

  /// Creates combined-stream WebSocket options targeting `network` and `host`.
  #[inline]
  pub fn official(network: Network, host: EndpointHost) -> Self {
    Self {
      endpoints: EndpointOptions::official(network),
      host,
      target: WsTarget::Combined(Vec::new()),
      connect: WsConnectOptions::new(network.base_url(host)),
      session: WsSessionConfig::new().with_combined(true),
    }
  }

  /// Replaces the AsterDEX endpoint options.
  #[must_use]
  #[inline]
  pub fn with_endpoints(mut self, endpoints: EndpointOptions) -> Self {
    self.endpoints = endpoints;
    self
  }

  /// Selects the target AsterDEX WebSocket host ([`EndpointHost::FuturesWs`] or
  /// [`EndpointHost::SpotWs`]).
  #[must_use]
  #[inline]
  pub const fn with_host(mut self, host: EndpointHost) -> Self {
    self.host = host;
    self
  }

  /// Replaces the target stream mode and aligns [`WsSessionConfig::combined`] accordingly.
  #[must_use]
  #[inline]
  pub fn with_target(mut self, target: WsTarget) -> Self {
    self.session = self.session.with_combined(target.is_combined());
    self.target = target;
    self
  }

  /// Targets a combined stream endpoint (`/stream` or `/stream?streams=...`) with optional initial
  /// URL-embedded streams.
  #[must_use]
  #[inline]
  pub fn with_combined_streams(self, streams: impl IntoIterator<Item = WsStreamName>) -> Self {
    self.with_target(WsTarget::Combined(streams.into_iter().collect()))
  }

  /// Targets a raw single-stream endpoint (`/ws/<stream>`).
  #[must_use]
  #[inline]
  pub fn with_raw_stream(self, stream: WsStreamName) -> Self {
    self.with_target(WsTarget::RawStream(stream))
  }

  /// Targets a private user-data stream endpoint (`/ws/<listen_key>`).
  #[must_use]
  #[inline]
  pub fn with_user_stream(self, listen_key: ListenKey) -> Self {
    self.with_target(WsTarget::UserStream(listen_key))
  }

  /// Replaces the underlying [`WsConnectOptions`] (timeouts, extra headers, reconnect policy).
  ///
  /// The target URL on `connect` is overwritten during [`resolve`](Self::resolve) with the
  /// resolved AsterDEX stream URL.
  #[must_use]
  #[inline]
  pub fn with_connect_options(mut self, connect: WsConnectOptions) -> Self {
    self.connect = connect;
    self
  }

  /// Replaces the Sans-I/O [`WsSessionConfig`].
  #[must_use]
  #[inline]
  pub const fn with_session_config(mut self, session: WsSessionConfig) -> Self {
    self.session = session;
    self
  }

  /// Returns the endpoint options.
  #[inline]
  pub const fn endpoints(&self) -> &EndpointOptions {
    &self.endpoints
  }

  /// Returns the selected target [`EndpointHost`].
  #[inline]
  pub const fn host(&self) -> EndpointHost {
    self.host
  }

  /// Returns the selected [`WsTarget`].
  #[inline]
  pub const fn target(&self) -> &WsTarget {
    &self.target
  }

  /// Returns the base transport connection options.
  #[inline]
  pub const fn connect_options(&self) -> &WsConnectOptions {
    &self.connect
  }

  /// Returns the Sans-I/O session configuration.
  #[inline]
  pub const fn session_config(&self) -> WsSessionConfig {
    self.session
  }

  /// Validates endpoints, target parameters, and transport connection options into resolved
  /// descriptors.
  pub fn resolve(
    &self,
  ) -> Result<
    (Endpoints, ResolvedWsConnectOptions, WsSessionConfig),
    WsClientError<core::convert::Infallible>,
  > {
    resolve_parts(self)
  }
}

fn resolve_parts<E>(
  options: &WsClientOptions,
) -> Result<(Endpoints, ResolvedWsConnectOptions, WsSessionConfig), WsClientError<E>> {
  let endpoints = options.endpoints.resolve()?;
  let url = match &options.target {
    WsTarget::Combined(streams) => {
      let mut unique = Vec::new();
      for stream in streams {
        if !unique.contains(stream) {
          unique.push(stream.clone());
        }
      }
      endpoints.ws_combined_stream_url(options.host, &unique)
    }
    WsTarget::RawStream(stream) => endpoints.ws_raw_stream_url(options.host, stream),
    WsTarget::UserStream(listen_key) => {
      if listen_key.as_str().trim().is_empty() {
        return Err(WsClientError::Protocol(WsProtocolError::Encode(
          EncodeError::InvalidParameter(Utf8Bytes::from_static("listenKey must not be empty")),
        )));
      }
      endpoints.ws_user_stream_url(options.host, listen_key)
    }
  };
  let resolved = options.connect.clone().with_url(url.as_str()).resolve()?;
  Ok((endpoints, resolved, options.session))
}

fn elapsed_ms(started_at: Instant) -> u64 {
  u64::try_from(started_at.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn text_from_bytes(bytes: Vec<u8>) -> Result<String, WsProtocolError> {
  String::from_utf8(bytes).map_err(|_| {
    WsProtocolError::Decode(DecodeError::InvalidUtf8(Utf8Bytes::from_static(
      "non-UTF-8 WebSocket frame",
    )))
  })
}

fn timer_poll_interval(config: WsSessionConfig, has_listen_key: bool) -> Option<Duration> {
  let mut min_ms: Option<u64> = None;
  let mut consider = |ms: u64| {
    if ms > 0 {
      min_ms = Some(min_ms.map_or(ms, |cur| cur.min(ms)));
    }
  };
  let hb = config.heartbeat();
  if hb.ping_interval_ms() > 0 {
    consider(hb.ping_interval_ms());
    consider(hb.pong_timeout_ms().max(1));
  }
  consider(config.max_connection_lifetime_ms());
  if has_listen_key {
    consider(config.listen_key_keepalive_ms());
  }
  min_ms.map(Duration::from_millis)
}

fn build_connected_session<C: JsonCodec>(
  options: &WsClientOptions,
  session_cfg: WsSessionConfig,
  now_ms: u64,
  codec: &C,
) -> Result<WsSession, WsProtocolError> {
  let mut session = WsSession::new(session_cfg);
  if options.target.is_user_stream() {
    session = session.with_listen_key();
  }
  let streams: Vec<_> = match &options.target {
    WsTarget::Combined(streams) => streams.clone(),
    WsTarget::RawStream(stream) => vec![stream.clone()],
    WsTarget::UserStream(_) => Vec::new(),
  };
  session.on_connected_with_streams(now_ms, streams, codec)?;
  Ok(session)
}

/// Synchronous AsterDEX V3 WebSocket client driving [`WsSession`] over any [`SyncWsTransport`].
#[derive(Debug)]
pub struct SyncWsClient<T> {
  endpoints: Endpoints,
  session: WsSession,
  transport: T,
  pending_events: VecDeque<WsClientEvent>,
  started_at: Instant,
  has_listen_key: bool,
}

impl<T> SyncWsClient<T> {
  /// Returns the resolved AsterDEX [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsSession`].
  #[inline]
  pub const fn session(&self) -> &WsSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsSession {
    &mut self.session
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing WebSocket transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  /// Returns the polling interval derived from the active heartbeat, `listenKey` keepalive, and
  /// 24-hour rollover timers, or `None` when all timers are disabled.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    timer_poll_interval(self.session.config(), self.has_listen_key)
  }

  fn poll_buffered_event(&mut self) -> Option<WsClientEvent> {
    if let Some(ev) = self.session.poll_event() {
      return Some(WsClientEvent::Protocol(ev));
    }
    self.pending_events.pop_front()
  }
}

impl<T: SyncWsTransport> SyncWsClient<T> {
  /// Establishes a synchronous AsterDEX WebSocket connection using `connector` and `options`.
  pub fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: SyncWsConnector<Transport = T>,
  {
    let (endpoints, resolved, session_cfg) = resolve_parts(options)?;
    let transport = connector
      .connect(&resolved)
      .map_err(WsClientError::Transport)?;
    let started_at = Instant::now();
    let session = build_connected_session(options, session_cfg, 0, &SerdeJson)?;
    let mut client = Self {
      endpoints,
      session,
      transport,
      pending_events: VecDeque::new(),
      started_at,
      has_listen_key: options.target.is_user_stream(),
    };
    client.flush_outbound()?;
    Ok(client)
  }

  /// Flushes all pending outbound transport frames from [`WsSession`], buffering lifecycle
  /// signals ([`WsClientEvent::KeepaliveListenKey`] and [`WsClientEvent::ReconnectRequired`]) for
  /// delivery by [`next_event`](Self::next_event).
  pub fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      let frame = match action {
        WsOutbound::SendText(text) => WsFrame::Text(text.as_str().to_owned()),
        WsOutbound::SendPing => WsFrame::Ping(Vec::new()),
        WsOutbound::SendPong(payload) => WsFrame::Pong(payload),
        WsOutbound::KeepaliveListenKey => {
          self
            .pending_events
            .push_back(WsClientEvent::KeepaliveListenKey);
          continue;
        }
        WsOutbound::Reconnect => {
          self
            .pending_events
            .push_back(WsClientEvent::ReconnectRequired);
          continue;
        }
        _ => continue,
      };
      if let Err(error) = self.transport.send_frame(frame) {
        self.session.on_disconnected();
        return Err(WsClientError::Transport(error));
      }
      sent += 1;
    }
    Ok(sent)
  }

  /// Registers one or more stream subscriptions and flushes a `SUBSCRIBE` control frame using the
  /// default JSON codec.
  #[inline]
  pub fn subscribe(
    &mut self,
    streams: impl IntoIterator<Item = WsStreamName>,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    self.subscribe_with_codec(streams, &SerdeJson)
  }

  /// Registers one or more stream subscriptions and flushes a `SUBSCRIBE` control frame using a
  /// custom [`JsonCodec`].
  pub fn subscribe_with_codec<C: JsonCodec>(
    &mut self,
    streams: impl IntoIterator<Item = WsStreamName>,
    codec: &C,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    let id = self.session.subscribe(streams, codec)?;
    self.flush_outbound()?;
    Ok(id)
  }

  /// Removes one or more stream subscriptions and flushes an `UNSUBSCRIBE` control frame using the
  /// default JSON codec.
  #[inline]
  pub fn unsubscribe(
    &mut self,
    streams: impl IntoIterator<Item = WsStreamName>,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    self.unsubscribe_with_codec(streams, &SerdeJson)
  }

  /// Removes one or more stream subscriptions and flushes an `UNSUBSCRIBE` control frame using a
  /// custom [`JsonCodec`].
  pub fn unsubscribe_with_codec<C: JsonCodec>(
    &mut self,
    streams: impl IntoIterator<Item = WsStreamName>,
    codec: &C,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    let id = self.session.unsubscribe(streams, codec)?;
    self.flush_outbound()?;
    Ok(id)
  }

  /// Advances session timers, flushes outbound frames, and waits up to `read_timeout` for the next
  /// [`WsClientEvent`] using the default JSON codec.
  ///
  /// Returns `Ok(None)` when `read_timeout` (or a timer poll tick without a lifecycle event)
  /// elapses before another frame arrives.
  #[inline]
  pub fn next_event(
    &mut self,
    read_timeout: Option<Duration>,
  ) -> Result<Option<WsClientEvent>, WsClientError<T::Error>> {
    self.next_event_with_codec(read_timeout, &SerdeJson)
  }

  /// Advances session timers, flushes outbound frames, and waits up to `read_timeout` for the next
  /// [`WsClientEvent`] using a custom [`JsonCodec`].
  pub fn next_event_with_codec<C: JsonCodec>(
    &mut self,
    read_timeout: Option<Duration>,
    codec: &C,
  ) -> Result<Option<WsClientEvent>, WsClientError<T::Error>> {
    loop {
      if let Some(ev) = self.poll_buffered_event() {
        return Ok(Some(ev));
      }
      if !self.session.is_connected() {
        return Err(WsClientError::Closed);
      }
      self.session.tick(elapsed_ms(self.started_at));
      self.flush_outbound()?;
      if let Some(ev) = self.poll_buffered_event() {
        return Ok(Some(ev));
      }

      let effective_timeout = match (read_timeout, self.next_timeout_delay()) {
        (Some(user), Some(session)) => Some(user.min(session)),
        (Some(user), None) => Some(user),
        (None, Some(session)) => Some(session),
        (None, None) => None,
      };

      let frame = match self.transport.read_frame(effective_timeout) {
        Ok(frame) => frame,
        Err(error) => {
          self.session.on_disconnected();
          return Err(WsClientError::Transport(error));
        }
      };
      match frame {
        Some(WsFrame::Text(text)) => {
          self
            .session
            .on_text(&text, elapsed_ms(self.started_at), codec)?;
          self.flush_outbound()?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          self
            .session
            .on_text(&text, elapsed_ms(self.started_at), codec)?;
          self.flush_outbound()?;
        }
        Some(WsFrame::Ping(payload)) => {
          self.session.on_ping(payload, elapsed_ms(self.started_at));
          self.flush_outbound()?;
        }
        Some(WsFrame::Pong(_)) => {
          self.session.on_pong(elapsed_ms(self.started_at));
        }
        Some(WsFrame::Close) => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
        None => {
          self.session.tick(elapsed_ms(self.started_at));
          self.flush_outbound()?;
          return Ok(self.poll_buffered_event());
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake.
  pub fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self.transport.close().map_err(WsClientError::Transport)
  }
}

/// Asynchronous AsterDEX V3 WebSocket client driving [`WsSession`] over any [`AsyncWsTransport`].
#[derive(Debug)]
pub struct AsyncWsClient<T> {
  endpoints: Endpoints,
  session: WsSession,
  transport: T,
  pending_events: VecDeque<WsClientEvent>,
  started_at: Instant,
  has_listen_key: bool,
}

impl<T> AsyncWsClient<T> {
  /// Returns the resolved AsterDEX [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsSession`].
  #[inline]
  pub const fn session(&self) -> &WsSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsSession {
    &mut self.session
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing WebSocket transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  /// Returns the polling interval derived from the active heartbeat, `listenKey` keepalive, and
  /// 24-hour rollover timers, or `None` when all timers are disabled.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    timer_poll_interval(self.session.config(), self.has_listen_key)
  }

  fn poll_buffered_event(&mut self) -> Option<WsClientEvent> {
    if let Some(ev) = self.session.poll_event() {
      return Some(WsClientEvent::Protocol(ev));
    }
    self.pending_events.pop_front()
  }
}

impl<T: AsyncWsTransport> AsyncWsClient<T> {
  /// Establishes an asynchronous AsterDEX WebSocket connection using `connector` and `options`.
  pub async fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: AsyncWsConnector<Transport = T>,
  {
    let (endpoints, resolved, session_cfg) = resolve_parts(options)?;
    let transport = connector
      .connect(&resolved)
      .await
      .map_err(WsClientError::Transport)?;
    let started_at = Instant::now();
    let session = build_connected_session(options, session_cfg, 0, &SerdeJson)?;
    let mut client = Self {
      endpoints,
      session,
      transport,
      pending_events: VecDeque::new(),
      started_at,
      has_listen_key: options.target.is_user_stream(),
    };
    client.flush_outbound().await?;
    Ok(client)
  }

  /// Flushes all pending outbound transport frames asynchronously, buffering lifecycle signals
  /// ([`WsClientEvent::KeepaliveListenKey`] and [`WsClientEvent::ReconnectRequired`]) for delivery
  /// by [`next_event`](Self::next_event).
  ///
  /// If this future is cancelled during a write, discard the connection: the write may have started
  /// and queued controls belong to that connection. Record desired subscriptions before reconnecting.
  pub async fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      let frame = match action {
        WsOutbound::SendText(text) => WsFrame::Text(text.as_str().to_owned()),
        WsOutbound::SendPing => WsFrame::Ping(Vec::new()),
        WsOutbound::SendPong(payload) => WsFrame::Pong(payload),
        WsOutbound::KeepaliveListenKey => {
          self
            .pending_events
            .push_back(WsClientEvent::KeepaliveListenKey);
          continue;
        }
        WsOutbound::Reconnect => {
          self
            .pending_events
            .push_back(WsClientEvent::ReconnectRequired);
          continue;
        }
        _ => continue,
      };
      if let Err(error) = self.transport.send_frame(frame).await {
        self.session.on_disconnected();
        return Err(WsClientError::Transport(error));
      }
      sent += 1;
    }
    Ok(sent)
  }

  /// Advances heartbeat, `listenKey` keepalive, and 24-hour rollover timers against the monotonic
  /// clock, flushing any scheduled frames and returning the next buffered event, if any.
  pub async fn tick_timeout(&mut self) -> Result<Option<WsClientEvent>, WsClientError<T::Error>> {
    self.session.tick(elapsed_ms(self.started_at));
    self.flush_outbound().await?;
    Ok(self.poll_buffered_event())
  }

  /// Registers one or more stream subscriptions and flushes a `SUBSCRIBE` control frame
  /// asynchronously using the default JSON codec.
  #[inline]
  pub async fn subscribe(
    &mut self,
    streams: impl IntoIterator<Item = WsStreamName>,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    self.subscribe_with_codec(streams, &SerdeJson).await
  }

  /// Registers one or more stream subscriptions and flushes a `SUBSCRIBE` control frame
  /// asynchronously using a custom [`JsonCodec`].
  pub async fn subscribe_with_codec<C: JsonCodec>(
    &mut self,
    streams: impl IntoIterator<Item = WsStreamName>,
    codec: &C,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    let id = self.session.subscribe(streams, codec)?;
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Removes one or more stream subscriptions and flushes an `UNSUBSCRIBE` control frame
  /// asynchronously using the default JSON codec.
  #[inline]
  pub async fn unsubscribe(
    &mut self,
    streams: impl IntoIterator<Item = WsStreamName>,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    self.unsubscribe_with_codec(streams, &SerdeJson).await
  }

  /// Removes one or more stream subscriptions and flushes an `UNSUBSCRIBE` control frame
  /// asynchronously using a custom [`JsonCodec`].
  pub async fn unsubscribe_with_codec<C: JsonCodec>(
    &mut self,
    streams: impl IntoIterator<Item = WsStreamName>,
    codec: &C,
  ) -> Result<Option<u64>, WsClientError<T::Error>> {
    let id = self.session.unsubscribe(streams, codec)?;
    self.flush_outbound().await?;
    Ok(id)
  }

  /// Awaits the next [`WsClientEvent`] using the default JSON codec, automatically replying to
  /// RFC 6455 Ping frames.
  #[inline]
  pub async fn next_event(&mut self) -> Result<WsClientEvent, WsClientError<T::Error>> {
    self.next_event_with_codec(&SerdeJson).await
  }

  /// Awaits the next [`WsClientEvent`] using a custom [`JsonCodec`], automatically replying to
  /// RFC 6455 Ping frames and advancing timers while the transport is idle.
  ///
  /// The transport's `read_frame` future must be cancellation-safe: it can be dropped at a timer
  /// deadline and must retain any partially received frame for the next read. If this method is
  /// cancelled while sending a frame, discard the connection because the write may have begun and
  /// queued controls belong to that connection. Record desired subscriptions before reconnecting.
  pub async fn next_event_with_codec<C: JsonCodec>(
    &mut self,
    codec: &C,
  ) -> Result<WsClientEvent, WsClientError<T::Error>> {
    loop {
      if let Some(ev) = self.poll_buffered_event() {
        return Ok(ev);
      }
      if !self.session.is_connected() {
        return Err(WsClientError::Closed);
      }
      if let Some(ev) = self.tick_timeout().await? {
        return Ok(ev);
      }
      let frame = if let Some(timeout) = self.next_timeout_delay() {
        let mut read = self.transport.read_frame();
        let mut timer = core::pin::pin!(futures_timer::Delay::new(timeout));
        core::future::poll_fn(|cx| {
          if let Poll::Ready(result) = read.as_mut().poll(cx) {
            return Poll::Ready(Some(result));
          }
          if timer.as_mut().poll(cx).is_ready() {
            return Poll::Ready(None);
          }
          Poll::Pending
        })
        .await
      } else {
        Some(self.transport.read_frame().await)
      };
      let frame = match frame {
        None => continue,
        Some(Ok(frame)) => frame,
        Some(Err(error)) => {
          self.session.on_disconnected();
          return Err(WsClientError::Transport(error));
        }
      };
      match frame {
        Some(WsFrame::Text(text)) => {
          self
            .session
            .on_text(&text, elapsed_ms(self.started_at), codec)?;
          self.flush_outbound().await?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          self
            .session
            .on_text(&text, elapsed_ms(self.started_at), codec)?;
          self.flush_outbound().await?;
        }
        Some(WsFrame::Ping(payload)) => {
          self.session.on_ping(payload, elapsed_ms(self.started_at));
          self.flush_outbound().await?;
        }
        Some(WsFrame::Pong(_)) => {
          self.session.on_pong(elapsed_ms(self.started_at));
        }
        Some(WsFrame::Close) | None => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake asynchronously.
  pub async fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self
      .transport
      .close()
      .await
      .map_err(WsClientError::Transport)
  }
}

/// Blocking AsterDEX V3 WebSocket client backed by [`tidecurl_transport::TungsteniteTransport`].
#[cfg(feature = "tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tungstenite", feature = "serde")))
)]
pub type TungsteniteWsClient = SyncWsClient<TungsteniteTransport>;

#[cfg(feature = "tungstenite")]
impl TungsteniteWsClient {
  /// Connects synchronously to AsterDEX WebSocket streams using `tungstenite` and the shared
  /// default `rustls` configuration.
  pub fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TungsteniteTransport as SyncWsTransport>::Error>> {
    let connector = TungsteniteConnector::new();
    Self::connect(&connector, options)
  }
}

/// Asynchronous AsterDEX V3 WebSocket client backed by
/// [`tidecurl_transport::TokioTungsteniteTransport`].
#[cfg(feature = "tokio-tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tokio-tungstenite", feature = "serde")))
)]
pub type TokioTungsteniteWsClient = AsyncWsClient<TokioTungsteniteTransport>;

#[cfg(feature = "tokio-tungstenite")]
impl TokioTungsteniteWsClient {
  /// Connects asynchronously to AsterDEX WebSocket streams using `tokio-tungstenite` and the
  /// shared default `rustls` configuration.
  pub async fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TokioTungsteniteTransport as AsyncWsTransport>::Error>> {
    let connector = TokioTungsteniteConnector::new();
    Self::connect(&connector, options).await
  }
}

#[cfg(test)]
mod tests;
