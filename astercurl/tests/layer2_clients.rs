#![cfg(all(feature = "std", feature = "transport", feature = "serde"))]

use core::{
  fmt,
  future::Future,
  pin::Pin,
  task::{Context, Poll, Waker},
  time::Duration,
};
use std::{collections::VecDeque, sync::Mutex};

#[cfg(any(feature = "ureq", feature = "reqwest"))]
use astercurl::transport::HttpClientOptions;
use astercurl::{
  FailedResponse, HttpClientError,
  http::{AsyncHttpClient, SyncHttpClient, build_raw_request, parse_response_headers},
  proto::{
    AgentCredentials, AgentSigner, AuthRequirement, DecodeError, EncodedBody, EncodedRequest,
    EndpointHost, EndpointOptions, Endpoints, HttpMethod, Network, SerdeJson, SignatureHex,
    SigningError, V3SignPayload, WsEvent, WsSessionConfig,
    http::{
      builder::ApproveAgent,
      chain::GetAccountPrivacy,
      futures::{CreateListenKey, GetServerTime, Ping, PlaceOrder},
      spot::GetSpotDepth,
    },
    network::{
      RETRY_AFTER_HEADER, X_MBX_ORDER_COUNT_1M_HEADER, X_MBX_ORDER_COUNT_10S_HEADER,
      X_MBX_USED_WEIGHT_1M_HEADER,
    },
    ws::HeartbeatConfig,
  },
  transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsConnectOptions, WsFrame,
    http_types::{
      HeaderMap, HeaderName, HeaderValue, StatusCode, Version,
      header::{CONTENT_TYPE, SET_COOKIE},
    },
  },
  types::{
    AccountPrivacyStatus, AsterChainNetwork, ChainId, ClientOrderId, Empty, ErrorCode, EvmAddress,
    ListenKey, NonceUs, NonceWindow, OrderSide, OrderType, Symbol, TimestampMs, Utf8Bytes,
    WalletAddress,
    rest::{builder::ApproveAgentRequest, futures::NewOrderRequest},
    ws::WsStreamName,
  },
  ws::{AsyncWsClient, SyncWsClient, WsClientEvent, WsClientOptions, WsTarget},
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
      raw.push('b');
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

struct FailingSigner;

impl AgentSigner for FailingSigner {
  fn sign_v3(&self, _payload: &V3SignPayload) -> Result<SignatureHex, SigningError> {
    Err(SigningError::SignerFailed(Utf8Bytes::from_static(
      "hsm unavailable",
    )))
  }
}

#[derive(Debug)]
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
      .unwrap_or(Err(MockErr("no mock response")))
  }
}

impl AsyncHttpTransport for MockHttp {
  type Error = MockErr;

  fn send<'a>(
    &'a self,
    request: RawHttpRequest,
  ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
    let res = SyncHttpTransport::send(self, request);
    Box::pin(async move { res })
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

fn raw_response_with_headers(
  status: u16,
  version: Version,
  headers: &[(&'static str, &'static str)],
  body: &[u8],
) -> RawHttpResponse {
  let mut map = HeaderMap::new();
  for &(name, value) in headers {
    map.insert(
      HeaderName::from_static(name),
      HeaderValue::from_static(value),
    );
  }
  RawHttpResponse::new(
    StatusCode::from_u16(status).unwrap(),
    version,
    map,
    body.to_vec(),
  )
}

#[derive(Debug)]
struct MockWs {
  sent: Vec<WsFrame>,
  inbound: VecDeque<Result<Option<WsFrame>, MockErr>>,
  fail_send: bool,
  fail_close: bool,
  closed: bool,
}

impl MockWs {
  fn new(inbound: Vec<Result<Option<WsFrame>, MockErr>>) -> Self {
    Self {
      sent: Vec::new(),
      inbound: inbound.into(),
      fail_send: false,
      fail_close: false,
      closed: false,
    }
  }
}

impl SyncWsTransport for MockWs {
  type Error = MockErr;

  fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
    if self.fail_send {
      return Err(MockErr("send failed"));
    }
    self.sent.push(frame);
    Ok(())
  }

  fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
    self.inbound.pop_front().unwrap_or(Ok(Some(WsFrame::Close)))
  }

  fn close(&mut self) -> Result<(), Self::Error> {
    if self.fail_close {
      return Err(MockErr("close failed"));
    }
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
    let res = self.inbound.pop_front().unwrap_or(Ok(None));
    Box::pin(async move { res })
  }

  fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let res = SyncWsTransport::close(self);
    Box::pin(async move { res })
  }
}

#[derive(Debug)]
struct MockWsConnector {
  fail_connect: bool,
  seen_url: Mutex<Option<String>>,
  inbound: Mutex<Vec<Result<Option<WsFrame>, MockErr>>>,
}

impl MockWsConnector {
  fn new(inbound: Vec<Result<Option<WsFrame>, MockErr>>) -> Self {
    Self {
      fail_connect: false,
      seen_url: Mutex::new(None),
      inbound: Mutex::new(inbound),
    }
  }

  fn failing() -> Self {
    Self {
      fail_connect: true,
      seen_url: Mutex::new(None),
      inbound: Mutex::new(Vec::new()),
    }
  }
}

impl SyncWsConnector for MockWsConnector {
  type Transport = MockWs;

  fn connect(
    &self,
    options: &ResolvedWsConnectOptions,
  ) -> Result<Self::Transport, <Self::Transport as SyncWsTransport>::Error> {
    if self.fail_connect {
      return Err(MockErr("connect failed"));
    }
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
  ) -> BoxWsFuture<'a, Result<Self::Transport, <Self::Transport as AsyncWsTransport>::Error>> {
    let res = SyncWsConnector::connect(self, options);
    Box::pin(async move { res })
  }
}

#[test]
fn http_clients_sync_async_all_hosts_signing_codecs_and_errors() {
  let ep = Endpoints::mainnet();
  let json_req = EncodedRequest::new(
    EndpointHost::ChainRest,
    HttpMethod::Post,
    Utf8Bytes::from_static("/aster-chain/v3/test"),
    EncodedBody::Json(b"{}".to_vec()),
    AuthRequirement::Public,
    1,
    true,
  );
  let raw_json = build_raw_request(&ep, json_req).unwrap();
  assert_eq!(
    raw_json.url(),
    "https://chainapi.asterdex.com/aster-chain/v3/test"
  );
  assert_eq!(
    raw_json
      .headers()
      .get(CONTENT_TYPE)
      .unwrap()
      .to_str()
      .unwrap(),
    "application/json"
  );

  let empty_resp = raw_response(200, b"{}");
  assert_eq!(
    parse_response_headers(empty_resp.headers()).used_weight_1m(),
    None
  );

  let bad_opts = EndpointOptions::official(Network::Mainnet).with_futures_rest_url("ftp://bad");
  assert!(SyncHttpClient::from_endpoint_options(&bad_opts, MockHttp::new(vec![])).is_err());
  assert!(AsyncHttpClient::from_endpoint_options(&bad_opts, MockHttp::new(vec![])).is_err());

  let creds = AgentCredentials::try_new(
    "0x1111111111111111111111111111111111111111",
    "0x2222222222222222222222222222222222222222",
  )
  .unwrap();
  let signer = FixedSigner::sample();
  let bad_order = PlaceOrder::new(
    NewOrderRequest::new(Symbol::from("BTCUSDT"), OrderSide::Buy, OrderType::Market)
      .with_new_client_order_id(ClientOrderId::from("bad space id")),
  );
  let approve_req = ApproveAgentRequest::new(
    AsterChainNetwork::Mainnet,
    WalletAddress::try_new("0x1111111111111111111111111111111111111111").unwrap(),
    Utf8Bytes::from_static("bot"),
    EvmAddress::try_new("0x2222222222222222222222222222222222222222").unwrap(),
    TimestampMs::new(1_900_000_000_000),
    true,
    true,
    false,
    NonceUs::new(1),
    ChainId::new(56),
  )
  .with_signature(Utf8Bytes::from_static("0xsig"));

  // SyncHttpClient full surface.
  let depth_body = br#"{"lastUpdateId":100,"bids":[["95000.0","1.5"]],"asks":[["95001.0","3.0"]]}"#;
  let mut sync_client = SyncHttpClient::from_endpoint_options(
    &EndpointOptions::official(Network::Testnet),
    MockHttp::new(vec![
      Ok(raw_response(200, depth_body)),
      Ok(raw_response(200, b"{}")),
      Ok(raw_response(200, b"{}")),
      Ok(raw_response(200, br#"{"status":"PUBLIC"}"#)),
      Ok(raw_response(
        429,
        br#"{"code":-1003,"msg":"Too many requests"}"#,
      )),
      Ok(raw_response(503, b"service unavailable")),
    ]),
  )
  .unwrap();
  assert_eq!(sync_client.endpoints().network(), Network::Testnet);
  let _ = sync_client.transport_mut();

  // Encode error & signing error & missing agent signer checks.
  assert!(sync_client.execute(&bad_order).unwrap_err().is_encode());
  assert!(
    sync_client
      .execute_signed(&bad_order, &creds, NonceUs::new(1), None, &signer)
      .unwrap_err()
      .is_encode()
  );
  assert!(
    sync_client
      .execute(&GetAccountPrivacy)
      .unwrap_err()
      .is_missing_agent_signer()
  );
  let sign_err = sync_client
    .execute_signed(
      &CreateListenKey,
      &creds,
      NonceUs::new(2),
      None,
      &FailingSigner,
    )
    .unwrap_err();
  assert!(sign_err.is_signing());
  assert!(!sign_err.to_string().is_empty());

  // Public Spot depth with custom codec + MainWalletSigned ApproveAgent + Public via execute_signed.
  let spot_depth = sync_client
    .execute_with_codec(
      &GetSpotDepth::new(Symbol::from("ASTERUSDT")).with_limit(50),
      &SerdeJson,
    )
    .unwrap()
    .into_body();
  assert_eq!(spot_depth.bids().len(), 1);
  assert_eq!(
    sync_client
      .execute(&ApproveAgent::new(approve_req.clone()))
      .unwrap()
      .into_body(),
    Empty
  );
  assert_eq!(
    sync_client
      .execute_signed(&Ping, &creds, NonceUs::new(3), None, &signer)
      .unwrap()
      .into_body(),
    Empty
  );

  // AgentSigned with custom codec.
  let priv_resp = sync_client
    .execute_signed_with_codec(
      &GetAccountPrivacy,
      &creds,
      NonceUs::new(4),
      Some(NonceWindow::try_new(2_500).unwrap()),
      &signer,
      &SerdeJson,
    )
    .unwrap()
    .into_body();
  assert_eq!(priv_resp.status(), AccountPrivacyStatus::Public);

  // Structured API error + unstructured HTTP status error.
  let api_err = sync_client.execute(&GetServerTime).unwrap_err();
  assert!(api_err.is_decode());
  match api_err {
    HttpClientError::Decode(failed) => {
      assert_eq!(failed.response().status_code(), 429);
      match failed.error() {
        DecodeError::Api(resp) => {
          assert_eq!(resp.code(), ErrorCode::TOO_MANY_REQUESTS);
        }
        other => panic!("expected structured API error, got {other:?}"),
      }
    }
    other => panic!("expected Decode error, got {other:?}"),
  }
  assert!(sync_client.execute(&GetServerTime).unwrap_err().is_decode());

  let sync_reqs = sync_client.into_transport().requests.into_inner().unwrap();
  assert_eq!(sync_reqs.len(), 6);
  assert!(!sync_reqs[2].url().contains("signature="));

  // AsyncHttpClient full surface.
  let mut async_client = AsyncHttpClient::new(
    Endpoints::mainnet(),
    MockHttp::new(vec![
      Ok(raw_response(200, depth_body)),
      Ok(raw_response(200, b"{}")),
      Ok(raw_response(200, b"{}")),
      Ok(raw_response(200, br#"{"status":"PRIVATE"}"#)),
      Err(MockErr("timeout")),
      Ok(raw_response(200, b"not-json")),
    ]),
  );
  assert_eq!(async_client.endpoints().network(), Network::Mainnet);
  let _ = async_client.transport_mut();

  assert!(
    block_on(async_client.execute(&bad_order))
      .unwrap_err()
      .is_encode()
  );
  assert!(
    block_on(async_client.execute(&GetAccountPrivacy))
      .unwrap_err()
      .is_missing_agent_signer()
  );
  assert!(
    block_on(async_client.execute_signed(
      &CreateListenKey,
      &creds,
      NonceUs::new(10),
      None,
      &FailingSigner,
    ))
    .unwrap_err()
    .is_signing()
  );

  let a_depth = block_on(
    async_client.execute_with_codec(&GetSpotDepth::new(Symbol::from("ASTERUSDT")), &SerdeJson),
  )
  .unwrap()
  .into_body();
  assert_eq!(a_depth.asks().len(), 1);
  assert_eq!(
    block_on(async_client.execute(&ApproveAgent::new(approve_req)))
      .unwrap()
      .into_body(),
    Empty
  );
  assert_eq!(
    block_on(async_client.execute_signed(&Ping, &creds, NonceUs::new(11), None, &signer))
      .unwrap()
      .into_body(),
    Empty
  );
  let a_priv = block_on(async_client.execute_signed_with_codec(
    &GetAccountPrivacy,
    &creds,
    NonceUs::new(12),
    None,
    &signer,
    &SerdeJson,
  ))
  .unwrap()
  .into_body();
  assert_eq!(a_priv.status(), AccountPrivacyStatus::Private);

  assert!(
    block_on(async_client.execute(&GetServerTime))
      .unwrap_err()
      .is_transport()
  );
  assert!(
    block_on(async_client.execute(&GetServerTime))
      .unwrap_err()
      .is_decode()
  );
  assert_eq!(
    async_client
      .into_transport()
      .requests
      .into_inner()
      .unwrap()
      .len(),
    6
  );

  #[cfg(feature = "ureq")]
  {
    let u_err =
      astercurl::UreqHttpClient::from_options(&bad_opts, &HttpClientOptions::new()).unwrap_err();
    assert!(u_err.is_endpoint_config());
  }
  #[cfg(feature = "reqwest")]
  {
    let r_err =
      astercurl::ReqwestHttpClient::from_options(&bad_opts, &HttpClientOptions::new()).unwrap_err();
    assert!(r_err.is_endpoint_config());
  }
}

const RATE_LIMIT_BODY: &[u8] =
  br#"{"code":-1003,"msg":"Too many requests; current limit is 2400 requests per minute."}"#;
const HTML_202_BODY: &[u8] = b"<!doctype html><html><body>WAF Challenge</body></html>";
const HTML_200_BODY: &[u8] = b"<!doctype html><html><body>Maintenance</body></html>";
const HTML_403_BODY: &[u8] =
  b"<html><head><title>403 Forbidden</title></head><body>Access denied</body></html>";

fn response_preservation_fixture() -> Vec<Result<RawHttpResponse, MockErr>> {
  vec![
    // 1. 429 with Retry-After + Aster rate-limit headers + structured exchange error body.
    Ok(raw_response_with_headers(
      429,
      Version::HTTP_11,
      &[
        (RETRY_AFTER_HEADER, "12"),
        (X_MBX_USED_WEIGHT_1M_HEADER, "2400"),
        (X_MBX_ORDER_COUNT_10S_HEADER, "50"),
        (X_MBX_ORDER_COUNT_1M_HEADER, "300"),
      ],
      RATE_LIMIT_BODY,
    )),
    // 2. 202 with an HTML page (e.g. WAF challenge).
    Ok(raw_response_with_headers(
      202,
      Version::HTTP_11,
      &[
        (CONTENT_TYPE.as_str(), "text/html; charset=utf-8"),
        ("x-waf-action", "challenge"),
      ],
      HTML_202_BODY,
    )),
    // 3. 200 with an HTML page (e.g. upstream maintenance page).
    Ok(raw_response_with_headers(
      200,
      Version::HTTP_11,
      &[
        (CONTENT_TYPE.as_str(), "text/html; charset=utf-8"),
        ("x-edge-proxy", "maintenance-gw"),
      ],
      HTML_200_BODY,
    )),
    // 4. 403 with HTML and Set-Cookie (verifies status/headers/body retention & Debug redaction).
    Ok(raw_response_with_headers(
      403,
      Version::HTTP_11,
      &[
        (CONTENT_TYPE.as_str(), "text/html; charset=utf-8"),
        ("cf-ray", "8abc123456-SJC"),
        (SET_COOKIE.as_str(), "session=super-secret-cookie"),
      ],
      HTML_403_BODY,
    )),
    // 5. 200 success with Aster X-MBX-* response headers.
    Ok(raw_response_with_headers(
      200,
      Version::HTTP_2,
      &[
        (X_MBX_USED_WEIGHT_1M_HEADER, "128"),
        (X_MBX_ORDER_COUNT_10S_HEADER, "4"),
        (X_MBX_ORDER_COUNT_1M_HEADER, "19"),
      ],
      br#"{"serverTime":1797007823043}"#,
    )),
    // 6. Signed 200 success with Aster weight header.
    Ok(raw_response_with_headers(
      200,
      Version::HTTP_11,
      &[(X_MBX_USED_WEIGHT_1M_HEADER, "130")],
      br#"{"listenKey":"lk_ok"}"#,
    )),
    // 7. Signed 429 failure with Retry-After + Aster error body.
    Ok(raw_response_with_headers(
      429,
      Version::HTTP_11,
      &[
        (RETRY_AFTER_HEADER, "5"),
        (X_MBX_USED_WEIGHT_1M_HEADER, "2400"),
      ],
      br#"{"code":-1003,"msg":"Too many requests"}"#,
    )),
  ]
}

fn assert_rate_limit_429(err: HttpClientError<MockErr>) {
  assert!(err.is_decode());
  assert!(err.to_string().contains("(HTTP 429)"));
  let src = std::error::Error::source(&err).expect("Decode error exposes FailedResponse source");
  assert!(src.source().is_some());

  let failed: FailedResponse<DecodeError> = match err {
    HttpClientError::Decode(failed) => failed,
    other => panic!("expected Decode error, got {other:?}"),
  };
  assert_eq!(failed.response().status(), StatusCode::TOO_MANY_REQUESTS);
  assert_eq!(failed.response().status_code(), 429);
  assert_eq!(
    failed.response().retry_after(),
    Some(Duration::from_secs(12))
  );
  assert_eq!(failed.response().body(), RATE_LIMIT_BODY);

  let parsed = parse_response_headers(failed.response().headers());
  assert_eq!(parsed.used_weight_1m(), Some(2400));
  assert_eq!(parsed.order_count_10s(), Some(50));
  assert_eq!(parsed.order_count_1m(), Some(300));
  assert_eq!(parsed.retry_after(), Some(Duration::from_secs(12)));

  match failed.error() {
    DecodeError::Api(api) => {
      assert_eq!(api.status(), 429);
      assert_eq!(api.code(), ErrorCode::TOO_MANY_REQUESTS);
      assert!(api.is_rate_limit());
      assert!(api.message().contains("Too many requests"));
    }
    other => panic!("expected DecodeError::Api, got {other:?}"),
  }
}

fn assert_html_202(err: HttpClientError<MockErr>) {
  let failed = match err {
    HttpClientError::Decode(failed) => failed,
    other => panic!("expected Decode error for 202 HTML, got {other:?}"),
  };
  assert!(failed.error().is_json());
  assert_eq!(failed.response().status(), StatusCode::ACCEPTED);
  assert_eq!(failed.response().status_code(), 202);
  assert_eq!(
    failed
      .response()
      .headers()
      .get(CONTENT_TYPE)
      .and_then(|v| v.to_str().ok()),
    Some("text/html; charset=utf-8")
  );
  assert_eq!(
    failed
      .response()
      .header_str(&HeaderName::from_static("x-waf-action")),
    Some("challenge")
  );
  assert_eq!(failed.response().body(), HTML_202_BODY);
}

fn assert_html_200(err: HttpClientError<MockErr>) {
  let failed = match err {
    HttpClientError::Decode(failed) => failed,
    other => panic!("expected Decode error for 200 HTML, got {other:?}"),
  };
  assert!(failed.error().is_json());
  assert_eq!(failed.response().status(), StatusCode::OK);
  assert_eq!(failed.response().status_code(), 200);
  assert_eq!(
    failed
      .response()
      .headers()
      .get(CONTENT_TYPE)
      .and_then(|v| v.to_str().ok()),
    Some("text/html; charset=utf-8")
  );
  assert_eq!(
    failed
      .response()
      .header_str(&HeaderName::from_static("x-edge-proxy")),
    Some("maintenance-gw")
  );
  assert_eq!(failed.response().body(), HTML_200_BODY);
}

fn assert_html_403(err: HttpClientError<MockErr>) {
  let err_dbg = format!("{err:?}");
  assert!(!err_dbg.contains("super-secret-cookie"));

  let failed = match err {
    HttpClientError::Decode(failed) => failed,
    other => panic!("expected Decode error for 403 HTML, got {other:?}"),
  };
  let raw_dbg = format!("{:?}", failed.response());
  assert!(!raw_dbg.contains("super-secret-cookie"));
  assert!(!raw_dbg.contains("Access denied"));

  assert!(failed.error().is_http_status());
  assert_eq!(failed.response().status(), StatusCode::FORBIDDEN);
  assert_eq!(failed.response().status_code(), 403);
  assert_eq!(
    failed
      .response()
      .headers()
      .get(CONTENT_TYPE)
      .and_then(|v| v.to_str().ok()),
    Some("text/html; charset=utf-8")
  );
  assert_eq!(
    failed
      .response()
      .header_str(&HeaderName::from_static("cf-ray")),
    Some("8abc123456-SJC")
  );
  assert_eq!(failed.response().body(), HTML_403_BODY);

  let (decode_err, raw) = failed.into_parts();
  assert!(decode_err.is_http_status());
  assert_eq!(raw.status_code(), 403);
  assert_eq!(raw.body(), HTML_403_BODY);
}

#[test]
fn sync_http_client_preserves_full_response_on_success_and_failure() {
  let creds = AgentCredentials::try_new(
    "0x1111111111111111111111111111111111111111",
    "0x2222222222222222222222222222222222222222",
  )
  .unwrap();
  let signer = FixedSigner::sample();
  let client = SyncHttpClient::official(
    Network::Mainnet,
    MockHttp::new(response_preservation_fixture()),
  );

  assert_rate_limit_429(client.execute(&GetServerTime).unwrap_err());
  assert_html_202(client.execute(&GetServerTime).unwrap_err());
  assert_html_200(client.execute(&GetServerTime).unwrap_err());
  assert_html_403(client.execute(&GetServerTime).unwrap_err());

  let ok_resp = client.execute(&GetServerTime).unwrap();
  assert_eq!(ok_resp.status(), StatusCode::OK);
  assert_eq!(ok_resp.version(), Version::HTTP_2);
  assert_eq!(
    ok_resp
      .headers()
      .get(X_MBX_USED_WEIGHT_1M_HEADER)
      .and_then(|v| v.to_str().ok()),
    Some("128")
  );
  let parsed = parse_response_headers(ok_resp.headers());
  assert_eq!(parsed.used_weight_1m(), Some(128));
  assert_eq!(parsed.order_count_10s(), Some(4));
  assert_eq!(parsed.order_count_1m(), Some(19));
  assert_eq!(parsed.retry_after(), None);
  assert_eq!(
    ok_resp.into_body().server_time(),
    TimestampMs::new(1_797_007_823_043)
  );

  let signed_ok = client
    .execute_signed(&CreateListenKey, &creds, NonceUs::new(100), None, &signer)
    .unwrap();
  assert_eq!(signed_ok.status(), StatusCode::OK);
  assert_eq!(
    parse_response_headers(signed_ok.headers()).used_weight_1m(),
    Some(130)
  );
  assert_eq!(signed_ok.into_body().listen_key().as_str(), "lk_ok");

  let signed_429 = client
    .execute_signed(&CreateListenKey, &creds, NonceUs::new(101), None, &signer)
    .unwrap_err();
  match signed_429 {
    HttpClientError::Decode(failed) => {
      assert_eq!(failed.response().status_code(), 429);
      assert_eq!(
        failed.response().retry_after(),
        Some(Duration::from_secs(5))
      );
      assert_eq!(
        parse_response_headers(failed.response().headers()).used_weight_1m(),
        Some(2400)
      );
      match failed.error() {
        DecodeError::Api(api) => assert_eq!(api.code(), ErrorCode::TOO_MANY_REQUESTS),
        other => panic!("expected DecodeError::Api, got {other:?}"),
      }
    }
    other => panic!("expected Decode error, got {other:?}"),
  }
}

#[test]
fn async_http_client_preserves_full_response_on_success_and_failure() {
  let creds = AgentCredentials::try_new(
    "0x1111111111111111111111111111111111111111",
    "0x2222222222222222222222222222222222222222",
  )
  .unwrap();
  let signer = FixedSigner::sample();
  let client = AsyncHttpClient::official(
    Network::Mainnet,
    MockHttp::new(response_preservation_fixture()),
  );

  assert_rate_limit_429(block_on(client.execute(&GetServerTime)).unwrap_err());
  assert_html_202(block_on(client.execute(&GetServerTime)).unwrap_err());
  assert_html_200(block_on(client.execute(&GetServerTime)).unwrap_err());
  assert_html_403(block_on(client.execute(&GetServerTime)).unwrap_err());

  let ok_resp = block_on(client.execute(&GetServerTime)).unwrap();
  assert_eq!(ok_resp.status(), StatusCode::OK);
  assert_eq!(ok_resp.version(), Version::HTTP_2);
  assert_eq!(
    ok_resp
      .headers()
      .get(X_MBX_USED_WEIGHT_1M_HEADER)
      .and_then(|v| v.to_str().ok()),
    Some("128")
  );
  let parsed = parse_response_headers(ok_resp.headers());
  assert_eq!(parsed.used_weight_1m(), Some(128));
  assert_eq!(parsed.order_count_10s(), Some(4));
  assert_eq!(parsed.order_count_1m(), Some(19));
  assert_eq!(parsed.retry_after(), None);
  assert_eq!(
    ok_resp.into_body().server_time(),
    TimestampMs::new(1_797_007_823_043)
  );

  let signed_ok =
    block_on(client.execute_signed(&CreateListenKey, &creds, NonceUs::new(200), None, &signer))
      .unwrap();
  assert_eq!(signed_ok.status(), StatusCode::OK);
  assert_eq!(
    parse_response_headers(signed_ok.headers()).used_weight_1m(),
    Some(130)
  );
  assert_eq!(signed_ok.into_body().listen_key().as_str(), "lk_ok");

  let signed_429 =
    block_on(client.execute_signed(&CreateListenKey, &creds, NonceUs::new(201), None, &signer))
      .unwrap_err();
  match signed_429 {
    HttpClientError::Decode(failed) => {
      assert_eq!(failed.response().status_code(), 429);
      assert_eq!(
        failed.response().retry_after(),
        Some(Duration::from_secs(5))
      );
      assert_eq!(
        parse_response_headers(failed.response().headers()).used_weight_1m(),
        Some(2400)
      );
      match failed.error() {
        DecodeError::Api(api) => assert_eq!(api.code(), ErrorCode::TOO_MANY_REQUESTS),
        other => panic!("expected DecodeError::Api, got {other:?}"),
      }
    }
    other => panic!("expected Decode error, got {other:?}"),
  }
}

#[test]
fn ws_options_targets_frames_codecs_errors_and_timers_coverage() {
  let sym = Symbol::from("BTCUSDT");
  let book_stream = WsStreamName::book_ticker(&sym);
  let trade_stream = WsStreamName::agg_trade(&sym);

  // WsClientOptions constructors, builders, getters, and resolve across all targets & hosts.
  let default_opts = WsClientOptions::default();
  assert_eq!(default_opts.endpoints().network(), Network::Mainnet);
  assert_eq!(default_opts.host(), EndpointHost::FuturesWs);
  assert!(default_opts.target().is_combined());
  assert!(default_opts.session_config().combined());

  let tn_opts = WsClientOptions::testnet();
  assert_eq!(tn_opts.endpoints().network(), Network::Testnet);
  let spot_mn = WsClientOptions::spot_mainnet()
    .with_combined_streams([book_stream.clone(), trade_stream.clone()]);
  assert_eq!(spot_mn.host(), EndpointHost::SpotWs);
  let (_, resolved_comb, _) = spot_mn.resolve().unwrap();
  assert_eq!(
    resolved_comb.ws_url(),
    "wss://sstream.asterdex.com/stream?streams=btcusdt@bookTicker/btcusdt@aggTrade"
  );

  let raw_opts = WsClientOptions::futures_testnet()
    .with_host(EndpointHost::FuturesWs)
    .with_target(WsTarget::Combined(vec![book_stream.clone()]))
    .with_raw_stream(book_stream.clone())
    .with_connect_options(WsConnectOptions::new("wss://fstream.asterdex-testnet.com"));
  assert!(raw_opts.target().is_raw_stream());
  assert!(WsTarget::UserStream(ListenKey::from("k")).is_user_stream());
  assert!(!raw_opts.session_config().combined());
  assert_eq!(
    raw_opts.connect_options().url(),
    "wss://fstream.asterdex-testnet.com"
  );
  let (_, resolved_raw, _) = raw_opts.resolve().unwrap();
  assert_eq!(
    resolved_raw.ws_url(),
    "wss://fstream.asterdex-testnet.com/ws/btcusdt@bookTicker"
  );

  // Validation error paths: empty listenKey, invalid REST host, zero connect timeout, bad endpoint, connect failure.
  let empty_lk_opts = WsClientOptions::mainnet().with_user_stream(ListenKey::from("   "));
  assert!(empty_lk_opts.resolve().unwrap_err().is_protocol());
  assert!(
    SyncWsClient::connect(&MockWsConnector::new(vec![]), &empty_lk_opts)
      .unwrap_err()
      .is_protocol()
  );
  assert!(
    block_on(AsyncWsClient::connect(
      &MockWsConnector::new(vec![]),
      &empty_lk_opts
    ))
    .unwrap_err()
    .is_protocol()
  );

  let rest_host_opts = WsClientOptions::mainnet().with_host(EndpointHost::FuturesRest);
  assert!(rest_host_opts.resolve().unwrap_err().is_options());

  let zero_timeout_opts = WsClientOptions::mainnet().with_connect_options(
    WsConnectOptions::new("wss://fstream.asterdex.com").with_connect_timeout(Duration::ZERO),
  );
  assert!(zero_timeout_opts.resolve().unwrap_err().is_options());

  let bad_ep_opts = WsClientOptions::mainnet().with_endpoints(
    EndpointOptions::official(Network::Mainnet).with_futures_ws_url("http://invalid-scheme"),
  );
  assert!(
    SyncWsClient::connect(&MockWsConnector::new(vec![]), &bad_ep_opts)
      .unwrap_err()
      .is_endpoint_config()
  );
  assert!(
    block_on(AsyncWsClient::connect(
      &MockWsConnector::new(vec![]),
      &bad_ep_opts
    ))
    .unwrap_err()
    .is_endpoint_config()
  );
  assert!(
    SyncWsClient::connect(&MockWsConnector::failing(), &WsClientOptions::mainnet())
      .unwrap_err()
      .is_transport()
  );
  assert!(
    block_on(AsyncWsClient::connect(
      &MockWsConnector::failing(),
      &WsClientOptions::mainnet()
    ))
    .unwrap_err()
    .is_transport()
  );

  // WsClientEvent helper methods.
  assert!(WsClientEvent::KeepaliveListenKey.is_keepalive_listen_key());
  assert_eq!(WsClientEvent::KeepaliveListenKey.as_protocol(), None);
  assert_eq!(WsClientEvent::KeepaliveListenKey.into_protocol(), None);
  assert!(WsClientEvent::ReconnectRequired.is_reconnect_required());
  assert_eq!(WsClientEvent::ReconnectRequired.as_protocol(), None);
  assert_eq!(WsClientEvent::ReconnectRequired.into_protocol(), None);
  assert!(WsClientEvent::from(WsEvent::Connected).is_protocol());

  // SyncWsClient complete frame & error coverage (timers disabled -> None next_timeout_delay).
  let disabled_cfg = WsSessionConfig::new()
    .with_heartbeat(HeartbeatConfig::new().with_ping_interval_ms(0))
    .with_max_connection_lifetime_ms(0)
    .with_listen_key_keepalive_ms(0);
  let zero_opts = WsClientOptions::mainnet().with_session_config(disabled_cfg);
  let raw_ticker =
    r#"{"e":"bookTicker","u":10,"s":"BTCUSDT","b":"95000.0","B":"1.0","a":"95000.5","A":"2.0"}"#;
  let ack_unsub = r#"{"result":null,"id":2}"#;
  let sync_conn = MockWsConnector::new(vec![
    Ok(None),
    Ok(Some(WsFrame::Pong(vec![1]))),
    Ok(Some(WsFrame::Ping(vec![2, 3]))),
    Ok(Some(WsFrame::Binary(raw_ticker.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Text(ack_unsub.to_owned()))),
    Ok(Some(WsFrame::Binary(vec![0xff, 0xfe]))),
    Err(MockErr("read boom")),
  ]);
  let mut sync_ws = SyncWsClient::connect(&sync_conn, &zero_opts).unwrap();
  assert_eq!(
    sync_conn.seen_url.lock().unwrap().as_deref(),
    Some("wss://fstream.asterdex.com/stream")
  );
  assert_eq!(sync_ws.endpoints().network(), Network::Mainnet);
  assert_eq!(sync_ws.next_timeout_delay(), None);
  assert!(sync_ws.session().is_connected());
  let _ = sync_ws.session_mut();

  assert_eq!(
    sync_ws
      .subscribe_with_codec([book_stream.clone()], &SerdeJson)
      .unwrap(),
    Some(1)
  );
  assert_eq!(sync_ws.unsubscribe([book_stream.clone()]).unwrap(), Some(2));
  assert_eq!(
    sync_ws.next_event(None).unwrap(),
    Some(WsClientEvent::Protocol(WsEvent::Connected))
  );
  // Timeout returns Ok(None).
  assert_eq!(
    sync_ws.next_event(Some(Duration::from_millis(5))).unwrap(),
    None
  );
  // Pong skipped, Ping echoed with Pong, Binary valid UTF-8 decoded.
  let bin_ev = sync_ws
    .next_event_with_codec(None, &SerdeJson)
    .unwrap()
    .unwrap();
  assert!(matches!(
    bin_ev.as_protocol(),
    Some(WsEvent::MarketEvent(_))
  ));
  assert!(
    sync_ws
      .transport()
      .sent
      .contains(&WsFrame::Pong(vec![2, 3]))
  );
  let ack_ev = sync_ws.next_event(None).unwrap().unwrap();
  assert!(matches!(ack_ev.as_protocol(), Some(WsEvent::ControlAck(_))));
  // Invalid UTF-8 stays a protocol error; a terminal read error disconnects the session.
  assert!(sync_ws.next_event(None).unwrap_err().is_protocol());
  let writes_before_error = sync_ws.transport().sent.len();
  assert!(sync_ws.next_event(None).unwrap_err().is_transport());
  assert!(!sync_ws.session().is_connected());
  assert_eq!(
    sync_ws.next_event(None).unwrap(),
    Some(WsClientEvent::Protocol(WsEvent::Disconnected))
  );
  assert!(sync_ws.next_event(None).unwrap_err().is_closed());
  assert_eq!(sync_ws.subscribe([trade_stream.clone()]).unwrap(), None);
  assert_eq!(sync_ws.flush_outbound().unwrap(), 0);
  assert_eq!(sync_ws.transport().sent.len(), writes_before_error);
  let _ = sync_ws.into_transport();

  // A fresh transport exercises a clean Close, independently of the failed read.
  let mut sync_close = SyncWsClient::connect(
    &MockWsConnector::new(vec![Ok(Some(WsFrame::Close))]),
    &zero_opts,
  )
  .unwrap();
  assert_eq!(
    sync_close.next_event(None).unwrap(),
    Some(WsClientEvent::Protocol(WsEvent::Connected))
  );
  assert!(sync_close.next_event(None).unwrap_err().is_closed());
  assert_eq!(
    sync_close.next_event(None).unwrap(),
    Some(WsClientEvent::Protocol(WsEvent::Disconnected))
  );

  // A separate transport exercises failed sends and failed close handshakes.
  let mut sync_error = SyncWsClient::connect(&MockWsConnector::new(vec![]), &zero_opts).unwrap();
  sync_error.transport_mut().fail_send = true;
  assert!(
    sync_error
      .subscribe_with_codec([trade_stream.clone()], &SerdeJson)
      .unwrap_err()
      .is_transport()
  );
  assert!(!sync_error.session().is_connected());
  assert_eq!(sync_error.flush_outbound().unwrap(), 0);
  sync_error.transport_mut().fail_close = true;
  assert!(sync_error.close().unwrap_err().is_transport());

  // SyncWsClient with default timers exercising (Some, Some) and (None, Some) effective_timeout arms.
  let mut timed_ws = SyncWsClient::connect(
    &MockWsConnector::new(vec![Ok(None), Ok(None)]),
    &WsClientOptions::mainnet(),
  )
  .unwrap();
  assert!(timed_ws.next_timeout_delay().is_some());
  assert_eq!(
    timed_ws.next_event(Some(Duration::from_secs(60))).unwrap(),
    Some(WsClientEvent::Protocol(WsEvent::Connected))
  );
  assert_eq!(
    timed_ws.next_event(Some(Duration::from_secs(60))).unwrap(),
    None
  );
  assert_eq!(timed_ws.next_event(None).unwrap(), None);

  // SyncWsClient with active timers + SendPing / KeepaliveListenKey / ReconnectRequired.
  let keepalive_cfg = WsSessionConfig::new()
    .with_heartbeat(
      HeartbeatConfig::new()
        .with_ping_interval_ms(1)
        .with_pong_timeout_ms(5_000),
    )
    .with_listen_key_keepalive_ms(1)
    .with_max_connection_lifetime_ms(0);
  let ka_opts = WsClientOptions::mainnet()
    .with_user_stream(ListenKey::from("lk_timer"))
    .with_session_config(keepalive_cfg);
  let mut ka_ws =
    SyncWsClient::connect(&MockWsConnector::new(vec![Ok(None), Ok(None)]), &ka_opts).unwrap();
  assert_eq!(ka_ws.next_timeout_delay(), Some(Duration::from_millis(1)));
  assert_eq!(
    ka_ws.next_event(Some(Duration::from_secs(1))).unwrap(),
    Some(WsClientEvent::Protocol(WsEvent::Connected))
  );
  std::thread::sleep(Duration::from_millis(5));
  let ka_ev = ka_ws.next_event(None).unwrap().unwrap();
  assert_eq!(ka_ev, WsClientEvent::KeepaliveListenKey);
  assert!(ka_ws.transport().sent.contains(&WsFrame::Ping(Vec::new())));

  // Reconnect rollover timer on SyncWsClient.
  let rollover_cfg = WsSessionConfig::new()
    .with_heartbeat(HeartbeatConfig::new().with_ping_interval_ms(0))
    .with_max_connection_lifetime_ms(1)
    .with_listen_key_keepalive_ms(0);
  let mut ro_ws = SyncWsClient::connect(
    &MockWsConnector::new(vec![Ok(None)]),
    &WsClientOptions::mainnet().with_session_config(rollover_cfg),
  )
  .unwrap();
  assert_eq!(
    ro_ws.next_event(None).unwrap(),
    Some(WsClientEvent::Protocol(WsEvent::Connected))
  );
  std::thread::sleep(Duration::from_millis(5));
  assert_eq!(
    ro_ws.next_event(None).unwrap(),
    Some(WsClientEvent::ReconnectRequired)
  );
  ro_ws.transport_mut().fail_send = true;
  assert!(
    ro_ws
      .subscribe([book_stream.clone()])
      .unwrap_err()
      .is_transport()
  );

  // AsyncWsClient complete frame, codec, timer, and error coverage.
  let async_conn = MockWsConnector::new(vec![
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![7]))),
    Ok(Some(WsFrame::Binary(raw_ticker.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Err(MockErr("async read boom")),
  ]);
  let mut async_ws = block_on(AsyncWsClient::connect(
    &async_conn,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  assert_eq!(async_ws.endpoints().network(), Network::Mainnet);
  assert!(async_ws.next_timeout_delay().is_some());
  assert!(async_ws.session().is_connected());
  let _ = async_ws.session_mut();
  let _ = async_ws.transport_mut();

  assert_eq!(
    block_on(async_ws.subscribe_with_codec([book_stream.clone()], &SerdeJson)).unwrap(),
    Some(1)
  );
  assert_eq!(
    block_on(async_ws.unsubscribe_with_codec([book_stream.clone()], &SerdeJson)).unwrap(),
    Some(2)
  );
  assert_eq!(
    block_on(async_ws.subscribe([book_stream.clone()])).unwrap(),
    Some(3)
  );
  assert_eq!(
    block_on(async_ws.unsubscribe([book_stream.clone()])).unwrap(),
    Some(4)
  );
  assert_eq!(
    block_on(async_ws.tick_timeout()).unwrap(),
    Some(WsClientEvent::Protocol(WsEvent::Connected))
  );
  assert_eq!(block_on(async_ws.tick_timeout()).unwrap(), None);

  let a_ev = block_on(async_ws.next_event_with_codec(&SerdeJson)).unwrap();
  assert!(matches!(a_ev.as_protocol(), Some(WsEvent::MarketEvent(_))));
  assert!(async_ws.transport().sent.contains(&WsFrame::Pong(vec![7])));
  assert!(block_on(async_ws.next_event()).unwrap_err().is_protocol());
  let writes_before_error = async_ws.transport().sent.len();
  assert!(block_on(async_ws.next_event()).unwrap_err().is_transport());
  assert!(!async_ws.session().is_connected());
  assert_eq!(
    block_on(async_ws.next_event()).unwrap(),
    WsClientEvent::Protocol(WsEvent::Disconnected)
  );
  assert!(block_on(async_ws.next_event()).unwrap_err().is_closed());
  assert_eq!(block_on(async_ws.subscribe([trade_stream])).unwrap(), None);
  assert_eq!(block_on(async_ws.flush_outbound()).unwrap(), 0);
  assert_eq!(async_ws.transport().sent.len(), writes_before_error);
  block_on(async_ws.close()).unwrap();
  assert!(async_ws.into_transport().closed);

  let mut async_close = block_on(AsyncWsClient::connect(
    &MockWsConnector::new(vec![Ok(None)]),
    &zero_opts,
  ))
  .unwrap();
  assert_eq!(
    block_on(async_close.next_event()).unwrap(),
    WsClientEvent::Protocol(WsEvent::Connected)
  );
  assert!(block_on(async_close.next_event()).unwrap_err().is_closed());
  assert_eq!(
    block_on(async_close.next_event()).unwrap(),
    WsClientEvent::Protocol(WsEvent::Disconnected)
  );

  // AsyncWsClient SendPing + KeepaliveListenKey + ReconnectRequired timers.
  let mut async_ka = block_on(AsyncWsClient::connect(
    &MockWsConnector::new(vec![]),
    &ka_opts,
  ))
  .unwrap();
  assert_eq!(
    block_on(async_ka.next_event()).unwrap(),
    WsClientEvent::Protocol(WsEvent::Connected)
  );
  std::thread::sleep(Duration::from_millis(5));
  assert_eq!(
    block_on(async_ka.next_event()).unwrap(),
    WsClientEvent::KeepaliveListenKey
  );
  assert!(
    async_ka
      .transport()
      .sent
      .contains(&WsFrame::Ping(Vec::new()))
  );

  let mut async_ro = block_on(AsyncWsClient::connect(
    &MockWsConnector::new(vec![]),
    &WsClientOptions::mainnet().with_session_config(rollover_cfg),
  ))
  .unwrap();
  assert_eq!(
    block_on(async_ro.next_event()).unwrap(),
    WsClientEvent::Protocol(WsEvent::Connected)
  );
  std::thread::sleep(Duration::from_millis(5));
  assert_eq!(
    block_on(async_ro.next_event()).unwrap(),
    WsClientEvent::ReconnectRequired
  );
  async_ro.transport_mut().fail_send = true;
  assert!(
    block_on(async_ro.subscribe([book_stream]))
      .unwrap_err()
      .is_transport()
  );
  async_ro.transport_mut().fail_close = true;
  assert!(block_on(async_ro.close()).unwrap_err().is_transport());
}
