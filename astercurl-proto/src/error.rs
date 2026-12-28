//! Protocol encoding, decoding, signing, endpoint validation, and WebSocket errors for AsterDEX V3.

#[cfg(any(feature = "std", feature = "alloc"))]
use astercurl_types::{ApiError, ErrorCode, Utf8Bytes};
use astercurl_types::{
  InvalidBuilderFeeError, InvalidClientOrderIdError, InvalidClientTranIdError,
  InvalidEvmAddressError, InvalidWalletAddressError,
};
use thiserror::Error;
use tidecurl_utils::EndpointUrlError;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::HttpStatusError;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use tidecurl_utils::JsonError;
use vitrina::View;

/// Identifies which AsterDEX endpoint URL field failed validation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum EndpointUrlField {
  /// Futures V3 REST base URL (`fapi`).
  #[view(str = "futures_rest_url")]
  FuturesRest,
  /// Spot V3 REST base URL (`sapi`).
  #[view(str = "spot_rest_url")]
  SpotRest,
  /// Aster Chain V3 REST base URL (`chainapi`).
  #[view(str = "chain_rest_url")]
  ChainRest,
  /// Futures WebSocket base URL (`fstream`).
  #[view(str = "futures_ws_url")]
  FuturesWs,
  /// Spot WebSocket base URL (`sstream`).
  #[view(str = "spot_ws_url")]
  SpotWs,
}

impl core::fmt::Display for EndpointUrlField {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// Invalid endpoint URL configuration override.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid {field}: {reason}")]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct EndpointConfigError {
  /// Endpoint field that failed validation.
  field: EndpointUrlField,
  /// Underlying strict RFC 3986 validation failure.
  #[source]
  reason: EndpointUrlError,
}

/// Structured AsterDEX non-2xx API error response (`{"code": -XXXX, "msg": "..."}`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("HTTP {status}: {error}")]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct ApiErrorResponse {
  /// Raw HTTP status code (`400`, `401`, `403`, `418`, `429`, `503`, etc.).
  status: u16,
  /// Structured AsterDEX negative integer error payload.
  #[source]
  #[view(get(const = false))]
  error: ApiError,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl ApiErrorResponse {
  /// Returns the numeric AsterDEX [`ErrorCode`].
  #[inline]
  pub const fn code(&self) -> ErrorCode {
    self.error.code()
  }

  /// Returns the server error diagnostic message.
  #[inline]
  pub fn message(&self) -> &str {
    self.error.msg()
  }

  /// Returns `true` if this error signals rate limiting or an automated IP ban.
  #[inline]
  pub const fn is_rate_limit(&self) -> bool {
    self.status == 429 || self.status == 418 || self.error.code().is_rate_limit()
  }

  /// Returns `true` if this error indicates an authentication or signature rejection.
  #[inline]
  pub const fn is_auth_error(&self) -> bool {
    self.status == 401 || self.status == 403 || self.error.code().is_auth_error()
  }

  /// Returns `true` if the V3 `nonceWindow` expired before sequencer execution (`-4227`).
  #[inline]
  pub const fn is_nonce_window_expired(&self) -> bool {
    self.error.code().is_nonce_window_expired()
  }

  /// Returns `true` if execution outcome is uncertain (HTTP `408`, statuses of `500` or higher,
  /// or Aster execution-unknown codes `-1006` or `-1007`).
  #[inline]
  pub const fn is_execution_unknown(&self) -> bool {
    self.status == 408 || self.status >= 500 || self.error.code().is_execution_unknown()
  }
}

/// Error returned while validating or encoding an AsterDEX V3 REST request.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum EncodeError {
  /// JSON serialization failed.
  #[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[error("json encode error: {0}")]
  Json(#[from] JsonError),
  /// Batch order or batch transfer count fell outside `1..=max`.
  #[error("invalid batch size {actual} (expected 1..={max})")]
  InvalidBatchSize {
    /// Caller-supplied batch length.
    actual: usize,
    /// Maximum batch length permitted by AsterDEX.
    max: usize,
  },
  /// Client order ID violated AsterDEX's wire regex.
  #[error("{0}")]
  InvalidClientOrderId(#[from] InvalidClientOrderIdError),
  /// Client transfer ID violated AsterDEX's length or character rules.
  #[error("{0}")]
  InvalidClientTranId(#[from] InvalidClientTranIdError),
  /// Builder fee rate exceeded the venue maximum or was negative.
  #[error("{0}")]
  InvalidBuilderFee(#[from] InvalidBuilderFeeError),
  /// EVM address failed syntax validation.
  #[error("{0}")]
  InvalidEvmAddress(#[from] InvalidEvmAddressError),
  /// Wallet address failed EVM/Solana syntax validation.
  #[error("{0}")]
  InvalidWalletAddress(#[from] InvalidWalletAddressError),
  /// Request parameter failed local validation.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("invalid request parameter: {0}")]
  InvalidParameter(Utf8Bytes),
}

/// Error returned while decoding an AsterDEX V3 REST response.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum DecodeError {
  /// JSON deserialization failed.
  #[cfg(feature = "serde")]
  #[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
  #[error("json decode error: {0}")]
  Json(#[from] JsonError),
  /// Structured AsterDEX `{"code": -XXXX, "msg": "..."}` API error response.
  #[error("{0}")]
  Api(#[from] ApiErrorResponse),
  /// Non-2xx HTTP status with an unstructured body.
  #[error("{0}")]
  HttpStatus(#[from] HttpStatusError),
  /// Expected UTF-8 payload contained invalid bytes.
  #[error("invalid UTF-8 payload: {0}")]
  InvalidUtf8(Utf8Bytes),
  /// A syntactically valid response lacked required operation-specific information.
  #[error("invalid response: {0}")]
  InvalidResponse(Utf8Bytes),
}

/// Error returned by the zero-crypto AsterDEX V3 signing boundary.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum SigningError {
  /// This operation requires the account owner's authorization.
  #[error("this operation requires main-wallet authorization")]
  MainWalletRequired,
  /// A guarded cancellation omitted the nonce of the original placement.
  #[error("guarded cancellation requires the original order nonce")]
  MissingOriginalNonce,
  /// An operation already specifies a different nonce.
  #[error("the request nonce must match the signing nonce")]
  ConflictingNonce,
  /// The encoded request deadline is outside the supported millisecond range.
  #[error("nonceWindow must be an integer in 1..=60000 milliseconds")]
  InvalidNonceWindow,
  /// The request deadline and the signing argument disagree.
  #[error("the request nonceWindow must match the signing nonceWindow")]
  ConflictingNonceWindow,
  /// The given parameters cannot be represented by a single canonical signing string.
  #[error("invalid or conflicting AsterDEX signing parameters")]
  InvalidParameters,
  /// Signature string was not a valid `0x`-prefixed 65-byte ECDSA hex string (130 hex chars).
  #[error("invalid 65-byte 0x-prefixed ECDSA signature hex")]
  InvalidSignature,
  /// Signer or user address failed validation.
  #[error("{0}")]
  InvalidEvmAddress(#[from] InvalidEvmAddressError),
  /// User wallet address failed validation.
  #[error("{0}")]
  InvalidWalletAddress(#[from] InvalidWalletAddressError),
  /// External cryptographic signer callback returned an error.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("signer failed: {0}")]
  SignerFailed(Utf8Bytes),
}

/// Error returned while driving `WsSession`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsProtocolError {
  /// Outbound control RPC frame could not be encoded.
  #[error("ws encode error: {0}")]
  Encode(#[from] EncodeError),
  /// Inbound WebSocket text frame could not be decoded.
  #[error("ws decode error: {0}")]
  Decode(#[from] DecodeError),
  /// Server returned an RPC error frame.
  #[error("ws server error: {0}")]
  ServerError(#[from] ApiError),
}
