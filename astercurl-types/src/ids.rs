//! Strongly-typed AsterDEX V3 identifiers, nonces, timestamps, and EVM/Solana wallet primitives.

#[cfg(any(feature = "std", feature = "alloc"))]
use core::{borrow::Borrow, ops::Deref};
use core::{fmt, str::FromStr};

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::error::InvalidNonceWindowError;
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::error::{
  InvalidClientOrderIdError, InvalidClientTranIdError, InvalidEvmAddressError,
  InvalidWalletAddressError,
};

/// Minimum allowed V3 agent `nonceWindow` duration in milliseconds (`1` ms).
pub const MIN_NONCE_WINDOW_MS: u16 = 1;

/// Maximum allowed V3 agent `nonceWindow` duration in milliseconds (`60_000` ms).
pub const MAX_NONCE_WINDOW_MS: u16 = 60_000;

/// Aster Chain mainnet EVM chain ID (`1666`).
pub const ASTER_MAINNET_CHAIN_ID: ChainId = ChainId::new(1666);

/// Aster Chain testnet EVM chain ID (`714`).
pub const ASTER_TESTNET_CHAIN_ID: ChainId = ChainId::new(714);

/// Zero 20-byte EVM address (`verifyingContract` in Aster V3 EIP-712 domain).
pub const ZERO_EVM_ADDRESS: &str = "0x0000000000000000000000000000000000000000";

int_id_newtype!(
  /// Exchange-assigned numeric order identifier (`i64`).
  OrderId(i64)
);

int_id_newtype!(
  /// Exchange-assigned trade fill identifier (`i64`).
  TradeId(i64)
);

int_id_newtype!(
  /// Exchange-assigned aggregate trade identifier (`i64`).
  AggTradeId(i64)
);

int_id_newtype!(
  /// Monotonic order book depth update sequence identifier (`u64`).
  UpdateId(u64)
);

int_id_newtype!(
  /// Microsecond Unix timestamp nonce (`u64`) for V3 EIP-712 agent and main-wallet requests.
  ///
  /// AsterDEX validates that nonces fall within ±60 seconds of server time and tracks a
  /// per-agent-address sliding set of the 100 most recent nonces.
  NonceUs(u64)
);

int_id_newtype!(
  /// EVM chain identifier (`u64`, for example `1666` Aster Chain Mainnet, `714` Testnet, `56` BNB Chain).
  ChainId(u64)
);

/// Validated `nonceWindow` validity duration in milliseconds (`1..=60_000`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "u16", into = "u16"))]
pub struct NonceWindow(u16);

#[cfg(all(test, feature = "serde"))]
mod tests;

impl NonceWindow {
  /// Minimum allowed window (`1` ms).
  pub const MIN: Self = Self(MIN_NONCE_WINDOW_MS);

  /// Maximum allowed window (`60_000` ms).
  pub const MAX: Self = Self(MAX_NONCE_WINDOW_MS);

  /// Validates and constructs a [`NonceWindow`] within `1..=60_000` milliseconds.
  #[inline]
  pub const fn try_new(millis: u16) -> Result<Self, InvalidNonceWindowError> {
    if millis < MIN_NONCE_WINDOW_MS || millis > MAX_NONCE_WINDOW_MS {
      Err(InvalidNonceWindowError::new(millis))
    } else {
      Ok(Self(millis))
    }
  }

  /// Returns the window duration in milliseconds.
  #[inline]
  pub const fn as_millis(self) -> u16 {
    self.0
  }
}

impl From<NonceWindow> for u16 {
  #[inline]
  fn from(window: NonceWindow) -> Self {
    window.0
  }
}

impl TryFrom<u16> for NonceWindow {
  type Error = InvalidNonceWindowError;

  #[inline]
  fn try_from(millis: u16) -> Result<Self, InvalidNonceWindowError> {
    Self::try_new(millis)
  }
}

impl fmt::Display for NonceWindow {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

/// Unix epoch timestamp in **milliseconds** (`i64`).
///
/// Used across AsterDEX V3 REST and WebSocket endpoints (`serverTime`, `E`, `T`, `fundingTime`,
/// `updateTime`, `insertTime`, `approveTime`, `createTime`, kline open/close times).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct TimestampMs(i64);

impl TimestampMs {
  /// Sentinel zero timestamp (`0`).
  pub const ZERO: Self = Self(0);

  /// Creates a [`TimestampMs`] from raw Unix milliseconds.
  #[inline]
  pub const fn new(millis: i64) -> Self {
    Self(millis)
  }

  /// Returns the raw Unix milliseconds value.
  #[inline]
  pub const fn as_millis(self) -> i64 {
    self.0
  }

  /// Returns `true` if this timestamp equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }
}

impl From<i64> for TimestampMs {
  #[inline]
  fn from(millis: i64) -> Self {
    Self(millis)
  }
}

impl From<TimestampMs> for i64 {
  #[inline]
  fn from(ts: TimestampMs) -> Self {
    ts.0
  }
}

impl fmt::Display for TimestampMs {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for TimestampMs {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<i64>().map(Self)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// AsterDEX trading pair symbol (for example, `BTCUSDT` or `ASTERUSDT`).
  Symbol
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// AsterDEX asset ticker (for example, `USDT`, `USDF`, `BTC`, or `ASTER`).
  Asset
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Client-assigned order identifier (`newClientOrderId` / `clientOrderId`).
  ///
  /// Validated against AsterDEX's wire regex `^[\.A-Z\:/a-z0-9_-]{1,36}$` via
  /// [`ClientOrderId::try_new`] and [`ClientOrderId::is_valid_str`].
  ClientOrderId
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl ClientOrderId {
  /// Validates and constructs a [`ClientOrderId`] matching `^[\.A-Z\:/a-z0-9_-]{1,36}$`.
  #[inline]
  pub fn try_new(value: impl Into<Self>) -> Result<Self, InvalidClientOrderIdError> {
    let id = value.into();
    if Self::is_valid_str(id.as_str()) {
      Ok(id)
    } else {
      Err(InvalidClientOrderIdError::new())
    }
  }

  /// Returns `true` if `s` matches `^[\.A-Z\:/a-z0-9_-]{1,36}$`.
  #[inline]
  pub fn is_valid_str(s: &str) -> bool {
    !s.is_empty()
      && s.len() <= 36
      && s
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b':' | b'/' | b'_' | b'-'))
  }

  /// Returns `true` if the stored identifier satisfies AsterDEX's wire pattern.
  #[inline]
  pub fn is_valid(&self) -> bool {
    Self::is_valid_str(self.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Client-assigned idempotent transfer identifier (`clientTranId`).
  ///
  /// Wallet transfers require `1..=63` characters; Aster Chain batch transfers require
  /// `20..=64` characters.
  ClientTranId
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl ClientTranId {
  /// Validates and constructs a [`ClientTranId`] for Aster Chain batch transfers (`20..=64` ASCII
  /// graphic characters).
  #[inline]
  pub fn try_new_batch(value: impl Into<Self>) -> Result<Self, InvalidClientTranIdError> {
    let id = value.into();
    if Self::is_valid_batch_str(id.as_str()) {
      Ok(id)
    } else {
      Err(InvalidClientTranIdError::new())
    }
  }

  /// Validates and constructs a [`ClientTranId`] for wallet transfers (`1..=63` ASCII graphic
  /// characters).
  #[inline]
  pub fn try_new_wallet(value: impl Into<Self>) -> Result<Self, InvalidClientTranIdError> {
    let id = value.into();
    if Self::is_valid_wallet_str(id.as_str()) {
      Ok(id)
    } else {
      Err(InvalidClientTranIdError::new())
    }
  }

  /// Returns `true` if `s` is 20 to 64 ASCII non-whitespace characters (Aster Chain batch-transfer rule).
  #[inline]
  pub fn is_valid_batch_str(s: &str) -> bool {
    (20..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_graphic())
  }

  /// Returns `true` if `s` is 1 to 63 ASCII non-whitespace characters (wallet-transfer rule).
  #[inline]
  pub fn is_valid_wallet_str(s: &str) -> bool {
    (1..=63).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_graphic())
  }
}

/// Authenticated WebSocket user data stream listen key (`POST /fapi/v3/listenKey` or `/api/v3/listenKey`).
///
/// The [`fmt::Debug`] implementation redacts the secret token while [`fmt::Display`] and
/// [`ListenKey::as_str`] expose the raw key for WebSocket URL assembly.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct ListenKey(Utf8Bytes);

#[cfg(any(feature = "std", feature = "alloc"))]
impl ListenKey {
  /// Creates a [`ListenKey`] from its underlying [`Utf8Bytes`].
  #[inline]
  pub const fn new(value: Utf8Bytes) -> Self {
    Self(value)
  }

  /// Creates a [`ListenKey`] borrowing a static string slice without copying or allocating.
  #[inline]
  pub const fn from_static(s: &'static str) -> Self {
    Self(Utf8Bytes::from_static(s))
  }

  /// Returns the underlying listen key string slice.
  #[inline]
  pub fn as_str(&self) -> &str {
    self.0.as_str()
  }

  /// Consumes `self` and returns the inner [`Utf8Bytes`].
  #[inline]
  pub fn into_inner(self) -> Utf8Bytes {
    self.0
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl fmt::Debug for ListenKey {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("ListenKey([REDACTED])")
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Deref for ListenKey {
  type Target = str;

  #[inline]
  fn deref(&self) -> &Self::Target {
    self.0.as_str()
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl AsRef<str> for ListenKey {
  #[inline]
  fn as_ref(&self) -> &str {
    self.0.as_str()
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Borrow<str> for ListenKey {
  #[inline]
  fn borrow(&self) -> &str {
    self.0.as_str()
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl fmt::Display for ListenKey {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.0.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<Utf8Bytes> for ListenKey {
  #[inline]
  fn from(value: Utf8Bytes) -> Self {
    Self(value)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<ListenKey> for Utf8Bytes {
  #[inline]
  fn from(value: ListenKey) -> Self {
    value.0
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<&str> for ListenKey {
  #[inline]
  fn from(s: &str) -> Self {
    Self(Utf8Bytes::copy_from_str(s))
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<std::string::String> for ListenKey {
  #[inline]
  fn from(s: std::string::String) -> Self {
    Self(crate::utf8_from_string(s))
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl FromStr for ListenKey {
  type Err = core::convert::Infallible;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::convert::Infallible> {
    Ok(Self::from(s))
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// `0x`-prefixed 20-byte EVM address (agent signer, builder address, token contract, or EVM main wallet).
  EvmAddress
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl EvmAddress {
  /// The zero EVM address (`0x0000000000000000000000000000000000000000`).
  #[inline]
  pub const fn zero() -> Self {
    Self(Utf8Bytes::from_static(ZERO_EVM_ADDRESS))
  }

  /// Validates and constructs an [`EvmAddress`] (`0x` followed by exactly 40 ASCII hex digits).
  #[inline]
  pub fn try_new(value: impl Into<Self>) -> Result<Self, InvalidEvmAddressError> {
    let addr = value.into();
    if Self::is_valid_str(addr.as_str()) {
      Ok(addr)
    } else {
      Err(InvalidEvmAddressError::new())
    }
  }

  /// Returns `true` if `s` has a `0x` prefix followed by exactly 40 ASCII hexadecimal digits.
  #[inline]
  pub fn is_valid_str(s: &str) -> bool {
    let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) else {
      return false;
    };
    hex.len() == 40 && hex.bytes().all(|b| b.is_ascii_hexdigit())
  }

  /// Returns `true` if the stored string is a valid 20-byte `0x`-prefixed EVM address.
  #[inline]
  pub fn is_valid(&self) -> bool {
    Self::is_valid_str(self.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// AsterDEX user or main wallet address supporting both `0x`-prefixed EVM addresses and
  /// Base58 Solana public keys.
  WalletAddress
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl WalletAddress {
  /// Validates and constructs a [`WalletAddress`] accepting either a `0x` EVM address or a
  /// Base58 Solana public key (`32..=44` Base58 characters).
  #[inline]
  pub fn try_new(value: impl Into<Self>) -> Result<Self, InvalidWalletAddressError> {
    let addr = value.into();
    if Self::is_valid_str(addr.as_str()) {
      Ok(addr)
    } else {
      Err(InvalidWalletAddressError::new())
    }
  }

  /// Returns `true` if `s` is a valid `0x`-prefixed 20-byte EVM address.
  #[inline]
  pub fn is_valid_evm_str(s: &str) -> bool {
    EvmAddress::is_valid_str(s)
  }

  /// Returns `true` if `s` is a syntactically valid Base58 Solana public key (`32..=44` Base58 chars).
  #[inline]
  pub fn is_valid_solana_str(s: &str) -> bool {
    (32..=44).contains(&s.len())
      && s.bytes().all(|b| {
        matches!(
          b,
          b'1'..=b'9' | b'A'..=b'H' | b'J'..=b'N' | b'P'..=b'Z' | b'a'..=b'k' | b'm'..=b'z'
        )
      })
  }

  /// Returns `true` if `s` is either a valid EVM address or a valid Base58 Solana address.
  #[inline]
  pub fn is_valid_str(s: &str) -> bool {
    Self::is_valid_evm_str(s) || Self::is_valid_solana_str(s)
  }

  /// Returns `true` if this wallet address is an EVM `0x` address.
  #[inline]
  pub fn is_evm(&self) -> bool {
    Self::is_valid_evm_str(self.as_str())
  }

  /// Returns `true` if this wallet address is a Base58 Solana public key.
  #[inline]
  pub fn is_solana(&self) -> bool {
    Self::is_valid_solana_str(self.as_str())
  }

  /// Returns `true` if this wallet address is either a valid EVM or Solana address.
  #[inline]
  pub fn is_valid(&self) -> bool {
    Self::is_valid_str(self.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<EvmAddress> for WalletAddress {
  #[inline]
  fn from(address: EvmAddress) -> Self {
    Self(address.into_inner())
  }
}
