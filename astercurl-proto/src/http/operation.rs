//! Transport-blind AsterDEX V3 HTTP operation traits, encoded request envelope, and response
//! decoding helpers built on `tidecurl_utils`.

#[cfg(any(feature = "std", feature = "alloc"))]
use astercurl_types::Utf8Bytes;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use astercurl_types::{ApiError, Empty};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use serde::de::DeserializeOwned;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::{EncodedBody, HttpMethod};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use tidecurl_utils::{
  HttpStatusError, JsonCodec,
  http::{is_success_status, trim_ascii_whitespace},
};
use vitrina::View;

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use crate::error::{ApiErrorResponse, DecodeError, EncodeError};
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::network::EndpointHost;

/// Authentication class required by an AsterDEX V3 REST operation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum AuthRequirement {
  /// Public unauthenticated endpoint.
  #[view(str = "public")]
  Public,
  /// Signed by a delegated V3 EVM agent wallet (`AsterSignTransaction` EIP-712).
  #[view(str = "agent-signed")]
  AgentSigned,
  /// Signed by the user's main wallet (EVM EIP-712 or Solana Ed25519 approval).
  #[view(str = "main-wallet-signed")]
  MainWalletSigned,
}

/// Transport-blind serialized AsterDEX V3 HTTP request ready for signing or dispatch.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct EncodedRequest {
  /// Target logical AsterDEX host (`fapi`, `sapi`, or `chainapi`).
  host: EndpointHost,
  /// HTTP method (`GET`, `POST`, `PUT`, `DELETE`).
  method: HttpMethod,
  /// Relative path and optional RFC 3986 query string (for example, `"/fapi/v3/depth?symbol=BTCUSDT"`).
  #[view(get(const = false))]
  path_and_query: Utf8Bytes,
  /// Serialized request body (`Empty`, `FormUrlEncoded`, or `Json`).
  body: EncodedBody,
  /// Authentication class required before dispatch.
  auth: AuthRequirement,
  /// Documented request weight charged against AsterDEX's 1-minute sliding budget.
  weight: u32,
  /// Whether retrying this request on transport ambiguity is safe without deduplication.
  idempotent: bool,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl EncodedRequest {
  /// Returns `true` if this request requires delegated V3 agent EIP-712 signing.
  #[inline]
  pub const fn requires_agent_signature(&self) -> bool {
    matches!(self.auth, AuthRequirement::AgentSigned)
  }

  /// Returns `true` if this request requires main-wallet authorization signing.
  #[inline]
  pub const fn requires_main_wallet_signature(&self) -> bool {
    matches!(self.auth, AuthRequirement::MainWalletSigned)
  }
}

/// Transport-blind AsterDEX V3 REST operation encoding requests and decoding responses through a
/// pluggable [`JsonCodec`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub trait HttpOperation {
  /// Strongly-typed response decoded on HTTP 2xx success.
  type Response;

  /// Validates parameters and encodes this operation into a transport-blind [`EncodedRequest`].
  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError>;

  /// Decodes an HTTP response `(status, body)` into [`Self::Response`] or a structured
  /// [`DecodeError`].
  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError>;
}

/// Decodes an AsterDEX response, recognizing negative `code` and `msg` errors before attempting
/// the success type. Unstructured non-2xx bodies produce [`DecodeError::HttpStatus`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_aster_response<C: JsonCodec, T: DeserializeOwned>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<T, DecodeError> {
  // Error objects can carry additional fields even when strict response decoding is enabled.
  #[derive(serde::Deserialize)]
  struct ErrorEnvelope {
    code: i32,
    msg: Utf8Bytes,
  }

  let trimmed = trim_ascii_whitespace(body);
  if !trimmed.is_empty()
    && let Ok(error) = codec.decode_slice::<ErrorEnvelope>(trimmed)
    && (!is_success_status(status) || error.code < 0)
  {
    let api_err = ApiError::new(error.code.into(), error.msg);
    return Err(DecodeError::Api(ApiErrorResponse::new(status, api_err)));
  }
  if !is_success_status(status) {
    return Err(DecodeError::HttpStatus(HttpStatusError::from_bytes(
      status, body,
    )));
  }
  codec.decode_slice::<T>(body).map_err(DecodeError::from)
}

/// Decodes a void AsterDEX V3 endpoint response, accepting empty bodies, `{}`, or `null` on HTTP
/// 2xx while preserving structured [`DecodeError::Api`] decoding on any status.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_aster_empty<C: JsonCodec>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<Empty, DecodeError> {
  if is_success_status(status) && trim_ascii_whitespace(body).is_empty() {
    return Ok(Empty);
  }
  decode_aster_response(status, body, codec)
}
