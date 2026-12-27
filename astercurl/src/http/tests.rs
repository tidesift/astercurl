use std::sync::Mutex;

use astercurl_proto::{
  AuthRequirement, EncodeError, EncodedBody, EncodedRequest, EndpointHost, HttpMethod,
  HttpOperation, JsonCodec, Network,
  http::{chain::SubmitBatchTransfer, decode_aster_empty},
};
use astercurl_types::{
  Asset, ClientTranId, Decimal, Empty, ThinVec, Utf8Bytes, WalletAddress,
  rest::chain::{BatchTransferItem, BatchTransferRequest},
};
use tidecurl_transport::{
  AsyncHttpTransport, BoxHttpFuture, RawHttpRequest, RawHttpResponse, SyncHttpTransport,
  http_types::{HeaderMap, HeaderValue, StatusCode, Version},
};

use super::{AsyncHttpClient, ExecutionDisposition, HttpClientError, SyncHttpClient};

#[derive(Debug)]
struct LostResponse;

impl core::fmt::Display for LostResponse {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str("response lost")
  }
}

impl std::error::Error for LostResponse {}

struct MockTransport {
  calls: Mutex<usize>,
  response: Mutex<Option<Result<RawHttpResponse, LostResponse>>>,
}

impl MockTransport {
  fn new(response: Result<RawHttpResponse, LostResponse>) -> Self {
    Self {
      calls: Mutex::new(0),
      response: Mutex::new(Some(response)),
    }
  }

  fn calls(&self) -> usize {
    *self.calls.lock().unwrap()
  }
}

impl SyncHttpTransport for MockTransport {
  type Error = LostResponse;

  fn send(&self, _: RawHttpRequest) -> Result<RawHttpResponse, Self::Error> {
    *self.calls.lock().unwrap() += 1;
    self.response.lock().unwrap().take().unwrap()
  }
}

impl AsyncHttpTransport for MockTransport {
  type Error = LostResponse;

  fn send<'a>(
    &'a self,
    request: RawHttpRequest,
  ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
    Box::pin(async move { SyncHttpTransport::send(self, request) })
  }
}

struct Acknowledgement {
  valid: bool,
}

impl HttpOperation for Acknowledgement {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, _: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.valid {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "invalid",
      )));
    }
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/api/v3/example"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Empty, astercurl_proto::DecodeError> {
    decode_aster_empty(status, body, codec)
  }
}

fn response(status: u16, body: &[u8]) -> RawHttpResponse {
  let mut headers = HeaderMap::new();
  headers.insert("x-request-id", HeaderValue::from_static("trace-23"));
  RawHttpResponse::new(
    StatusCode::from_u16(status).unwrap(),
    Version::HTTP_11,
    headers,
    body.to_vec(),
  )
}

fn assert_error(
  error: HttpClientError<LostResponse>,
  disposition: ExecutionDisposition,
  status: u16,
  body: &[u8],
  code: Option<i32>,
) {
  assert_eq!(error.disposition(), disposition);
  let HttpClientError::Decode(failure) = error else {
    panic!("expected a decode error");
  };
  assert_eq!(failure.response().status_code(), status);
  assert_eq!(failure.response().body(), body);
  assert_eq!(failure.response().headers()["x-request-id"], "trace-23");
  if let Some(code) = code {
    let astercurl_proto::DecodeError::Api(api) = failure.error() else {
      panic!("expected a structured API error");
    };
    assert_eq!(api.code().get(), code);
  }
}

const CASES: &[(u16, &[u8], ExecutionDisposition, Option<i32>)] = &[
  (503, b"unavailable", ExecutionDisposition::Unknown, None),
  (
    503,
    br#"{"code":-2022,"msg":"rejected"}"#,
    ExecutionDisposition::Unknown,
    Some(-2022),
  ),
  (
    400,
    br#"{"code":-1006,"msg":"unknown"}"#,
    ExecutionDisposition::Unknown,
    Some(-1006),
  ),
  (
    200,
    br#"{"code":-1007,"msg":"timeout"}"#,
    ExecutionDisposition::Unknown,
    Some(-1007),
  ),
  (200, b"[", ExecutionDisposition::Unknown, None),
  (
    200,
    br#"{"code":-2022,"msg":"rejected","extra":23}"#,
    ExecutionDisposition::Answer,
    Some(-2022),
  ),
];

#[test]
fn sync_disposition_tracks_dispatch_and_retains_answers() {
  let client = SyncHttpClient::official(Network::Mainnet, MockTransport::new(Err(LostResponse)));
  let error = client
    .execute(&Acknowledgement { valid: false })
    .unwrap_err();
  assert_eq!(error.disposition(), ExecutionDisposition::NotSent);
  assert_eq!(client.transport().calls(), 0);
  let error = client
    .execute(&Acknowledgement { valid: true })
    .unwrap_err();
  assert!(matches!(error, HttpClientError::Transport(_)));
  assert_eq!(error.disposition(), ExecutionDisposition::Unknown);
  assert_eq!(client.transport().calls(), 1);

  for &(status, body, disposition, code) in CASES {
    let client = SyncHttpClient::official(
      Network::Mainnet,
      MockTransport::new(Ok(response(status, body))),
    );
    let error = client
      .execute(&Acknowledgement { valid: true })
      .unwrap_err();
    assert_error(error, disposition, status, body, code);
    assert_eq!(client.transport().calls(), 1);
  }
  for body in [&b""[..], &b"{}"[..], &b"null"[..]] {
    let client = SyncHttpClient::official(
      Network::Mainnet,
      MockTransport::new(Ok(response(200, body))),
    );
    assert_eq!(
      *client
        .execute(&Acknowledgement { valid: true })
        .unwrap()
        .body(),
      Empty
    );
    assert_eq!(client.transport().calls(), 1);
  }
}

#[tokio::test(flavor = "current_thread")]
async fn async_disposition_tracks_dispatch_and_retains_answers() {
  let client = AsyncHttpClient::official(Network::Mainnet, MockTransport::new(Err(LostResponse)));
  let error = client
    .execute(&Acknowledgement { valid: false })
    .await
    .unwrap_err();
  assert_eq!(error.disposition(), ExecutionDisposition::NotSent);
  assert_eq!(client.transport().calls(), 0);
  let error = client
    .execute(&Acknowledgement { valid: true })
    .await
    .unwrap_err();
  assert!(matches!(error, HttpClientError::Transport(_)));
  assert_eq!(error.disposition(), ExecutionDisposition::Unknown);
  assert_eq!(client.transport().calls(), 1);

  for &(status, body, disposition, code) in CASES {
    let client = AsyncHttpClient::official(
      Network::Mainnet,
      MockTransport::new(Ok(response(status, body))),
    );
    let error = client
      .execute(&Acknowledgement { valid: true })
      .await
      .unwrap_err();
    assert_error(error, disposition, status, body, code);
    assert_eq!(client.transport().calls(), 1);
  }
  let client = AsyncHttpClient::official(
    Network::Mainnet,
    MockTransport::new(Ok(response(200, b"{}"))),
  );
  assert_eq!(
    *client
      .execute(&Acknowledgement { valid: true })
      .await
      .unwrap()
      .body(),
    Empty
  );
  assert_eq!(client.transport().calls(), 1);
}

fn invalid_batch() -> SubmitBatchTransfer {
  let item = BatchTransferItem::new(
    WalletAddress::from("0x1111111111111111111111111111111111111111"),
    Asset::from("USDT"),
    Decimal::from_str_exact("1.000000001").unwrap(),
  );
  SubmitBatchTransfer::new(BatchTransferRequest::new(
    ClientTranId::try_new_batch("batch-20261026-000000001").unwrap(),
    ThinVec::from(vec![item]),
  ))
}

#[test]
fn invalid_chain_batch_does_not_reach_sync_transport() {
  let client = SyncHttpClient::official(Network::Mainnet, MockTransport::new(Err(LostResponse)));
  let error = client.execute(&invalid_batch()).unwrap_err();
  assert!(matches!(error, HttpClientError::Encode(_)));
  assert_eq!(error.disposition(), ExecutionDisposition::NotSent);
  assert_eq!(client.transport().calls(), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn invalid_chain_batch_does_not_reach_async_transport() {
  let client = AsyncHttpClient::official(Network::Mainnet, MockTransport::new(Err(LostResponse)));
  let error = client.execute(&invalid_batch()).await.unwrap_err();
  assert!(matches!(error, HttpClientError::Encode(_)));
  assert_eq!(error.disposition(), ExecutionDisposition::NotSent);
  assert_eq!(client.transport().calls(), 0);
}
