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

/// Deserializes a value only from a map, never from a positional sequence.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
pub(super) struct Named<T>(pub(super) T);

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for Named<T> {
  fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    struct MapVisitor<T>(core::marker::PhantomData<T>);

    impl<'de, T: serde::Deserialize<'de>> serde::de::Visitor<'de> for MapVisitor<T> {
      type Value = Named<T>;

      fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("an object with named fields")
      }

      fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        T::deserialize(serde::de::value::MapAccessDeserializer::new(map)).map(Named)
      }
    }

    deserializer.deserialize_map(MapVisitor(core::marker::PhantomData))
  }
}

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
  #[derive(serde::Deserialize)]
  #[serde(untagged)]
  enum ErrorNumber {
    Integer(i64),
    String(Utf8Bytes),
  }

  impl ErrorNumber {
    fn is_negative(&self) -> bool {
      match self {
        Self::Integer(value) => *value < 0,
        Self::String(value) => value.as_str().parse::<i128>().is_ok_and(|value| value < 0),
      }
    }

    fn value(&self) -> Option<i32> {
      match self {
        Self::Integer(value) => i32::try_from(*value).ok(),
        Self::String(value) => value.as_str().parse().ok(),
      }
    }
  }

  // Error objects can carry additional fields even when strict response decoding is enabled.
  #[derive(serde::Deserialize)]
  struct ErrorProbe {
    code: ErrorNumber,
  }

  #[derive(serde::Deserialize)]
  struct ErrorEnvelope {
    code: ErrorNumber,
    msg: Utf8Bytes,
  }

  let trimmed = trim_ascii_whitespace(body);
  if !trimmed.is_empty()
    && let Ok(Named(probe)) = codec.decode_slice::<Named<ErrorProbe>>(trimmed)
    && probe.code.is_negative()
  {
    let Some(code) = probe.code.value() else {
      return Err(DecodeError::InvalidResponse(Utf8Bytes::from_static(
        "invalid API error code",
      )));
    };
    let Named(error) = codec.decode_slice::<Named<ErrorEnvelope>>(trimmed)?;
    if error.code.value() != Some(code) {
      return Err(DecodeError::InvalidResponse(Utf8Bytes::from_static(
        "inconsistent API error code",
      )));
    }
    let api_err = ApiError::new(code.into(), error.msg);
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
