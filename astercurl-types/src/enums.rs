//! Closed and open protocol enumerations for AsterDEX V3 REST and WebSocket APIs.

use core::time::Duration;

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::error::ParseEnumError;

/// Order or trade direction (`"BUY"` or `"SELL"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OrderSide {
  /// Buy / bid side (`"BUY"`).
  #[view(str = "BUY")]
  #[cfg_attr(feature = "serde", serde(rename = "BUY"))]
  Buy,
  /// Sell / ask side (`"SELL"`).
  #[view(str = "SELL")]
  #[cfg_attr(feature = "serde", serde(rename = "SELL"))]
  Sell,
}

impl OrderSide {
  /// Returns the opposite order side (`Buy` <-> `Sell`).
  #[inline]
  pub const fn opposite(self) -> Self {
    match self {
      Self::Buy => Self::Sell,
      Self::Sell => Self::Buy,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "BUY" => Ok(Self::Buy),
      "SELL" => Ok(Self::Sell),
      _ => Err(ParseEnumError::new("OrderSide")),
    }
  }
}

closed_str_enum_impls!(OrderSide, ParseEnumError);

/// Perpetual position direction (`"BOTH"` in one-way mode, `"LONG"` or `"SHORT"` in hedge mode).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum PositionSide {
  /// One-way position mode (`"BOTH"`).
  #[view(str = "BOTH")]
  #[cfg_attr(feature = "serde", serde(rename = "BOTH"))]
  Both,
  /// Hedge-mode long position (`"LONG"`).
  #[view(str = "LONG")]
  #[cfg_attr(feature = "serde", serde(rename = "LONG"))]
  Long,
  /// Hedge-mode short position (`"SHORT"`).
  #[view(str = "SHORT")]
  #[cfg_attr(feature = "serde", serde(rename = "SHORT"))]
  Short,
}

impl PositionSide {
  /// Returns the opposite hedge-mode direction (`Long` <-> `Short`), preserving `Both`.
  #[inline]
  pub const fn opposite(self) -> Self {
    match self {
      Self::Both => Self::Both,
      Self::Long => Self::Short,
      Self::Short => Self::Long,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "BOTH" => Ok(Self::Both),
      "LONG" => Ok(Self::Long),
      "SHORT" => Ok(Self::Short),
      _ => Err(ParseEnumError::new("PositionSide")),
    }
  }
}

closed_str_enum_impls!(PositionSide, ParseEnumError);

/// Trigger reference price type for conditional orders (`"MARK_PRICE"` or `"CONTRACT_PRICE"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WorkingType {
  /// Trigger against the mark price (`"MARK_PRICE"`).
  #[view(str = "MARK_PRICE")]
  #[cfg_attr(feature = "serde", serde(rename = "MARK_PRICE"))]
  MarkPrice,
  /// Trigger against the last contract trade price (`"CONTRACT_PRICE"`).
  #[view(str = "CONTRACT_PRICE")]
  #[cfg_attr(feature = "serde", serde(rename = "CONTRACT_PRICE"))]
  ContractPrice,
}

impl WorkingType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "MARK_PRICE" => Ok(Self::MarkPrice),
      "CONTRACT_PRICE" => Ok(Self::ContractPrice),
      _ => Err(ParseEnumError::new("WorkingType")),
    }
  }
}

closed_str_enum_impls!(WorkingType, ParseEnumError);

/// BBO pegging mode on AsterDEX V3 limit orders (`"COUNTERPARTY_1"` or `"QUEUE_1"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum PegPriceType {
  /// Peg to best opposing side price (`"COUNTERPARTY_1"`).
  #[view(str = "COUNTERPARTY_1")]
  #[cfg_attr(feature = "serde", serde(rename = "COUNTERPARTY_1"))]
  Counterparty1,
  /// Peg to best same-side queue price (`"QUEUE_1"`).
  #[view(str = "QUEUE_1")]
  #[cfg_attr(feature = "serde", serde(rename = "QUEUE_1"))]
  Queue1,
}

impl PegPriceType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "COUNTERPARTY_1" => Ok(Self::Counterparty1),
      "QUEUE_1" => Ok(Self::Queue1),
      _ => Err(ParseEnumError::new("PegPriceType")),
    }
  }
}

closed_str_enum_impls!(PegPriceType, ParseEnumError);

/// Self-trade prevention mode (`"NONE"`, `"EXPIRE_TAKER"`, `"EXPIRE_MAKER"`, or `"EXPIRE_BOTH"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum StpMode {
  /// No self-trade prevention (`"NONE"`).
  #[view(str = "NONE")]
  #[cfg_attr(feature = "serde", serde(rename = "NONE"))]
  None,
  /// Expire the incoming taker order (`"EXPIRE_TAKER"`).
  #[view(str = "EXPIRE_TAKER")]
  #[cfg_attr(feature = "serde", serde(rename = "EXPIRE_TAKER"))]
  ExpireTaker,
  /// Expire the resting maker order (`"EXPIRE_MAKER"`).
  #[view(str = "EXPIRE_MAKER")]
  #[cfg_attr(feature = "serde", serde(rename = "EXPIRE_MAKER"))]
  ExpireMaker,
  /// Expire both taker and maker orders (`"EXPIRE_BOTH"`).
  #[view(str = "EXPIRE_BOTH")]
  #[cfg_attr(feature = "serde", serde(rename = "EXPIRE_BOTH"))]
  ExpireBoth,
}

impl StpMode {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "NONE" => Ok(Self::None),
      "EXPIRE_TAKER" => Ok(Self::ExpireTaker),
      "EXPIRE_MAKER" => Ok(Self::ExpireMaker),
      "EXPIRE_BOTH" => Ok(Self::ExpireBoth),
      _ => Err(ParseEnumError::new("StpMode")),
    }
  }
}

closed_str_enum_impls!(StpMode, ParseEnumError);

/// Quantity denomination unit for Chase orders (`"BASE"` or `"QUOTE"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ChaseQuantityUnit {
  /// Quantity specified in base asset units (`"BASE"`).
  #[view(str = "BASE")]
  #[cfg_attr(feature = "serde", serde(rename = "BASE"))]
  Base,
  /// Quantity specified in quote currency and converted via mark price (`"QUOTE"`).
  #[view(str = "QUOTE")]
  #[cfg_attr(feature = "serde", serde(rename = "QUOTE"))]
  Quote,
}

impl ChaseQuantityUnit {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "BASE" => Ok(Self::Base),
      "QUOTE" => Ok(Self::Quote),
      _ => Err(ParseEnumError::new("ChaseQuantityUnit")),
    }
  }
}

closed_str_enum_impls!(ChaseQuantityUnit, ParseEnumError);

/// Offset calculation mode for Chase order maximum deviation (`"ABSOLUTE"` or `"PERCENTAGE"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ChaseOffsetType {
  /// Fixed tick-aligned price offset (`"ABSOLUTE"`).
  #[view(str = "ABSOLUTE")]
  #[cfg_attr(feature = "serde", serde(rename = "ABSOLUTE"))]
  Absolute,
  /// Relative percentage offset (`"PERCENTAGE"`).
  #[view(str = "PERCENTAGE")]
  #[cfg_attr(feature = "serde", serde(rename = "PERCENTAGE"))]
  Percentage,
}

impl ChaseOffsetType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "ABSOLUTE" => Ok(Self::Absolute),
      "PERCENTAGE" => Ok(Self::Percentage),
      _ => Err(ParseEnumError::new("ChaseOffsetType")),
    }
  }
}

closed_str_enum_impls!(ChaseOffsetType, ParseEnumError);

/// Strategy order composition type (`"OTO"`, `"OCO"`, `"OTOCO"`, or `"CHASE"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum StrategyType {
  /// One-triggers-the-other (`"OTO"`).
  #[view(str = "OTO")]
  #[cfg_attr(feature = "serde", serde(rename = "OTO"))]
  Oto,
  /// One-cancels-the-other (`"OCO"`).
  #[view(str = "OCO")]
  #[cfg_attr(feature = "serde", serde(rename = "OCO"))]
  Oco,
  /// One-triggers-a-one-cancels-the-other bracket (`"OTOCO"`).
  #[view(str = "OTOCO")]
  #[cfg_attr(feature = "serde", serde(rename = "OTOCO"))]
  Otoco,
  /// Dynamic BBO-tracking chase strategy (`"CHASE"`).
  #[view(str = "CHASE")]
  #[cfg_attr(feature = "serde", serde(rename = "CHASE"))]
  Chase,
}

impl StrategyType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "OTO" => Ok(Self::Oto),
      "OCO" => Ok(Self::Oco),
      "OTOCO" => Ok(Self::Otoco),
      "CHASE" => Ok(Self::Chase),
      _ => Err(ParseEnumError::new("StrategyType")),
    }
  }
}

closed_str_enum_impls!(StrategyType, ParseEnumError);

/// Rate-limit bucket interval unit (`"SECOND"`, `"MINUTE"`, or `"DAY"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum RateLimitInterval {
  /// Per-second window (`"SECOND"`).
  #[view(str = "SECOND")]
  #[cfg_attr(feature = "serde", serde(rename = "SECOND"))]
  Second,
  /// Per-minute window (`"MINUTE"`).
  #[view(str = "MINUTE")]
  #[cfg_attr(feature = "serde", serde(rename = "MINUTE"))]
  Minute,
  /// Per-day window (`"DAY"`).
  #[view(str = "DAY")]
  #[cfg_attr(feature = "serde", serde(rename = "DAY"))]
  Day,
}

impl RateLimitInterval {
  /// Returns the fixed [`Duration`] of a single interval unit.
  #[inline]
  pub const fn as_duration(self) -> Duration {
    match self {
      Self::Second => Duration::from_secs(1),
      Self::Minute => Duration::from_secs(60),
      Self::Day => Duration::from_secs(86_400),
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "SECOND" => Ok(Self::Second),
      "MINUTE" => Ok(Self::Minute),
      "DAY" => Ok(Self::Day),
      _ => Err(ParseEnumError::new("RateLimitInterval")),
    }
  }
}

closed_str_enum_impls!(RateLimitInterval, ParseEnumError);

/// Candlestick / kline interval accepted by AsterDEX REST and WebSocket endpoints.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum KlineInterval {
  /// 1-minute bar (`"1m"`).
  #[view(str = "1m")]
  #[cfg_attr(feature = "serde", serde(rename = "1m"))]
  M1,
  /// 3-minute bar (`"3m"`).
  #[view(str = "3m")]
  #[cfg_attr(feature = "serde", serde(rename = "3m"))]
  M3,
  /// 5-minute bar (`"5m"`).
  #[view(str = "5m")]
  #[cfg_attr(feature = "serde", serde(rename = "5m"))]
  M5,
  /// 15-minute bar (`"15m"`).
  #[view(str = "15m")]
  #[cfg_attr(feature = "serde", serde(rename = "15m"))]
  M15,
  /// 30-minute bar (`"30m"`).
  #[view(str = "30m")]
  #[cfg_attr(feature = "serde", serde(rename = "30m"))]
  M30,
  /// 1-hour bar (`"1h"`).
  #[view(str = "1h")]
  #[cfg_attr(feature = "serde", serde(rename = "1h"))]
  H1,
  /// 2-hour bar (`"2h"`).
  #[view(str = "2h")]
  #[cfg_attr(feature = "serde", serde(rename = "2h"))]
  H2,
  /// 4-hour bar (`"4h"`).
  #[view(str = "4h")]
  #[cfg_attr(feature = "serde", serde(rename = "4h"))]
  H4,
  /// 6-hour bar (`"6h"`).
  #[view(str = "6h")]
  #[cfg_attr(feature = "serde", serde(rename = "6h"))]
  H6,
  /// 8-hour bar (`"8h"`).
  #[view(str = "8h")]
  #[cfg_attr(feature = "serde", serde(rename = "8h"))]
  H8,
  /// 12-hour bar (`"12h"`).
  #[view(str = "12h")]
  #[cfg_attr(feature = "serde", serde(rename = "12h"))]
  H12,
  /// 1-day bar (`"1d"`).
  #[view(str = "1d")]
  #[cfg_attr(feature = "serde", serde(rename = "1d"))]
  D1,
  /// 3-day bar (`"3d"`).
  #[view(str = "3d")]
  #[cfg_attr(feature = "serde", serde(rename = "3d"))]
  D3,
  /// 1-week bar (`"1w"`).
  #[view(str = "1w")]
  #[cfg_attr(feature = "serde", serde(rename = "1w"))]
  W1,
  /// 1-month calendar bar (`"1M"`).
  #[view(str = "1M")]
  #[cfg_attr(feature = "serde", serde(rename = "1M"))]
  Mo1,
}

impl KlineInterval {
  /// Returns the fixed [`Duration`] for fixed-width bars, or `None` for calendar month (`"1M"`).
  #[inline]
  pub const fn as_duration(self) -> Option<Duration> {
    match self {
      Self::M1 => Some(Duration::from_secs(60)),
      Self::M3 => Some(Duration::from_secs(3 * 60)),
      Self::M5 => Some(Duration::from_secs(5 * 60)),
      Self::M15 => Some(Duration::from_secs(15 * 60)),
      Self::M30 => Some(Duration::from_secs(30 * 60)),
      Self::H1 => Some(Duration::from_secs(3_600)),
      Self::H2 => Some(Duration::from_secs(2 * 3_600)),
      Self::H4 => Some(Duration::from_secs(4 * 3_600)),
      Self::H6 => Some(Duration::from_secs(6 * 3_600)),
      Self::H8 => Some(Duration::from_secs(8 * 3_600)),
      Self::H12 => Some(Duration::from_secs(12 * 3_600)),
      Self::D1 => Some(Duration::from_secs(86_400)),
      Self::D3 => Some(Duration::from_secs(3 * 86_400)),
      Self::W1 => Some(Duration::from_secs(7 * 86_400)),
      Self::Mo1 => None,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "1m" => Ok(Self::M1),
      "3m" => Ok(Self::M3),
      "5m" => Ok(Self::M5),
      "15m" => Ok(Self::M15),
      "30m" => Ok(Self::M30),
      "1h" => Ok(Self::H1),
      "2h" => Ok(Self::H2),
      "4h" => Ok(Self::H4),
      "6h" => Ok(Self::H6),
      "8h" => Ok(Self::H8),
      "12h" => Ok(Self::H12),
      "1d" => Ok(Self::D1),
      "3d" => Ok(Self::D3),
      "1w" => Ok(Self::W1),
      "1M" => Ok(Self::Mo1),
      _ => Err(ParseEnumError::new("KlineInterval")),
    }
  }
}

closed_str_enum_impls!(KlineInterval, ParseEnumError);

/// Aster Chain account privacy visibility (`"PUBLIC"` or `"PRIVATE"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum AccountPrivacyStatus {
  /// Public on-chain visibility (`"PUBLIC"`).
  #[view(str = "PUBLIC")]
  #[cfg_attr(feature = "serde", serde(rename = "PUBLIC"))]
  Public,
  /// Privacy mode enabled (`"PRIVATE"`).
  #[view(str = "PRIVATE")]
  #[cfg_attr(feature = "serde", serde(rename = "PRIVATE"))]
  Private,
}

impl AccountPrivacyStatus {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "PUBLIC" => Ok(Self::Public),
      "PRIVATE" => Ok(Self::Private),
      _ => Err(ParseEnumError::new("AccountPrivacyStatus")),
    }
  }
}

closed_str_enum_impls!(AccountPrivacyStatus, ParseEnumError);

/// Futures position margin mode (`"ISOLATED"` or `"CROSSED"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum MarginType {
  /// Isolated position margin (`"ISOLATED"`; also accepts lowercase `"isolated"`).
  #[view(str = "ISOLATED")]
  #[cfg_attr(feature = "serde", serde(rename = "ISOLATED", alias = "isolated"))]
  Isolated,
  /// Cross-account shared margin (`"CROSSED"`; also accepts `"cross"` and `"crossed"`).
  #[view(str = "CROSSED")]
  #[cfg_attr(
    feature = "serde",
    serde(rename = "CROSSED", alias = "cross", alias = "crossed")
  )]
  Crossed,
}

impl MarginType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "ISOLATED" | "isolated" => Ok(Self::Isolated),
      "CROSSED" | "cross" | "crossed" => Ok(Self::Crossed),
      _ => Err(ParseEnumError::new("MarginType")),
    }
  }
}

closed_str_enum_impls!(MarginType, ParseEnumError);

/// Direction for internal Futures <-> Spot wallet transfers (`"FUTURE_SPOT"` or `"SPOT_FUTURE"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WalletTransferKind {
  /// Transfer from Futures wallet to Spot wallet (`"FUTURE_SPOT"`).
  #[view(str = "FUTURE_SPOT")]
  #[cfg_attr(feature = "serde", serde(rename = "FUTURE_SPOT"))]
  FutureSpot,
  /// Transfer from Spot wallet to Futures wallet (`"SPOT_FUTURE"`).
  #[view(str = "SPOT_FUTURE")]
  #[cfg_attr(feature = "serde", serde(rename = "SPOT_FUTURE"))]
  SpotFuture,
}

impl WalletTransferKind {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "FUTURE_SPOT" => Ok(Self::FutureSpot),
      "SPOT_FUTURE" => Ok(Self::SpotFuture),
      _ => Err(ParseEnumError::new("WalletTransferKind")),
    }
  }
}

closed_str_enum_impls!(WalletTransferKind, ParseEnumError);

/// Target Aster Chain network discriminator (`"Mainnet"` or `"Testnet"`) signed in main-wallet
/// EIP-712 payloads (`asterChain`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum AsterChainNetwork {
  /// Aster Chain Mainnet (`"Mainnet"`, `chainId = 1666`).
  #[view(str = "Mainnet")]
  #[cfg_attr(feature = "serde", serde(rename = "Mainnet"))]
  Mainnet,
  /// Aster Chain Testnet (`"Testnet"`, `chainId = 714`).
  #[view(str = "Testnet")]
  #[cfg_attr(feature = "serde", serde(rename = "Testnet"))]
  Testnet,
}

impl AsterChainNetwork {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "Mainnet" => Ok(Self::Mainnet),
      "Testnet" => Ok(Self::Testnet),
      _ => Err(ParseEnumError::new("AsterChainNetwork")),
    }
  }
}

closed_str_enum_impls!(AsterChainNetwork, ParseEnumError);

/// Requested response verbosity on order placement (`"ACK"`, `"RESULT"`, or `"FULL"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum NewOrderRespType {
  /// Minimal acknowledgement (`"ACK"`).
  #[view(str = "ACK")]
  #[cfg_attr(feature = "serde", serde(rename = "ACK"))]
  Ack,
  /// Execution summary (`"RESULT"`).
  #[view(str = "RESULT")]
  #[cfg_attr(feature = "serde", serde(rename = "RESULT"))]
  Result,
  /// Full fill breakdown (`"FULL"`, Spot V3).
  #[view(str = "FULL")]
  #[cfg_attr(feature = "serde", serde(rename = "FULL"))]
  Full,
}

impl NewOrderRespType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "ACK" => Ok(Self::Ack),
      "RESULT" => Ok(Self::Result),
      "FULL" => Ok(Self::Full),
      _ => Err(ParseEnumError::new("NewOrderRespType")),
    }
  }
}

closed_str_enum_impls!(NewOrderRespType, ParseEnumError);

/// WebSocket live subscription control RPC method.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WsControlMethod {
  /// Subscribe to one or more stream names (`"SUBSCRIBE"`).
  #[view(str = "SUBSCRIBE")]
  #[cfg_attr(feature = "serde", serde(rename = "SUBSCRIBE"))]
  Subscribe,
  /// Unsubscribe from one or more stream names (`"UNSUBSCRIBE"`).
  #[view(str = "UNSUBSCRIBE")]
  #[cfg_attr(feature = "serde", serde(rename = "UNSUBSCRIBE"))]
  Unsubscribe,
  /// List active stream subscriptions (`"LIST_SUBSCRIPTIONS"`).
  #[view(str = "LIST_SUBSCRIPTIONS")]
  #[cfg_attr(feature = "serde", serde(rename = "LIST_SUBSCRIPTIONS"))]
  ListSubscriptions,
  /// Update a connection property such as `combined` (`"SET_PROPERTY"`).
  #[view(str = "SET_PROPERTY")]
  #[cfg_attr(feature = "serde", serde(rename = "SET_PROPERTY"))]
  SetProperty,
  /// Query a connection property such as `combined` (`"GET_PROPERTY"`).
  #[view(str = "GET_PROPERTY")]
  #[cfg_attr(feature = "serde", serde(rename = "GET_PROPERTY"))]
  GetProperty,
}

impl WsControlMethod {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "SUBSCRIBE" => Ok(Self::Subscribe),
      "UNSUBSCRIBE" => Ok(Self::Unsubscribe),
      "LIST_SUBSCRIPTIONS" => Ok(Self::ListSubscriptions),
      "SET_PROPERTY" => Ok(Self::SetProperty),
      "GET_PROPERTY" => Ok(Self::GetProperty),
      _ => Err(ParseEnumError::new("WsControlMethod")),
    }
  }
}

closed_str_enum_impls!(WsControlMethod, ParseEnumError);

/// Futures contract classification (`contractType` on `GET /fapi/v3/exchangeInfo`).
///
/// Live mainnet captures observed five active symbols (`MBLUSDT`, `AFEEUSDT`, `PHAROSUSDT`,
/// `SKHXUSDT`, `SMSNUSDT`) emitting `"contractType": ""`, which maps explicitly to
/// [`ContractType::Unspecified`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum ContractType {
  /// Empty wire string `""` observed on several live AsterDEX symbols.
  Unspecified,
  /// Perpetual futures contract (`"PERPETUAL"`).
  Perpetual,
  /// Current-month delivery contract (`"CURRENT_MONTH"`).
  CurrentMonth,
  /// Next-month delivery contract (`"NEXT_MONTH"`).
  NextMonth,
  /// Current-quarter delivery contract (`"CURRENT_QUARTER"`).
  CurrentQuarter,
  /// Next-quarter delivery contract (`"NEXT_QUARTER"`).
  NextQuarter,
  /// Perpetual transitioning into delivery (`"PERPETUAL_DELIVERING"`).
  PerpetualDelivering,
  /// TradFi perpetual contract (`"TRADFI_PERPETUAL"`).
  TradfiPerpetual,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl ContractType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Unspecified => "",
      Self::Perpetual => "PERPETUAL",
      Self::CurrentMonth => "CURRENT_MONTH",
      Self::NextMonth => "NEXT_MONTH",
      Self::CurrentQuarter => "CURRENT_QUARTER",
      Self::NextQuarter => "NEXT_QUARTER",
      Self::PerpetualDelivering => "PERPETUAL_DELIVERING",
      Self::TradfiPerpetual => "TRADFI_PERPETUAL",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "" => Some(Self::Unspecified),
      "PERPETUAL" => Some(Self::Perpetual),
      "CURRENT_MONTH" => Some(Self::CurrentMonth),
      "NEXT_MONTH" => Some(Self::NextMonth),
      "CURRENT_QUARTER" => Some(Self::CurrentQuarter),
      "NEXT_QUARTER" => Some(Self::NextQuarter),
      "PERPETUAL_DELIVERING" => Some(Self::PerpetualDelivering),
      "TRADFI_PERPETUAL" => Some(Self::TradfiPerpetual),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(ContractType, "a contract type string");

/// Symbol trading lifecycle status (`status` in `exchangeInfo`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum SymbolStatus {
  /// Listed ahead of trading launch (`"PENDING_TRADING"`).
  PendingTrading,
  /// Active for trading (`"TRADING"`).
  Trading,
  /// Approaching delivery (`"PRE_DELIVERING"`).
  PreDelivering,
  /// Currently delivering (`"DELIVERING"`).
  Delivering,
  /// Delivery finished (`"DELIVERED"`).
  Delivered,
  /// Approaching settlement (`"PRE_SETTLE"`).
  PreSettle,
  /// Currently settling (`"SETTLING"`).
  Settling,
  /// Closed / delisted (`"CLOSE"`).
  Close,
  /// Trading temporarily halted (`"BREAK"`).
  Break,
  /// Trading halted (`"HALT"`).
  Halt,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl SymbolStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::PendingTrading => "PENDING_TRADING",
      Self::Trading => "TRADING",
      Self::PreDelivering => "PRE_DELIVERING",
      Self::Delivering => "DELIVERING",
      Self::Delivered => "DELIVERED",
      Self::PreSettle => "PRE_SETTLE",
      Self::Settling => "SETTLING",
      Self::Close => "CLOSE",
      Self::Break => "BREAK",
      Self::Halt => "HALT",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "PENDING_TRADING" => Some(Self::PendingTrading),
      "TRADING" => Some(Self::Trading),
      "PRE_DELIVERING" => Some(Self::PreDelivering),
      "DELIVERING" => Some(Self::Delivering),
      "DELIVERED" => Some(Self::Delivered),
      "PRE_SETTLE" => Some(Self::PreSettle),
      "SETTLING" => Some(Self::Settling),
      "CLOSE" => Some(Self::Close),
      "BREAK" => Some(Self::Break),
      "HALT" => Some(Self::Halt),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(SymbolStatus, "a symbol status string");

/// Order execution type across Futures V3 and Spot V3.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderType {
  /// Limit order (`"LIMIT"`).
  Limit,
  /// Market order (`"MARKET"`).
  Market,
  /// Stop-limit order (`"STOP"`).
  Stop,
  /// Stop-market order (`"STOP_MARKET"`).
  StopMarket,
  /// Take-profit limit order (`"TAKE_PROFIT"`).
  TakeProfit,
  /// Take-profit market order (`"TAKE_PROFIT_MARKET"`).
  TakeProfitMarket,
  /// Trailing stop-market order (`"TRAILING_STOP_MARKET"`).
  TrailingStopMarket,
  /// Post-only limit maker order (`"LIMIT_MAKER"`, Spot V3).
  LimitMaker,
  /// Forced liquidation order (`"LIQUIDATION"`).
  Liquidation,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OrderType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Limit => "LIMIT",
      Self::Market => "MARKET",
      Self::Stop => "STOP",
      Self::StopMarket => "STOP_MARKET",
      Self::TakeProfit => "TAKE_PROFIT",
      Self::TakeProfitMarket => "TAKE_PROFIT_MARKET",
      Self::TrailingStopMarket => "TRAILING_STOP_MARKET",
      Self::LimitMaker => "LIMIT_MAKER",
      Self::Liquidation => "LIQUIDATION",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "LIMIT" => Some(Self::Limit),
      "MARKET" => Some(Self::Market),
      "STOP" => Some(Self::Stop),
      "STOP_MARKET" => Some(Self::StopMarket),
      "TAKE_PROFIT" => Some(Self::TakeProfit),
      "TAKE_PROFIT_MARKET" => Some(Self::TakeProfitMarket),
      "TRAILING_STOP_MARKET" => Some(Self::TrailingStopMarket),
      "LIMIT_MAKER" => Some(Self::LimitMaker),
      "LIQUIDATION" => Some(Self::Liquidation),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OrderType, "an order type string");

/// Order time-in-force policy (explicitly includes AsterDEX's live `"HIDDEN"` mode).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum TimeInForce {
  /// Good-til-canceled (`"GTC"`).
  Gtc,
  /// Immediate-or-cancel (`"IOC"`).
  Ioc,
  /// Fill-or-kill (`"FOK"`).
  Fok,
  /// Good-til-crossing / post-only (`"GTX"`).
  Gtx,
  /// Hidden resting order (`"HIDDEN"`, AsterDEX-specific live TIF).
  Hidden,
  /// Good-til-date (`"GTD"`).
  Gtd,
  /// Retail price improvement (`"RPI"`).
  Rpi,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TimeInForce {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Gtc => "GTC",
      Self::Ioc => "IOC",
      Self::Fok => "FOK",
      Self::Gtx => "GTX",
      Self::Hidden => "HIDDEN",
      Self::Gtd => "GTD",
      Self::Rpi => "RPI",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "GTC" => Some(Self::Gtc),
      "IOC" => Some(Self::Ioc),
      "FOK" => Some(Self::Fok),
      "GTX" => Some(Self::Gtx),
      "HIDDEN" => Some(Self::Hidden),
      "GTD" => Some(Self::Gtd),
      "RPI" => Some(Self::Rpi),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(TimeInForce, "a time-in-force string");

/// Order lifecycle status across Futures V3, Spot V3, Chase orders, and WebSocket pushes.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderStatus {
  /// Accepted and resting on the book (`"NEW"`).
  New,
  /// Partially filled with remaining open quantity (`"PARTIALLY_FILLED"`).
  PartiallyFilled,
  /// Completely filled (`"FILLED"`).
  Filled,
  /// Canceled by user or risk engine (`"CANCELED"`).
  Canceled,
  /// Rejected by matching engine (`"REJECTED"`).
  Rejected,
  /// Expired due to TIF or trigger condition (`"EXPIRED"`).
  Expired,
  /// Expired by self-trade prevention (`"EXPIRED_IN_MATCH"`).
  ExpiredInMatch,
  /// Chase order canceled because market exceeded `maxChaseOffset` (`"OFFSET_CANCELLED"`).
  OffsetCancelled,
  /// Cancellation in flight (`"PENDING_CANCEL"`).
  PendingCancel,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OrderStatus {
  /// Returns `true` if the order has reached a terminal state.
  #[inline]
  pub const fn is_terminal(&self) -> bool {
    matches!(
      self,
      Self::Filled
        | Self::Canceled
        | Self::Rejected
        | Self::Expired
        | Self::ExpiredInMatch
        | Self::OffsetCancelled
    )
  }

  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::New => "NEW",
      Self::PartiallyFilled => "PARTIALLY_FILLED",
      Self::Filled => "FILLED",
      Self::Canceled => "CANCELED",
      Self::Rejected => "REJECTED",
      Self::Expired => "EXPIRED",
      Self::ExpiredInMatch => "EXPIRED_IN_MATCH",
      Self::OffsetCancelled => "OFFSET_CANCELLED",
      Self::PendingCancel => "PENDING_CANCEL",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "NEW" => Some(Self::New),
      "PARTIALLY_FILLED" => Some(Self::PartiallyFilled),
      "FILLED" => Some(Self::Filled),
      "CANCELED" => Some(Self::Canceled),
      "REJECTED" => Some(Self::Rejected),
      "EXPIRED" => Some(Self::Expired),
      "EXPIRED_IN_MATCH" => Some(Self::ExpiredInMatch),
      "OFFSET_CANCELLED" => Some(Self::OffsetCancelled),
      "PENDING_CANCEL" => Some(Self::PendingCancel),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OrderStatus, "an order status string");

/// Rate-limit category advertised in `exchangeInfo.rateLimits`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum RateLimitType {
  /// IP-scoped HTTP weight budget (`"REQUEST_WEIGHT"`).
  RequestWeight,
  /// Account-scoped order placement rate limit (`"ORDERS"`).
  Orders,
  /// Raw request count limit (`"RAW_REQUESTS"`).
  RawRequests,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl RateLimitType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::RequestWeight => "REQUEST_WEIGHT",
      Self::Orders => "ORDERS",
      Self::RawRequests => "RAW_REQUESTS",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "REQUEST_WEIGHT" => Some(Self::RequestWeight),
      "ORDERS" => Some(Self::Orders),
      "RAW_REQUESTS" => Some(Self::RawRequests),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(RateLimitType, "a rate limit type string");

/// Ledger income / cashflow event type (`GET /fapi/v3/income` and `/fapi/v3/incomePage`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum IncomeType {
  /// Wallet transfer (`"TRANSFER"`).
  Transfer,
  /// Welcome bonus (`"WELCOME_BONUS"`).
  WelcomeBonus,
  /// Realized profit and loss (`"REALIZED_PNL"`).
  RealizedPnl,
  /// Perpetual funding fee payment (`"FUNDING_FEE"`).
  FundingFee,
  /// Trading fee commission (`"COMMISSION"`).
  Commission,
  /// Insurance fund clearance (`"INSURANCE_CLEAR"`).
  InsuranceClear,
  /// Referral kickback (`"REFERRAL_KICKBACK"`).
  ReferralKickback,
  /// Commission rebate (`"COMMISSION_REBATE"`).
  CommissionRebate,
  /// API rebate (`"API_REBATE"`).
  ApiRebate,
  /// Contest reward (`"CONTEST_REWARD"`).
  ContestReward,
  /// Cross-collateral transfer (`"CROSS_COLLATERAL_TRANSFER"`).
  CrossCollateralTransfer,
  /// Internal transfer (`"INTERNAL_TRANSFER"`).
  InternalTransfer,
  /// Auto-exchange conversion (`"AUTO_EXCHANGE"`).
  AutoExchange,
  /// Delivery settlement (`"DELIVERED_SETTLEMENT"`).
  DeliveredSettlement,
  /// Coin swap deposit (`"COIN_SWAP_DEPOSIT"`).
  CoinSwapDeposit,
  /// Coin swap withdrawal (`"COIN_SWAP_WITHDRAW"`).
  CoinSwapWithdraw,
  /// Position limit increase fee (`"POSITION_LIMIT_INCREASE_FEE"`).
  PositionLimitIncreaseFee,
  /// Aster Code builder fee (`"BUILDER_FEE"`).
  BuilderFee,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl IncomeType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Transfer => "TRANSFER",
      Self::WelcomeBonus => "WELCOME_BONUS",
      Self::RealizedPnl => "REALIZED_PNL",
      Self::FundingFee => "FUNDING_FEE",
      Self::Commission => "COMMISSION",
      Self::InsuranceClear => "INSURANCE_CLEAR",
      Self::ReferralKickback => "REFERRAL_KICKBACK",
      Self::CommissionRebate => "COMMISSION_REBATE",
      Self::ApiRebate => "API_REBATE",
      Self::ContestReward => "CONTEST_REWARD",
      Self::CrossCollateralTransfer => "CROSS_COLLATERAL_TRANSFER",
      Self::InternalTransfer => "INTERNAL_TRANSFER",
      Self::AutoExchange => "AUTO_EXCHANGE",
      Self::DeliveredSettlement => "DELIVERED_SETTLEMENT",
      Self::CoinSwapDeposit => "COIN_SWAP_DEPOSIT",
      Self::CoinSwapWithdraw => "COIN_SWAP_WITHDRAW",
      Self::PositionLimitIncreaseFee => "POSITION_LIMIT_INCREASE_FEE",
      Self::BuilderFee => "BUILDER_FEE",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "TRANSFER" => Some(Self::Transfer),
      "WELCOME_BONUS" => Some(Self::WelcomeBonus),
      "REALIZED_PNL" => Some(Self::RealizedPnl),
      "FUNDING_FEE" => Some(Self::FundingFee),
      "COMMISSION" => Some(Self::Commission),
      "INSURANCE_CLEAR" => Some(Self::InsuranceClear),
      "REFERRAL_KICKBACK" => Some(Self::ReferralKickback),
      "COMMISSION_REBATE" => Some(Self::CommissionRebate),
      "API_REBATE" => Some(Self::ApiRebate),
      "CONTEST_REWARD" => Some(Self::ContestReward),
      "CROSS_COLLATERAL_TRANSFER" => Some(Self::CrossCollateralTransfer),
      "INTERNAL_TRANSFER" => Some(Self::InternalTransfer),
      "AUTO_EXCHANGE" => Some(Self::AutoExchange),
      "DELIVERED_SETTLEMENT" => Some(Self::DeliveredSettlement),
      "COIN_SWAP_DEPOSIT" => Some(Self::CoinSwapDeposit),
      "COIN_SWAP_WITHDRAW" => Some(Self::CoinSwapWithdraw),
      "POSITION_LIMIT_INCREASE_FEE" => Some(Self::PositionLimitIncreaseFee),
      "BUILDER_FEE" => Some(Self::BuilderFee),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(IncomeType, "an income type string");

/// Aster Chain L1 batch-transfer settlement status (`GET /aster-chain/v3/batch-transfer/history`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(from = "Utf8Bytes", into = "Utf8Bytes"))]
#[non_exhaustive]
pub enum BatchTransferStatus {
  /// Queued for L1 submission (`"I"`).
  Pending,
  /// In-flight on Aster Chain (`"P"`).
  Processing,
  /// All transfer legs confirmed (`"S"`).
  Success,
  /// Subset of transfer legs succeeded (`"M"`).
  PartialSuccess,
  /// Transfer batch failed (`"F"`).
  Failed,
  /// Unrecognized wire value.
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl BatchTransferStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Pending => "I",
      Self::Processing => "P",
      Self::Success => "S",
      Self::PartialSuccess => "M",
      Self::Failed => "F",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "I" => Some(Self::Pending),
      "P" => Some(Self::Processing),
      "S" => Some(Self::Success),
      "M" => Some(Self::PartialSuccess),
      "F" => Some(Self::Failed),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<Utf8Bytes> for BatchTransferStatus {
  fn from(value: Utf8Bytes) -> Self {
    Self::from_known_str(value.as_str()).unwrap_or(Self::Other(value))
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<&str> for BatchTransferStatus {
  fn from(value: &str) -> Self {
    Self::from_known_str(value).unwrap_or_else(|| Self::Other(Utf8Bytes::copy_from_str(value)))
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<std::string::String> for BatchTransferStatus {
  fn from(value: std::string::String) -> Self {
    Self::from(crate::utf8_from_string(value))
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<BatchTransferStatus> for Utf8Bytes {
  fn from(value: BatchTransferStatus) -> Self {
    match value {
      BatchTransferStatus::Other(value) => value,
      known => Utf8Bytes::copy_from_str(known.as_str()),
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl core::fmt::Display for BatchTransferStatus {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl AsRef<str> for BatchTransferStatus {
  fn as_ref(&self) -> &str {
    self.as_str()
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl core::str::FromStr for BatchTransferStatus {
  type Err = core::convert::Infallible;
  fn from_str(s: &str) -> Result<Self, Self::Err> {
    Ok(Self::from(s))
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl PartialEq<str> for BatchTransferStatus {
  fn eq(&self, other: &str) -> bool {
    self.as_str() == other
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl PartialEq<&str> for BatchTransferStatus {
  fn eq(&self, other: &&str) -> bool {
    self.as_str() == *other
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl PartialEq<BatchTransferStatus> for str {
  fn eq(&self, other: &BatchTransferStatus) -> bool {
    self == other.as_str()
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl PartialEq<BatchTransferStatus> for &str {
  fn eq(&self, other: &BatchTransferStatus) -> bool {
    *self == other.as_str()
  }
}

/// Execution report event type (`x` field inside WebSocket `ORDER_TRADE_UPDATE`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum ExecutionType {
  /// Order accepted onto book (`"NEW"`).
  New,
  /// Order canceled (`"CANCELED"`).
  Canceled,
  /// Liquidation or ADL execution (`"CALCULATED"`).
  Calculated,
  /// Order expired (`"EXPIRED"`).
  Expired,
  /// Order matched in a trade (`"TRADE"`).
  Trade,
  /// Order amended in place (`"AMENDMENT"`).
  Amendment,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl ExecutionType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::New => "NEW",
      Self::Canceled => "CANCELED",
      Self::Calculated => "CALCULATED",
      Self::Expired => "EXPIRED",
      Self::Trade => "TRADE",
      Self::Amendment => "AMENDMENT",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "NEW" => Some(Self::New),
      "CANCELED" => Some(Self::Canceled),
      "CALCULATED" => Some(Self::Calculated),
      "EXPIRED" => Some(Self::Expired),
      "TRADE" => Some(Self::Trade),
      "AMENDMENT" => Some(Self::Amendment),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(ExecutionType, "an execution type string");

/// Trigger reason (`a.m` field inside WebSocket `ACCOUNT_UPDATE`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum AccountUpdateReason {
  /// Balance deposit (`"DEPOSIT"`).
  Deposit,
  /// Balance withdrawal (`"WITHDRAW"`).
  Withdraw,
  /// Order fill or margin change (`"ORDER"`).
  Order,
  /// Perpetual funding fee settlement (`"FUNDING_FEE"`).
  FundingFee,
  /// Rejected withdrawal rollback (`"WITHDRAW_REJECT"`).
  WithdrawReject,
  /// Manual or system balance adjustment (`"ADJUSTMENT"`).
  Adjustment,
  /// Insurance clearance (`"INSURANCE_CLEAR"`).
  InsuranceClear,
  /// Administrative deposit (`"ADMIN_DEPOSIT"`).
  AdminDeposit,
  /// Administrative withdrawal (`"ADMIN_WITHDRAW"`).
  AdminWithdraw,
  /// Isolated margin transfer (`"MARGIN_TRANSFER"`).
  MarginTransfer,
  /// Margin mode change (`"MARGIN_TYPE_CHANGE"`).
  MarginTypeChange,
  /// Internal asset transfer (`"ASSET_TRANSFER"`).
  AssetTransfer,
  /// Auto-exchange conversion (`"AUTO_EXCHANGE"`).
  AutoExchange,
  /// Coin swap deposit (`"COIN_SWAP_DEPOSIT"`).
  CoinSwapDeposit,
  /// Coin swap withdrawal (`"COIN_SWAP_WITHDRAW"`).
  CoinSwapWithdraw,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl AccountUpdateReason {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Deposit => "DEPOSIT",
      Self::Withdraw => "WITHDRAW",
      Self::Order => "ORDER",
      Self::FundingFee => "FUNDING_FEE",
      Self::WithdrawReject => "WITHDRAW_REJECT",
      Self::Adjustment => "ADJUSTMENT",
      Self::InsuranceClear => "INSURANCE_CLEAR",
      Self::AdminDeposit => "ADMIN_DEPOSIT",
      Self::AdminWithdraw => "ADMIN_WITHDRAW",
      Self::MarginTransfer => "MARGIN_TRANSFER",
      Self::MarginTypeChange => "MARGIN_TYPE_CHANGE",
      Self::AssetTransfer => "ASSET_TRANSFER",
      Self::AutoExchange => "AUTO_EXCHANGE",
      Self::CoinSwapDeposit => "COIN_SWAP_DEPOSIT",
      Self::CoinSwapWithdraw => "COIN_SWAP_WITHDRAW",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "DEPOSIT" => Some(Self::Deposit),
      "WITHDRAW" => Some(Self::Withdraw),
      "ORDER" => Some(Self::Order),
      "FUNDING_FEE" => Some(Self::FundingFee),
      "WITHDRAW_REJECT" => Some(Self::WithdrawReject),
      "ADJUSTMENT" => Some(Self::Adjustment),
      "INSURANCE_CLEAR" => Some(Self::InsuranceClear),
      "ADMIN_DEPOSIT" => Some(Self::AdminDeposit),
      "ADMIN_WITHDRAW" => Some(Self::AdminWithdraw),
      "MARGIN_TRANSFER" => Some(Self::MarginTransfer),
      "MARGIN_TYPE_CHANGE" => Some(Self::MarginTypeChange),
      "ASSET_TRANSFER" => Some(Self::AssetTransfer),
      "AUTO_EXCHANGE" => Some(Self::AutoExchange),
      "COIN_SWAP_DEPOSIT" => Some(Self::CoinSwapDeposit),
      "COIN_SWAP_WITHDRAW" => Some(Self::CoinSwapWithdraw),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(AccountUpdateReason, "an account update reason string");
