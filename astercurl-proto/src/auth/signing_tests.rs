use core::cell::RefCell;
use std::{format, string::String, vec};

use super::*;
use crate::{AuthRequirement, EndpointHost};

#[derive(Default)]
struct Recorder(RefCell<Option<V3SignPayload>>);

impl AgentSigner for Recorder {
  fn sign_v3(&self, payload: &V3SignPayload) -> Result<SignatureHex, SigningError> {
    assert!(self.0.replace(Some(payload.clone())).is_none());
    SignatureHex::parse(&format!("0x{}", "a".repeat(130)))
  }
}

fn agent() -> AgentCredentials {
  AgentCredentials::try_new(
    "0x1111111111111111111111111111111111111111",
    "0x2222222222222222222222222222222222222222",
  )
  .unwrap()
}

fn request(method: HttpMethod, path: &str, form: &[u8]) -> EncodedRequest {
  EncodedRequest::new(
    EndpointHost::FuturesRest,
    method,
    Utf8Bytes::copy_from_str(path),
    if form.is_empty() {
      EncodedBody::Empty
    } else {
      EncodedBody::FormUrlEncoded(form.to_vec())
    },
    AuthRequirement::AgentSigned,
    1,
    false,
  )
}

fn assert_refused(
  request: EncodedRequest,
  nonce: u64,
  window: Option<NonceWindow>,
  expected: SigningError,
) {
  let recorder = Recorder::default();
  assert_eq!(
    sign_agent_request(
      request,
      &agent(),
      Network::Testnet,
      NonceUs::new(nonce),
      window,
      &recorder,
    ),
    Err(expected)
  );
  assert!(recorder.0.into_inner().is_none());
}

#[test]
fn missing_or_inconsistent_nonce_is_refused_before_signing() {
  assert_refused(
    request(
      HttpMethod::Delete,
      "/fapi/v3/guardedCancelOrder?orderId=7",
      b"",
    ),
    100,
    None,
    SigningError::MissingOriginalNonce,
  );
  for (query, form) in [
    ("?nonce=100", ""),
    ("", "nonce=100"),
    ("?nonce=100", "nonce=101"),
    ("?nonce=101", "nonce=100"),
  ] {
    assert_refused(
      request(
        HttpMethod::Delete,
        &format!("/fapi/v3/guardedCancelOrder{query}"),
        form.as_bytes(),
      ),
      101,
      None,
      SigningError::ConflictingNonce,
    );
  }
}

#[cfg(feature = "serde")]
#[test]
fn guarded_cancellation_preserves_the_placement_nonce() {
  use astercurl_types::{OrderId, Symbol, rest::futures::GuardedCancelOrderRequest};

  use crate::{HttpOperation, SerdeJson, http::futures::GuardedCancelOrder};

  let operation = GuardedCancelOrder::new(
    GuardedCancelOrderRequest::new(Symbol::from("BTCUSDT"), NonceUs::new(100))
      .with_order_id(OrderId::new(77))
      .with_nonce_window(NonceWindow::try_new(5).unwrap()),
  );
  let encoded = operation.encode(&SerdeJson).unwrap();
  assert_refused(encoded.clone(), 101, None, SigningError::ConflictingNonce);
  let recorder = Recorder::default();
  let signed = sign_agent_request(
    encoded,
    &agent(),
    Network::Testnet,
    NonceUs::new(100),
    None,
    &recorder,
  )
  .unwrap();
  let payload = recorder.0.into_inner().unwrap();
  assert_eq!(payload.nonce(), NonceUs::new(100));
  assert_eq!(
    payload.nonce_window(),
    Some(NonceWindow::try_new(5).unwrap())
  );
  assert_eq!(
    payload.canonical_msg(),
    "nonce=100&nonceWindow=5&orderId=77&signer=0x2222222222222222222222222222222222222222&symbol=BTCUSDT&user=0x1111111111111111111111111111111111111111"
  );
  let (path, query) = signed.path_and_query().split_once('?').unwrap();
  assert_eq!(path, "/fapi/v3/guardedCancelOrder");
  assert_eq!(
    query.split_once("&signature=").unwrap().0,
    payload.canonical_msg()
  );
  assert!(signed.body().is_empty());
}

#[test]
fn form_and_query_deadlines_are_resolved_once_for_the_callback_and_wire() {
  let five = NonceWindow::try_new(5).unwrap();
  for (query, form, argument, expected) in [
    ("", "", None, None),
    ("", "", Some(five), Some(five)),
    ("?nonceWindow=5", "", None, Some(five)),
    ("", "&nonceWindow=5", None, Some(five)),
    ("?nonceWindow=5", "&nonceWindow=5", Some(five), Some(five)),
  ] {
    let recorder = Recorder::default();
    let signed = sign_agent_request(
      request(
        HttpMethod::Post,
        &format!("/fapi/v3/order{query}"),
        format!("newClientOrderId=A%2FB{form}").as_bytes(),
      ),
      &agent(),
      Network::Testnet,
      NonceUs::new(100),
      argument,
      &recorder,
    )
    .unwrap();
    let payload = recorder.0.into_inner().unwrap();
    assert_eq!(payload.nonce_window(), expected);
    let wire = core::str::from_utf8(signed.body().as_bytes()).unwrap();
    assert_eq!(signed.path_and_query(), "/fapi/v3/order");
    assert_eq!(
      wire.split_once("&signature=").unwrap().0,
      payload.canonical_msg()
    );
    assert!(wire.starts_with("newClientOrderId=A%2FB&nonce=100&"));
    assert_eq!(
      wire.matches("nonceWindow=").count(),
      usize::from(expected.is_some())
    );
    if expected.is_some() {
      assert!(wire.contains("&nonceWindow=5&"));
    }
  }
}

#[test]
fn conflicting_or_malformed_deadlines_are_not_overwritten() {
  let override_window = Some(NonceWindow::try_new(500).unwrap());
  for (query, form) in [
    ("?nonceWindow=5", ""),
    ("", "nonceWindow=5"),
    ("?nonceWindow=5", "nonceWindow=500"),
    ("?nonceWindow=500", "nonceWindow=5"),
  ] {
    assert_refused(
      request(
        HttpMethod::Put,
        &format!("/fapi/v3/order{query}"),
        form.as_bytes(),
      ),
      100,
      override_window,
      SigningError::ConflictingNonceWindow,
    );
  }
  for value in ["", "0", "60001", "5.5", "+5", "abc"] {
    assert_refused(
      request(
        HttpMethod::Post,
        "/fapi/v3/order",
        format!("nonceWindow={value}").as_bytes(),
      ),
      100,
      override_window,
      SigningError::InvalidNonceWindow,
    );
  }
  assert_refused(
    request(HttpMethod::Post, "/fapi/v3/order", &[0xff]),
    100,
    None,
    SigningError::InvalidParameters,
  );
}

#[test]
fn direct_canonical_message_construction_rejects_conflicting_values() {
  let params = vec![
    (String::from("nonce"), String::from("100")),
    (String::from("nonceWindow"), String::from("5")),
  ];
  assert_eq!(
    build_canonical_v3_msg(&params, &agent(), NonceUs::new(101), None),
    Err(SigningError::ConflictingNonce)
  );
  assert_eq!(
    build_canonical_v3_msg(
      &params,
      &agent(),
      NonceUs::new(100),
      Some(NonceWindow::try_new(500).unwrap()),
    ),
    Err(SigningError::ConflictingNonceWindow)
  );
}
