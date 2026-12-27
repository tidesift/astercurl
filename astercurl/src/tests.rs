use super::VERSION;

#[test]
fn version_is_non_empty() {
  assert!(!VERSION.is_empty());
}

#[cfg(all(feature = "std", feature = "transport"))]
mod http_core_tests {
  use core::{
    fmt,
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
    time::Duration,
  };
  use std::{collections::VecDeque, sync::Mutex};

  use astercurl_proto::{
    AuthRequirement, EncodedBody, EncodedRequest, EndpointHost, Endpoints, HttpMethod, Network,
    network::{
      RETRY_AFTER_HEADER, X_MBX_ORDER_COUNT_1M_HEADER, X_MBX_ORDER_COUNT_10S_HEADER,
      X_MBX_USED_WEIGHT_1M_HEADER,
    },
  };
  use astercurl_types::Utf8Bytes;
  use tidecurl_transport::{
    AsyncHttpTransport, BoxHttpFuture, RawHttpRequest, RawHttpResponse, SyncHttpTransport,
    http_types::{HeaderMap, HeaderName, HeaderValue, StatusCode, Version, header::CONTENT_TYPE},
  };

  use crate::http::{AsyncHttpClient, SyncHttpClient, build_raw_request, parse_response_headers};

  fn block_on<F: Future>(fut: F) -> F::Output {
    let mut cx = Context::from_waker(Waker::noop());
    let mut fut = Box::pin(fut);
    loop {
      match Pin::as_mut(&mut fut).poll(&mut cx) {
        Poll::Ready(out) => return out,
        Poll::Pending => std::thread::yield_now(),
      }
    }
  }

  #[derive(Debug, Clone, PartialEq, Eq)]
  struct MockErr(&'static str);

  impl fmt::Display for MockErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
      f.write_str(self.0)
    }
  }

  impl std::error::Error for MockErr {}

  struct MockHttp {
    requests: Mutex<Vec<RawHttpRequest>>,
    responses: Mutex<VecDeque<Result<RawHttpResponse, MockErr>>>,
  }

  impl MockHttp {
    fn new(responses: Vec<Result<RawHttpResponse, MockErr>>) -> Self {
      Self {
        requests: Mutex::new(Vec::new()),
        responses: Mutex::new(responses.into()),
      }
    }

    fn take_requests(&self) -> Vec<RawHttpRequest> {
      core::mem::take(&mut *self.requests.lock().unwrap())
    }
  }

  impl SyncHttpTransport for MockHttp {
    type Error = MockErr;

    fn send(&self, request: RawHttpRequest) -> Result<RawHttpResponse, Self::Error> {
      self.requests.lock().unwrap().push(request);
      self
        .responses
        .lock()
        .unwrap()
        .pop_front()
        .unwrap_or(Err(MockErr("no mock HTTP response queued")))
    }
  }

  impl AsyncHttpTransport for MockHttp {
    type Error = MockErr;

    fn send<'a>(
      &'a self,
      request: RawHttpRequest,
    ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
      let result = SyncHttpTransport::send(self, request);
      Box::pin(async move { result })
    }
  }

  #[test]
  fn raw_request_headers_and_send_encoded_without_serde() {
    let ep = Endpoints::mainnet();
    let encoded = EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/order"),
      EncodedBody::FormUrlEncoded(b"symbol=BTCUSDT&side=BUY".to_vec()),
      AuthRequirement::AgentSigned,
      1,
      false,
    );
    let raw = build_raw_request(&ep, encoded.clone()).unwrap();
    assert_eq!(raw.method(), HttpMethod::Post);
    assert_eq!(raw.url(), "https://fapi.asterdex.com/fapi/v3/order");
    assert_eq!(
      raw.headers().get(CONTENT_TYPE).unwrap().to_str().unwrap(),
      "application/x-www-form-urlencoded"
    );

    let mut hdrs = HeaderMap::new();
    hdrs.insert(
      HeaderName::from_static(X_MBX_USED_WEIGHT_1M_HEADER),
      HeaderValue::from_static("42"),
    );
    hdrs.insert(
      HeaderName::from_static(X_MBX_ORDER_COUNT_10S_HEADER),
      HeaderValue::from_static("3"),
    );
    hdrs.insert(
      HeaderName::from_static(X_MBX_ORDER_COUNT_1M_HEADER),
      HeaderValue::from_static("12"),
    );
    hdrs.insert(
      HeaderName::from_static(RETRY_AFTER_HEADER),
      HeaderValue::from_static("7"),
    );
    let resp = RawHttpResponse::new(StatusCode::OK, Version::HTTP_11, hdrs, b"{}".to_vec());
    let parsed = parse_response_headers(resp.headers());
    assert_eq!(parsed.used_weight_1m(), Some(42));
    assert_eq!(parsed.order_count_10s(), Some(3));
    assert_eq!(parsed.order_count_1m(), Some(12));
    assert_eq!(parsed.retry_after(), Some(Duration::from_secs(7)));

    let failed: crate::FailedResponse<astercurl_proto::DecodeError> = resp
      .clone()
      .decode_with(|_| {
        Err::<(), _>(astercurl_proto::DecodeError::InvalidUtf8(
          Utf8Bytes::from_static("bad utf8"),
        ))
      })
      .unwrap_err();
    let failed_http: crate::http::FailedResponse<astercurl_proto::DecodeError> = failed;
    let failed_transport: crate::transport::FailedResponse<astercurl_proto::DecodeError> =
      failed_http;
    let decode_err: crate::HttpClientError<MockErr> = failed_transport.into();
    assert!(decode_err.is_decode());

    let sync_client =
      SyncHttpClient::official(Network::Mainnet, MockHttp::new(vec![Ok(resp.clone())]));
    let out = sync_client.send_encoded(encoded.clone()).unwrap();
    assert_eq!(out.status_code(), 200);
    assert_eq!(sync_client.transport().take_requests().len(), 1);

    let async_client = AsyncHttpClient::official(Network::Testnet, MockHttp::new(vec![Ok(resp)]));
    let out2 = block_on(async_client.send_encoded(encoded)).unwrap();
    assert_eq!(out2.status_code(), 200);
    let reqs = async_client.transport().take_requests();
    assert_eq!(reqs.len(), 1);
    assert_eq!(
      reqs[0].url(),
      "https://fapi.asterdex-testnet.com/fapi/v3/order"
    );
  }

  #[cfg(feature = "ureq")]
  #[test]
  fn ureq_http_client_constructs_from_options() {
    use astercurl_proto::EndpointOptions;
    use tidecurl_transport::HttpClientOptions;

    let client = crate::UreqHttpClient::mainnet();
    assert_eq!(client.endpoints().network(), Network::Mainnet);
    let tn = crate::UreqHttpClient::testnet();
    assert_eq!(tn.endpoints().network(), Network::Testnet);
    let custom = crate::UreqHttpClient::from_options(
      &EndpointOptions::official(Network::Testnet),
      &HttpClientOptions::new().with_timeout(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(custom.endpoints().network(), Network::Testnet);
    let bad_opts = crate::UreqHttpClient::from_options(
      &EndpointOptions::official(Network::Mainnet),
      &HttpClientOptions::new().with_timeout(Duration::ZERO),
    )
    .unwrap_err();
    assert!(bad_opts.is_options());
  }

  #[cfg(feature = "reqwest")]
  #[test]
  fn reqwest_http_client_constructs_from_options() {
    use astercurl_proto::EndpointOptions;
    use tidecurl_transport::HttpClientOptions;

    let client = crate::ReqwestHttpClient::testnet();
    assert_eq!(client.endpoints().network(), Network::Testnet);
    let mn = crate::ReqwestHttpClient::mainnet();
    assert_eq!(mn.endpoints().network(), Network::Mainnet);
    let custom = crate::ReqwestHttpClient::from_options(
      &EndpointOptions::official(Network::Mainnet),
      &HttpClientOptions::new().with_timeout(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(custom.endpoints().network(), Network::Mainnet);
    let bad_opts = crate::ReqwestHttpClient::from_options(
      &EndpointOptions::official(Network::Mainnet),
      &HttpClientOptions::new().with_timeout(Duration::ZERO),
    )
    .unwrap_err();
    assert!(bad_opts.is_options());
  }
}

#[cfg(all(feature = "std", feature = "transport", feature = "serde"))]
mod transport_tests {
  use core::{
    fmt,
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
    time::Duration,
  };
  use std::{collections::VecDeque, sync::Mutex};

  use astercurl_proto::{
    AgentCredentials, AgentSigner, DepthApplyOutcome, EndpointOptions, HttpMethod, JsonCodec,
    L2BookState, Network, SerdeJson, SignatureHex, SigningError, V3SignPayload, WsEvent,
    WsOutbound, WsSession, WsSessionConfig,
    http::{
      chain::GetAccountPrivacy,
      futures::{CreateListenKey, GetServerTime, Ping},
      spot::SpotPing,
    },
  };
  use astercurl_types::{
    AccountPrivacyStatus, Decimal, Empty, ListenKey, NonceUs, NonceWindow, Symbol, TimestampMs,
    UpdateId,
    rest::futures::OrderBook,
    ws::{WsDepthUpdate, WsStreamName},
  };
  use tidecurl_transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsFrame,
    http_types::{HeaderMap, StatusCode, Version},
  };

  use crate::{
    http::{AsyncHttpClient, SyncHttpClient},
    ws::{AsyncWsClient, SyncWsClient, WsClientEvent, WsClientOptions},
  };

  fn block_on<F: Future>(fut: F) -> F::Output {
    let mut cx = Context::from_waker(Waker::noop());
    let mut fut = Box::pin(fut);
    loop {
      match Pin::as_mut(&mut fut).poll(&mut cx) {
        Poll::Ready(out) => return out,
        Poll::Pending => std::thread::yield_now(),
      }
    }
  }

  #[derive(Debug, Clone, PartialEq, Eq)]
  struct MockErr(&'static str);

  impl fmt::Display for MockErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
      f.write_str(self.0)
    }
  }

  impl std::error::Error for MockErr {}

  struct FixedSigner {
    sig: SignatureHex,
  }

  impl FixedSigner {
    fn sample() -> Self {
      let mut raw = String::from("0x");
      for _ in 0..130 {
        raw.push('a');
      }
      Self {
        sig: SignatureHex::parse(&raw).unwrap(),
      }
    }
  }

  impl AgentSigner for FixedSigner {
    fn sign_v3(&self, _payload: &V3SignPayload) -> Result<SignatureHex, SigningError> {
      Ok(self.sig.clone())
    }
  }

  struct MockHttp {
    requests: Mutex<Vec<RawHttpRequest>>,
    responses: Mutex<VecDeque<Result<RawHttpResponse, MockErr>>>,
  }

  impl MockHttp {
    fn new(responses: Vec<Result<RawHttpResponse, MockErr>>) -> Self {
      Self {
        requests: Mutex::new(Vec::new()),
        responses: Mutex::new(responses.into()),
      }
    }

    fn take_requests(&self) -> Vec<RawHttpRequest> {
      core::mem::take(&mut *self.requests.lock().unwrap())
    }
  }

  impl SyncHttpTransport for MockHttp {
    type Error = MockErr;

    fn send(&self, request: RawHttpRequest) -> Result<RawHttpResponse, Self::Error> {
      self.requests.lock().unwrap().push(request);
      self
        .responses
        .lock()
        .unwrap()
        .pop_front()
        .unwrap_or(Err(MockErr("no mock HTTP response queued")))
    }
  }

  impl AsyncHttpTransport for MockHttp {
    type Error = MockErr;

    fn send<'a>(
      &'a self,
      request: RawHttpRequest,
    ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
      let result = SyncHttpTransport::send(self, request);
      Box::pin(async move { result })
    }
  }

  fn raw_response(status: u16, body: &[u8]) -> RawHttpResponse {
    RawHttpResponse::new(
      StatusCode::from_u16(status).unwrap(),
      Version::HTTP_11,
      HeaderMap::new(),
      body.to_vec(),
    )
  }

  #[test]
  fn sync_and_async_http_clients_route_hosts_and_sign_v3_requests() {
    let creds = AgentCredentials::try_new(
      "0x1111111111111111111111111111111111111111",
      "0x2222222222222222222222222222222222222222",
    )
    .unwrap();
    let signer = FixedSigner::sample();

    let sync_mock = MockHttp::new(vec![
      Ok(raw_response(200, br#"{"serverTime":1797007823043}"#)),
      Ok(raw_response(200, b"{}")),
      Ok(raw_response(200, br#"{"listenKey":"lk_sync_1"}"#)),
      Err(MockErr("connection reset")),
    ]);
    let client = SyncHttpClient::official(Network::Mainnet, sync_mock);
    let st = client.execute(&GetServerTime).unwrap().into_body();
    assert_eq!(st.server_time(), TimestampMs::new(1_797_007_823_043));
    assert_eq!(client.execute(&SpotPing).unwrap().into_body(), Empty);

    // Unsigned execute rejects AgentSigned endpoints before network I/O.
    let missing = client.execute(&CreateListenKey).unwrap_err();
    assert!(missing.is_missing_agent_signer());

    let lk = client
      .execute_signed(
        &CreateListenKey,
        &creds,
        NonceUs::new(100),
        Some(NonceWindow::try_new(5_000).unwrap()),
        &signer,
      )
      .unwrap()
      .into_body();
    assert_eq!(lk.listen_key().as_str(), "lk_sync_1");

    let transport_err = client.execute(&Ping).unwrap_err();
    assert!(transport_err.is_transport());

    let reqs = client.transport().take_requests();
    assert_eq!(reqs.len(), 4);
    assert_eq!(reqs[0].url(), "https://fapi.asterdex.com/fapi/v3/time");
    assert_eq!(reqs[1].url(), "https://sapi.asterdex.com/api/v3/ping");
    assert_eq!(reqs[2].method(), HttpMethod::Post);
    assert_eq!(reqs[2].url(), "https://fapi.asterdex.com/fapi/v3/listenKey");
    let body_str = core::str::from_utf8(reqs[2].body_bytes()).unwrap();
    assert!(body_str.contains("nonce=100"));
    assert!(body_str.contains("nonceWindow=5000"));
    assert!(body_str.contains("signature=0x"));

    // AsyncHttpClient across custom ChainRest endpoint.
    let custom_ep = EndpointOptions::official(Network::Testnet)
      .with_chain_rest_url("https://chain.proxy.example");
    let async_client = AsyncHttpClient::from_endpoint_options(
      &custom_ep,
      MockHttp::new(vec![Ok(raw_response(200, br#"{"status":"PRIVATE"}"#))]),
    )
    .unwrap();
    let privacy = block_on(async_client.execute_signed(
      &GetAccountPrivacy,
      &creds,
      NonceUs::new(200),
      None,
      &signer,
    ))
    .unwrap()
    .into_body();
    assert_eq!(privacy.status(), AccountPrivacyStatus::Private);
    let async_reqs = async_client.transport().take_requests();
    assert_eq!(async_reqs.len(), 1);
    assert!(
      async_reqs[0]
        .url()
        .starts_with("https://chain.proxy.example/aster-chain/v3/account/status?")
    );
    assert!(async_reqs[0].url().contains("signature=0x"));
  }

  struct MockWs {
    sent: Vec<WsFrame>,
    inbound: VecDeque<Option<WsFrame>>,
    closed: bool,
    fail_next_write: bool,
  }

  impl MockWs {
    fn new(inbound: Vec<Option<WsFrame>>) -> Self {
      Self {
        sent: Vec::new(),
        inbound: inbound.into(),
        closed: false,
        fail_next_write: false,
      }
    }
  }

  impl SyncWsTransport for MockWs {
    type Error = MockErr;

    fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
      self.sent.push(frame);
      if core::mem::take(&mut self.fail_next_write) {
        Err(MockErr("mock write failed"))
      } else {
        Ok(())
      }
    }

    fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
      Ok(self.inbound.pop_front().unwrap_or(Some(WsFrame::Close)))
    }

    fn close(&mut self) -> Result<(), Self::Error> {
      self.closed = true;
      Ok(())
    }
  }

  impl AsyncWsTransport for MockWs {
    type Error = MockErr;

    fn send_frame(&mut self, frame: WsFrame) -> BoxWsFuture<'_, Result<(), Self::Error>> {
      let res = SyncWsTransport::send_frame(self, frame);
      Box::pin(async move { res })
    }

    fn read_frame(&mut self) -> BoxWsFuture<'_, Result<Option<WsFrame>, Self::Error>> {
      let frame = self.inbound.pop_front().flatten();
      Box::pin(async move { Ok(frame) })
    }

    fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
      let res = SyncWsTransport::close(self);
      Box::pin(async move { res })
    }
  }

  struct MockWsConnector {
    seen_url: Mutex<Option<String>>,
    inbound: Mutex<Vec<Option<WsFrame>>>,
  }

  impl MockWsConnector {
    fn new(inbound: Vec<Option<WsFrame>>) -> Self {
      Self {
        seen_url: Mutex::new(None),
        inbound: Mutex::new(inbound),
      }
    }
  }

  impl SyncWsConnector for MockWsConnector {
    type Transport = MockWs;

    fn connect(
      &self,
      options: &ResolvedWsConnectOptions,
    ) -> Result<Self::Transport, <Self::Transport as SyncWsTransport>::Error> {
      *self.seen_url.lock().unwrap() = Some(options.ws_url().to_owned());
      let frames = core::mem::take(&mut *self.inbound.lock().unwrap());
      Ok(MockWs::new(frames))
    }
  }

  impl AsyncWsConnector for MockWsConnector {
    type Transport = MockWs;

    fn connect<'a>(
      &'a self,
      options: &'a ResolvedWsConnectOptions,
    ) -> BoxWsFuture<'a, Result<Self::Transport, <Self::Transport as AsyncWsTransport>::Error>>
    {
      let res = SyncWsConnector::connect(self, options);
      Box::pin(async move { res })
    }
  }

  #[test]
  fn decimal_json_rejects_excess_precision_and_preserves_scale() {
    let codec = SerdeJson;
    assert!(
      codec
        .decode_slice::<Decimal>(br#""0.00000000000000000000000000001""#)
        .is_err()
    );

    let smallest: Decimal = codec
      .decode_slice(br#""0.0000000000000000000000000001""#)
      .unwrap();
    assert_eq!(smallest, Decimal::from_scaled_u64(1, 28).unwrap());
    assert_eq!(smallest.scale(), 28);

    let scaled: Decimal = codec.decode_slice(br#""2.00""#).unwrap();
    assert_eq!(scaled.scale(), 2);
    let encoded = codec.encode_vec(&scaled).unwrap();
    assert_eq!(encoded.as_slice(), br#""2.00""#);
    let round_trip: Decimal = codec.decode_slice(&encoded).unwrap();
    assert_eq!(round_trip, scaled);
    assert_eq!(round_trip.scale(), 2);
    assert!(codec.decode_slice::<Decimal>(b"2.00").is_err());
  }

  #[test]
  fn l2_book_rejects_excess_precision_without_deleting_level() {
    let codec = SerdeJson;
    let snapshot: OrderBook = codec
      .decode_slice(br#"{"lastUpdateId":100,"bids":[["100","2"]],"asks":[]}"#)
      .unwrap();
    let mut book = L2BookState::new(Symbol::from("BTCUSDT"));
    book.apply_snapshot(&snapshot);

    let update = codec.decode_slice::<WsDepthUpdate>(
      br#"{"E":1,"s":"BTCUSDT","U":101,"u":101,"pu":100,"b":[["100","0.00000000000000000000000000001"]],"a":[]}"#,
    );
    if let Ok(delta) = &update {
      assert_eq!(book.apply_futures_delta(delta), DepthApplyOutcome::Applied);
    }
    assert_eq!(
      book.best_bid(),
      Some((Decimal::from(100_u32), Decimal::from(2_u32)))
    );
    assert_eq!(book.last_update_id(), Some(UpdateId::new(100)));
    assert!(update.is_err());

    let zero: WsDepthUpdate = codec
      .decode_slice(br#"{"E":1,"s":"BTCUSDT","U":101,"u":101,"pu":100,"b":[["100","0"]],"a":[]}"#)
      .unwrap();
    assert_eq!(book.apply_futures_delta(&zero), DepthApplyOutcome::Applied);
    assert_eq!(book.best_bid(), None);
    assert_eq!(book.last_update_id(), Some(UpdateId::new(101)));
  }

  fn queue_subscriptions(session: &mut WsSession) -> ([WsStreamName; 2], [u64; 2]) {
    let streams = [
      WsStreamName::book_ticker(&Symbol::from("BTCUSDT")),
      WsStreamName::book_ticker(&Symbol::from("ETHUSDT")),
    ];
    let ids = [
      session
        .subscribe([streams[0].clone()], &SerdeJson)
        .unwrap()
        .unwrap(),
      session
        .subscribe([streams[1].clone()], &SerdeJson)
        .unwrap()
        .unwrap(),
    ];
    (streams, ids)
  }

  fn assert_disconnected_and_replay(
    session: &mut WsSession,
    streams: &[WsStreamName; 2],
    stale_ids: [u64; 2],
  ) {
    assert!(!session.is_connected());
    assert_eq!(session.desired_subscriptions(), streams.as_slice());
    assert!(session.confirmed_subscriptions().is_empty());

    session.on_connected(10, &SerdeJson).unwrap();
    let outbound = session.poll_outbound().expect("expected replay");
    let WsOutbound::SendText(text) = outbound else {
      panic!("expected replay text frame, got {outbound:?}");
    };
    let replay: serde_json::Value = SerdeJson.decode_slice(text.as_str().as_bytes()).unwrap();
    assert_eq!(replay["method"], "SUBSCRIBE");
    assert_eq!(
      replay["params"],
      serde_json::json!([streams[0].as_str(), streams[1].as_str()])
    );
    assert!(session.poll_outbound().is_none());

    let replay_id = replay["id"].as_u64().unwrap();
    assert!(!stale_ids.contains(&replay_id));
    for id in stale_ids {
      session
        .on_text(&format!(r#"{{"result":null,"id":{id}}}"#), 11, &SerdeJson)
        .unwrap();
    }
    assert!(session.confirmed_subscriptions().is_empty());
    session
      .on_text(
        &format!(r#"{{"result":null,"id":{replay_id}}}"#),
        12,
        &SerdeJson,
      )
      .unwrap();
    assert_eq!(session.confirmed_subscriptions(), streams.as_slice());
  }

  #[test]
  fn sync_ws_write_failure_discards_queued_controls() {
    let connector = MockWsConnector::new(vec![]);
    let mut client =
      SyncWsClient::connect(&connector, &WsClientOptions::futures_mainnet()).unwrap();
    let (streams, ids) = queue_subscriptions(client.session_mut());
    client.transport_mut().fail_next_write = true;
    assert!(client.flush_outbound().unwrap_err().is_transport());
    let _ = client.flush_outbound();
    assert_eq!(client.transport().sent.len(), 1);
    assert!(matches!(client.transport().sent[0], WsFrame::Text(_)));
    assert_disconnected_and_replay(client.session_mut(), &streams, ids);
  }

  #[test]
  fn async_ws_write_failure_discards_queued_controls() {
    let connector = MockWsConnector::new(vec![]);
    let mut client = block_on(AsyncWsClient::connect(
      &connector,
      &WsClientOptions::futures_mainnet(),
    ))
    .unwrap();
    let (streams, ids) = queue_subscriptions(client.session_mut());
    client.transport_mut().fail_next_write = true;
    assert!(
      block_on(client.flush_outbound())
        .unwrap_err()
        .is_transport()
    );
    let _ = block_on(client.flush_outbound());
    assert_eq!(client.transport().sent.len(), 1);
    assert!(matches!(client.transport().sent[0], WsFrame::Text(_)));
    assert_disconnected_and_replay(client.session_mut(), &streams, ids);
  }

  #[test]
  fn disconnect_discards_queued_controls_before_replay() {
    let mut session = WsSession::new(WsSessionConfig::new());
    session.on_connected(0, &SerdeJson).unwrap();
    let (streams, ids) = queue_subscriptions(&mut session);
    session.on_disconnected();
    assert!(session.poll_outbound().is_none());
    assert_disconnected_and_replay(&mut session, &streams, ids);
  }

  #[test]
  fn sync_ws_ping_and_pong_write_failures_discard_queued_controls() {
    for ping in [true, false] {
      let connector = MockWsConnector::new(vec![]);
      let mut client =
        SyncWsClient::connect(&connector, &WsClientOptions::futures_mainnet()).unwrap();
      let failed_frame = if ping {
        client.session_mut().tick(20_000);
        WsFrame::Ping(vec![])
      } else {
        client.session_mut().on_ping(vec![7], 1);
        WsFrame::Pong(vec![7])
      };
      let (streams, ids) = queue_subscriptions(client.session_mut());
      client.transport_mut().fail_next_write = true;
      assert!(client.flush_outbound().unwrap_err().is_transport());
      let _ = client.flush_outbound();
      assert_eq!(client.transport().sent.as_slice(), &[failed_frame]);
      assert_disconnected_and_replay(client.session_mut(), &streams, ids);
    }
  }

  #[test]
  fn async_ws_ping_and_pong_write_failures_discard_queued_controls() {
    for ping in [true, false] {
      let connector = MockWsConnector::new(vec![]);
      let mut client = block_on(AsyncWsClient::connect(
        &connector,
        &WsClientOptions::futures_mainnet(),
      ))
      .unwrap();
      let failed_frame = if ping {
        client.session_mut().tick(20_000);
        WsFrame::Ping(vec![])
      } else {
        client.session_mut().on_ping(vec![7], 1);
        WsFrame::Pong(vec![7])
      };
      let (streams, ids) = queue_subscriptions(client.session_mut());
      client.transport_mut().fail_next_write = true;
      assert!(
        block_on(client.flush_outbound())
          .unwrap_err()
          .is_transport()
      );
      let _ = block_on(client.flush_outbound());
      assert_eq!(client.transport().sent.as_slice(), &[failed_frame]);
      assert_disconnected_and_replay(client.session_mut(), &streams, ids);
    }
  }

  #[test]
  fn sync_and_async_ws_clients_connect_subscribe_and_reply_pings() {
    let sym = Symbol::from("BTCUSDT");
    let stream = WsStreamName::book_ticker(&sym);
    let options = WsClientOptions::futures_mainnet();
    let ack = r#"{"result":null,"id":1}"#;
    let combined = r#"{"stream":"btcusdt@bookTicker","data":{"e":"bookTicker","u":56,"s":"BTCUSDT","b":"95000.0","B":"1.0","a":"95000.5","A":"2.0"}}"#;

    let sync_conn = MockWsConnector::new(vec![
      Some(WsFrame::Ping(vec![9, 8])),
      Some(WsFrame::Text(ack.to_owned())),
      Some(WsFrame::Text(combined.to_owned())),
      Some(WsFrame::Close),
    ]);
    let mut client = SyncWsClient::connect(&sync_conn, &options).unwrap();
    assert_eq!(
      sync_conn.seen_url.lock().unwrap().as_deref(),
      Some("wss://fstream.asterdex.com/stream")
    );
    assert_eq!(
      client
        .next_event(Some(Duration::from_millis(50)))
        .unwrap()
        .unwrap(),
      WsClientEvent::Protocol(WsEvent::Connected)
    );
    assert_eq!(client.subscribe([stream.clone()]).unwrap(), Some(1));

    let ev1 = client
      .next_event(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert!(matches!(ev1.as_protocol(), Some(WsEvent::ControlAck(_))));
    assert!(client.transport().sent.contains(&WsFrame::Pong(vec![9, 8])));
    assert_eq!(
      client.session().confirmed_subscriptions(),
      core::slice::from_ref(&stream)
    );

    let ev2 = client
      .next_event(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert!(matches!(
      ev2.into_protocol(),
      Some(WsEvent::CombinedMarketEvent { .. })
    ));

    assert!(client.next_event(None).unwrap_err().is_closed());
    client.close().unwrap();
    assert!(client.transport().closed);

    // Async user stream URL + Debug redaction check.
    let user_opts =
      WsClientOptions::spot_testnet().with_user_stream(ListenKey::from("top_secret_lk"));
    let dbg = format!("{user_opts:?}");
    assert!(!dbg.contains("top_secret_lk"));

    let async_conn = MockWsConnector::new(vec![
      Some(WsFrame::Text(
        r#"{"e":"listenKeyExpired","E":1797007825000,"listenKey":"expired"}"#.to_owned(),
      )),
      Some(WsFrame::Close),
    ]);
    let mut async_client = block_on(AsyncWsClient::connect(&async_conn, &user_opts)).unwrap();
    assert_eq!(
      async_conn.seen_url.lock().unwrap().as_deref(),
      Some("wss://sstream.asterdex-testnet.com/ws/top_secret_lk")
    );
    assert_eq!(
      block_on(async_client.next_event()).unwrap(),
      WsClientEvent::from(WsEvent::Connected)
    );
    let exp = block_on(async_client.next_event()).unwrap();
    assert!(matches!(
      exp.as_protocol(),
      Some(WsEvent::ListenKeyExpired(_))
    ));
    assert!(block_on(async_client.next_event()).unwrap_err().is_closed());
    block_on(async_client.close()).unwrap();
    assert!(async_client.transport().closed);
  }

  #[cfg(feature = "tungstenite")]
  #[test]
  fn tungstenite_ws_client_validates_options_before_connect() {
    let bad_opts = WsClientOptions::mainnet().with_endpoints(
      EndpointOptions::official(Network::Mainnet).with_futures_ws_url("https://not-ws.example"),
    );
    assert!(
      crate::TungsteniteWsClient::connect_default(&bad_opts)
        .unwrap_err()
        .is_endpoint_config()
    );
  }

  #[cfg(feature = "tokio-tungstenite")]
  #[test]
  fn tokio_tungstenite_ws_client_validates_options_before_connect() {
    let bad_opts = WsClientOptions::mainnet().with_endpoints(
      EndpointOptions::official(Network::Mainnet).with_futures_ws_url("https://not-ws.example"),
    );
    assert!(
      block_on(crate::TokioTungsteniteWsClient::connect_default(&bad_opts))
        .unwrap_err()
        .is_endpoint_config()
    );
  }
}
