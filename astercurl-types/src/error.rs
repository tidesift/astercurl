//! AsterDEX V3 negative integer error codes, API error payloads, empty response placeholder, and
//! parse/validation errors.

use core::fmt;

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;
use vitrina::View;

use crate::decimal::Decimal;

/// Transparent numeric AsterDEX V3 API error code (`i32`).
///
/// AsterDEX uses negative integer error codes across `-1000..-5099` alongside HTTP status codes
/// (`400`, `401`, `403`, `418`, `429`, `503`). Unknown future codes deserialize losslessly.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct ErrorCode(i32);

impl ErrorCode {
  // General / Network (-1000..-1099)
  /// Unknown error (`-1000`; also returned with HTTP 400 on missing or invalid V3 signature).
  pub const UNKNOWN: Self = Self(-1000);
  /// Internal server disconnection (`-1001`).
  pub const DISCONNECTED: Self = Self(-1001);
  /// Request not authorized (`-1002`).
  pub const UNAUTHORIZED: Self = Self(-1002);
  /// IP or account request rate limit exceeded (`-1003`).
  pub const TOO_MANY_REQUESTS: Self = Self(-1003);
  /// Server busy; retry later (`-1004`).
  pub const SERVER_BUSY: Self = Self(-1004);
  /// Unexpected response from matching engine (`-1006`; execution status unknown).
  pub const UNEXPECTED_RESP: Self = Self(-1006);
  /// Backend timeout (`-1007`; execution status unknown — query by client order ID before retry).
  pub const TIMEOUT: Self = Self(-1007);
  /// Unsupported order composition (`-1014`).
  pub const UNKNOWN_ORDER_COMPOSITION: Self = Self(-1014);
  /// Order rate limit exceeded (`-1015`).
  pub const TOO_MANY_ORDERS: Self = Self(-1015);
  /// Service shutting down (`-1016`).
  pub const SERVICE_SHUTTING_DOWN: Self = Self(-1016);
  /// Operation not supported (`-1020`).
  pub const UNSUPPORTED_OPERATION: Self = Self(-1020);
  /// Timestamp outside `recvWindow` or clock skew too large (`-1021`).
  pub const INVALID_TIMESTAMP: Self = Self(-1021);
  /// Cryptographic signature verification failed (`-1022`).
  pub const INVALID_SIGNATURE: Self = Self(-1022);
  /// `startTime` is greater than `endTime` (`-1023`).
  pub const START_TIME_GREATER_THAN_END_TIME: Self = Self(-1023);

  // Request issues (-1100..-1199)
  /// Illegal characters in parameter (`-1100`).
  pub const ILLEGAL_CHARS: Self = Self(-1100);
  /// Too many parameters sent for endpoint (`-1101`).
  pub const TOO_MANY_PARAMETERS: Self = Self(-1101);
  /// Mandatory parameter empty or malformed (`-1102`).
  pub const MANDATORY_PARAM_EMPTY_OR_MALFORMED: Self = Self(-1102);
  /// Unknown parameter sent (`-1103`).
  pub const UNKNOWN_PARAM: Self = Self(-1103);
  /// Not all sent parameters were read (`-1104`).
  pub const UNREAD_PARAMETERS: Self = Self(-1104);
  /// Parameter was empty (`-1105`).
  pub const PARAM_EMPTY: Self = Self(-1105);
  /// Parameter sent when not required (`-1106`).
  pub const PARAM_NOT_REQUIRED: Self = Self(-1106);
  /// No orders on book for symbol (`-1112`).
  pub const NO_DEPTH: Self = Self(-1112);
  /// `timeInForce` parameter sent when not required (`-1114`).
  pub const TIF_NOT_REQUIRED: Self = Self(-1114);
  /// Invalid `timeInForce` value (`-1115`).
  pub const INVALID_TIF: Self = Self(-1115);
  /// Invalid order `type` value (`-1116`).
  pub const INVALID_ORDER_TYPE: Self = Self(-1116);
  /// Invalid `side` value (`-1117`).
  pub const INVALID_SIDE: Self = Self(-1117);
  /// New client order ID was empty (`-1118`).
  pub const EMPTY_NEW_CL_ORD_ID: Self = Self(-1118);
  /// Original client order ID was empty (`-1119`).
  pub const EMPTY_ORG_CL_ORD_ID: Self = Self(-1119);
  /// Invalid kline `interval` (`-1120`).
  pub const BAD_INTERVAL: Self = Self(-1120);
  /// Invalid symbol (`-1121`).
  pub const BAD_SYMBOL: Self = Self(-1121);
  /// Invalid or expired `listenKey` (`-1125`).
  pub const INVALID_LISTEN_KEY: Self = Self(-1125);
  /// Lookup interval too wide (`-1127`).
  pub const MORE_THAN_XX_HOURS: Self = Self(-1127);
  /// Invalid combination of optional parameters (`-1128`).
  pub const OPTIONAL_PARAMS_BAD_COMBO: Self = Self(-1128);
  /// Invalid data sent for parameter (`-1130`).
  pub const INVALID_PARAMETER: Self = Self(-1130);
  /// Invalid `newOrderRespType` (`-1136`).
  pub const INVALID_NEW_ORDER_RESP_TYPE: Self = Self(-1136);

  // Processing issues (-2000..-2099)
  /// New order rejected (`-2010`).
  pub const NEW_ORDER_REJECTED: Self = Self(-2010);
  /// Cancel order rejected (`-2011`).
  pub const CANCEL_REJECTED: Self = Self(-2011);
  /// Order does not exist (`-2013`).
  pub const NO_SUCH_ORDER: Self = Self(-2013);
  /// API key or agent format invalid (`-2014`).
  pub const BAD_API_KEY_FMT: Self = Self(-2014);
  /// Invalid key, IP, or permissions for action (`-2015`).
  pub const REJECTED_MBX_KEY: Self = Self(-2015);
  /// No trading window available (`-2016`).
  pub const NO_TRADING_WINDOW: Self = Self(-2016);
  /// Balance is not sufficient (`-2018`).
  pub const BALANCE_NOT_SUFFICIENT: Self = Self(-2018);
  /// Margin is insufficient (`-2019`).
  pub const MARGIN_NOT_SUFFICIENT: Self = Self(-2019);
  /// Order unable to fill (`-2020`).
  pub const UNABLE_TO_FILL: Self = Self(-2020);
  /// Order would immediately trigger (`-2021`).
  pub const ORDER_WOULD_IMMEDIATELY_TRIGGER: Self = Self(-2021);
  /// Reduce-only order rejected (`-2022`).
  pub const REDUCE_ONLY_REJECT: Self = Self(-2022);
  /// User is currently in liquidation (`-2023`).
  pub const USER_IN_LIQUIDATION: Self = Self(-2023);
  /// Position is not sufficient (`-2024`).
  pub const POSITION_NOT_SUFFICIENT: Self = Self(-2024);
  /// Maximum open orders limit reached (`-2025`).
  pub const MAX_OPEN_ORDER_EXCEEDED: Self = Self(-2025);
  /// Order type not supported for reduce-only (`-2026`).
  pub const REDUCE_ONLY_ORDER_TYPE_NOT_SUPPORTED: Self = Self(-2026);
  /// Exceeded maximum allowable position at current leverage (`-2027`).
  pub const MAX_LEVERAGE_RATIO: Self = Self(-2027);
  /// Leverage smaller than permitted (`-2028`).
  pub const MIN_LEVERAGE_RATIO: Self = Self(-2028);

  // Filters, Strategy, Chase & Nonce (-4000..-4999)
  /// Invalid order status (`-4000`).
  pub const INVALID_ORDER_STATUS: Self = Self(-4000);
  /// Price less than zero (`-4001`).
  pub const PRICE_LESS_THAN_ZERO: Self = Self(-4001);
  /// Price greater than `maxPrice` (`-4002`).
  pub const PRICE_GREATER_THAN_MAX_PRICE: Self = Self(-4002);
  /// Quantity less than zero (`-4003`).
  pub const QTY_LESS_THAN_ZERO: Self = Self(-4003);
  /// Quantity less than `minQty` (`-4004`).
  pub const QTY_LESS_THAN_MIN_QTY: Self = Self(-4004);
  /// Quantity greater than `maxQty` (`-4005`).
  pub const QTY_GREATER_THAN_MAX_QTY: Self = Self(-4005);
  /// Stop price less than zero (`-4006`).
  pub const STOP_PRICE_LESS_THAN_ZERO: Self = Self(-4006);
  /// Stop price greater than `maxPrice` (`-4007`).
  pub const STOP_PRICE_GREATER_THAN_MAX_PRICE: Self = Self(-4007);
  /// Price less than `minPrice` (`-4013`).
  pub const PRICE_LESS_THAN_MIN_PRICE: Self = Self(-4013);
  /// Price not a multiple of `tickSize` (`-4014`).
  pub const PRICE_NOT_INCREASED_BY_TICK_SIZE: Self = Self(-4014);
  /// Client order ID length invalid (`-4015`).
  pub const INVALID_CL_ORD_ID_LEN: Self = Self(-4015);
  /// Price exceeds upper percent-price multiplier (`-4016`).
  pub const PRICE_HIGHER_THAN_MULTIPLIER_UP: Self = Self(-4016);
  /// Quantity not a multiple of `stepSize` (`-4023`).
  pub const QTY_NOT_INCREASED_BY_STEP_SIZE: Self = Self(-4023);
  /// Price below lower percent-price multiplier (`-4024`).
  pub const PRICE_LOWER_THAN_MULTIPLIER_DOWN: Self = Self(-4024);
  /// Invalid leverage (`-4028`).
  pub const INVALID_LEVERAGE: Self = Self(-4028);
  /// No need to change margin type (`-4046`).
  pub const NO_NEED_TO_CHANGE_MARGIN_TYPE: Self = Self(-4046);
  /// Cannot change margin type while open orders exist (`-4047`).
  pub const THERE_EXISTS_OPEN_ORDERS: Self = Self(-4047);
  /// Cannot change margin type while position exists (`-4048`).
  pub const THERE_EXISTS_QUANTITY: Self = Self(-4048);
  /// No need to change position side (`-4059`).
  pub const NO_NEED_TO_CHANGE_POSITION_SIDE: Self = Self(-4059);
  /// Order position side does not match user setting (`-4061`).
  pub const POSITION_SIDE_NOT_MATCH: Self = Self(-4061);
  /// Invalid `clientTranId` length (`-4114`).
  pub const INVALID_CLIENT_TRAN_ID_LEN: Self = Self(-4114);
  /// Duplicate `clientTranId` within the 7-day idempotency window (`-4115`).
  pub const DUPLICATED_CLIENT_TRAN_ID: Self = Self(-4115);
  /// Mark price unavailable (`-4125`).
  pub const MARK_PRICE_UNAVAILABLE: Self = Self(-4125);
  /// Strategy order sanity check failed (`-4142`; may arrive inside HTTP 200 `failureCode`).
  pub const STRATEGY_SANITY_CHECK_FAILED: Self = Self(-4142);
  /// Order notional below `minNotional` (`-4164`).
  pub const MIN_NOTIONAL_NOT_MET: Self = Self(-4164);
  /// V3 agent `nonceWindow` expired (`-4227`).
  pub const NONCE_WINDOW_EXPIRED: Self = Self(-4227);

  // Deposit / Withdraw (-5000..-5099)
  /// Main wallet has not completed its required initial deposit (`-5050`).
  pub const DEPOSIT_REQUIRED: Self = Self(-5050);

  /// Creates an [`ErrorCode`] from its raw numeric code.
  #[inline]
  pub const fn new(code: i32) -> Self {
    Self(code)
  }

  /// Returns the raw numeric error code.
  #[inline]
  pub const fn get(self) -> i32 {
    self.0
  }

  /// Returns `true` if this error represents rate limiting or an automated IP ban (`-1003`, `-1015`, `418`, `429`).
  #[inline]
  pub const fn is_rate_limit(self) -> bool {
    matches!(self.0, -1003 | -1015 | 418 | 429)
  }

  /// Returns `true` if this error indicates an authentication or signature rejection.
  #[inline]
  pub const fn is_auth_error(self) -> bool {
    matches!(self.0, -1002 | -1022 | -2014 | -2015 | 401 | 403)
  }

  /// Returns `true` if the server requires a main-wallet deposit before using this endpoint (`-5050`).
  #[inline]
  pub const fn is_deposit_required(self) -> bool {
    self.0 == Self::DEPOSIT_REQUIRED.0
  }

  /// Returns `true` if the V3 `nonceWindow` expired before sequencer execution (`-4227`).
  #[inline]
  pub const fn is_nonce_window_expired(self) -> bool {
    self.0 == Self::NONCE_WINDOW_EXPIRED.0
  }

  /// Returns `true` if execution status is unknown (`-1006`, `-1007`, or HTTP `503`).
  ///
  /// Callers MUST query by `origClientOrderId` rather than assuming failure.
  #[inline]
  pub const fn is_execution_unknown(self) -> bool {
    matches!(self.0, -1006 | -1007 | 503)
  }
}

impl From<i32> for ErrorCode {
  #[inline]
  fn from(code: i32) -> Self {
    Self(code)
  }
}

impl From<ErrorCode> for i32 {
  #[inline]
  fn from(code: ErrorCode) -> Self {
    code.0
  }
}

impl fmt::Display for ErrorCode {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

/// Empty payload placeholder for void REST endpoints (`GET /fapi/v3/ping`, `GET /api/v3/ping`,
/// `PUT`/`DELETE /fapi/v3/listenKey`, `POST /fapi/v3/noop`).
///
/// Accepts `null`, `{}`, or unit on deserialization and serializes as `{}`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct Empty;

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  impl Serialize for Empty {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let map = serializer.serialize_map(Some(0))?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for Empty {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct EmptyVisitor;

      impl<'de> Visitor<'de> for EmptyVisitor {
        type Value = Empty;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("null or an empty JSON object")
        }

        fn visit_unit<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(Empty)
        }

        fn visit_none<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(Empty)
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          #[cfg(feature = "strict-serde")]
          {
            struct RejectKey;

            impl Visitor<'_> for RejectKey {
              type Value = ();

              fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("no fields")
              }

              fn visit_str<E: DeError>(self, key: &str) -> Result<(), E> {
                Err(E::unknown_field(key, &[]))
              }
            }

            struct RejectKeySeed;

            impl<'de> serde::de::DeserializeSeed<'de> for RejectKeySeed {
              type Value = ();

              fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
                deserializer.deserialize_str(RejectKey)
              }
            }

            if map.next_key_seed(RejectKeySeed)?.is_some() {
              return Err(A::Error::custom("unexpected field in empty object"));
            }
          }
          #[cfg(not(feature = "strict-serde"))]
          while map
            .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
            .is_some()
          {}
          Ok(Empty)
        }
      }

      deserializer.deserialize_any(EmptyVisitor)
    }
  }
};

/// Uniform AsterDEX REST error payload (`{"code": -XXXX, "msg": "..."}`).
///
/// Returned across HTTP `400`, `401`, `403`, `418`, `429`, and `503` error responses (including
/// unauthenticated V3 requests returning HTTP `400` with `code: -1000`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("AsterDEX API error {code}: {msg}")]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ApiError {
  /// Negative integer AsterDEX error code.
  code: ErrorCode,
  /// Human-readable server error message.
  #[view(new(into), get(const = false))]
  msg: Utf8Bytes,
}

/// Error returned when parsing a [`Decimal`] fails.
#[derive(Debug, Clone, PartialEq, Error)]
#[error("invalid decimal value: {0}")]
pub struct ParseDecimalError(rust_decimal::Error);

impl ParseDecimalError {
  #[inline]
  pub(crate) const fn new(inner: rust_decimal::Error) -> Self {
    Self(inner)
  }
}

/// Error returned when parsing a closed enumeration from a wire string fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid value for {expected}")]
#[view(view = copy, get(const, attrs(inline)))]
pub struct ParseEnumError {
  /// Name of the target enumeration type.
  expected: &'static str,
}

impl ParseEnumError {
  /// Creates a [`ParseEnumError`] naming the expected enum type.
  #[inline]
  pub const fn new(expected: &'static str) -> Self {
    Self { expected }
  }
}

/// Error returned when constructing a [`NonceWindow`](crate::ids::NonceWindow) outside `1..=60_000` ms.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid nonceWindow {value}: must be in 1..=60000 ms")]
#[view(view = copy, get(const, attrs(inline)))]
pub struct InvalidNonceWindowError {
  /// The rejected millisecond window value.
  value: u16,
}

impl InvalidNonceWindowError {
  /// Creates an [`InvalidNonceWindowError`] for `value`.
  #[inline]
  pub const fn new(value: u16) -> Self {
    Self { value }
  }
}

/// Error returned when a builder fee rate is negative or exceeds the maximum cap (`0.001` = 10 bps).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid builder fee rate {fee}: must be between 0 and {max}")]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct InvalidBuilderFeeError {
  /// The rejected builder fee rate.
  fee: Decimal,
  /// The maximum allowed builder fee rate.
  max: Decimal,
}

/// Error returned when validating a `ClientOrderId` fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid clientOrderId: expected 1..=36 chars matching [\\.A-Z:/a-z0-9_-]")]
#[view(view = copy)]
pub struct InvalidClientOrderIdError;

impl InvalidClientOrderIdError {
  /// Creates a new [`InvalidClientOrderIdError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}

/// Error returned when validating a `ClientTranId` fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid clientTranId length or characters")]
#[view(view = copy)]
pub struct InvalidClientTranIdError;

impl InvalidClientTranIdError {
  /// Creates a new [`InvalidClientTranIdError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}

/// Error returned when validating a `WalletAddress` fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid wallet address: expected 0x EVM address (40 hex digits) or Base58 Solana pubkey")]
#[view(view = copy)]
pub struct InvalidWalletAddressError;

impl InvalidWalletAddressError {
  /// Creates a new [`InvalidWalletAddressError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}

/// Error returned when validating an `EvmAddress` fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid EVM address: expected 0x prefix followed by 40 hex digits")]
#[view(view = copy)]
pub struct InvalidEvmAddressError;

impl InvalidEvmAddressError {
  /// Creates a new [`InvalidEvmAddressError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}
