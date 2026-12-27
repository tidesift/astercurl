//! Private WebSocket user data stream event models (`listenKeyExpired`, `MARGIN_CALL`,
//! `ACCOUNT_UPDATE`, `ORDER_TRADE_UPDATE`, `ACCOUNT_CONFIG_UPDATE`, `TRADE_PRO`,
//! `PUBLIC_ANNOUNCEMENT`, `DIRECT_ANNOUNCEMENT`).

use std::boxed::Box;

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{
    AccountUpdateReason, ExecutionType, MarginType, OrderSide, OrderStatus, OrderType,
    PegPriceType, PositionSide, StpMode, TimeInForce, WorkingType,
  },
  ids::{Asset, ClientOrderId, ListenKey, OrderId, Symbol, TimestampMs, TradeId},
};

/// Listen key expiry notification (`"e": "listenKeyExpired"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsListenKeyExpired {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Optional expired listen key echoed by the server.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "listenKey", default, skip_serializing_if = "Option::is_none")
  )]
  listen_key: Option<ListenKey>,
}

/// At-risk position entry inside [`WsMarginCall`] (`p`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsMarginCallPosition {
  /// Futures symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Position side (`ps`).
  #[cfg_attr(feature = "serde", serde(rename = "ps"))]
  position_side: PositionSide,
  /// Signed position quantity (`pa`).
  #[cfg_attr(feature = "serde", serde(rename = "pa"))]
  position_amt: Decimal,
  /// Margin mode (`mt`).
  #[cfg_attr(feature = "serde", serde(rename = "mt"))]
  margin_type: MarginType,
  /// Isolated wallet balance (`iw`, `"0"` for cross).
  #[cfg_attr(feature = "serde", serde(rename = "iw"))]
  isolated_wallet: Decimal,
  /// Current mark price (`mp`).
  #[cfg_attr(feature = "serde", serde(rename = "mp"))]
  mark_price: Decimal,
  /// Unrealized PnL (`up`).
  #[cfg_attr(feature = "serde", serde(rename = "up"))]
  unrealized_pnl: Decimal,
  /// Maintenance margin required (`mm`).
  #[cfg_attr(feature = "serde", serde(rename = "mm"))]
  maint_margin_required: Decimal,
}

/// Margin call warning event (`"e": "MARGIN_CALL"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsMarginCall {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Cross-wallet balance (present only for cross-margin calls, `cw`).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "cw",
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  cross_wallet_balance: Option<Decimal>,
  /// Positions subject to margin call (`p`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  positions: ThinVec<WsMarginCallPosition>,
}

/// Balance delta inside [`WsAccountUpdateData`] (`B`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsBalanceUpdate {
  /// Asset ticker (`a`).
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  asset: Asset,
  /// Updated wallet balance (`wb`).
  #[cfg_attr(feature = "serde", serde(rename = "wb"))]
  wallet_balance: Decimal,
  /// Cross-wallet balance (`cw`).
  #[cfg_attr(feature = "serde", serde(rename = "cw"))]
  cross_wallet_balance: Decimal,
  /// Balance change excluding PnL and commission (`bc`).
  #[cfg_attr(feature = "serde", serde(rename = "bc"))]
  balance_change: Decimal,
}

/// Position delta inside [`WsAccountUpdateData`] (`P`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsPositionUpdate {
  /// Futures symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Signed position quantity (`pa`).
  #[cfg_attr(feature = "serde", serde(rename = "pa"))]
  position_amt: Decimal,
  /// Average entry price (`ep`).
  #[cfg_attr(feature = "serde", serde(rename = "ep"))]
  entry_price: Decimal,
  /// Optional break-even price (`bep`).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "bep",
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  break_even_price: Option<Decimal>,
  /// Pre-fee accumulated realized PnL (`cr`).
  #[cfg_attr(feature = "serde", serde(rename = "cr"))]
  accumulated_realized: Decimal,
  /// Unrealized PnL (`up`).
  #[cfg_attr(feature = "serde", serde(rename = "up"))]
  unrealized_pnl: Decimal,
  /// Margin mode (`mt`, `"isolated"` or `"cross"`).
  #[cfg_attr(feature = "serde", serde(rename = "mt"))]
  margin_type: MarginType,
  /// Isolated wallet balance (`iw`).
  #[cfg_attr(feature = "serde", serde(rename = "iw"))]
  isolated_wallet: Decimal,
  /// Position side (`ps`).
  #[cfg_attr(feature = "serde", serde(rename = "ps"))]
  position_side: PositionSide,
}

/// Nested payload inside [`WsAccountUpdate`] (`a`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountUpdateData {
  /// Event trigger reason (`m`).
  #[cfg_attr(feature = "serde", serde(rename = "m"))]
  reason: AccountUpdateReason,
  /// Updated balances (`B`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(rename = "B", default, with = "crate::utils::serde::thin_vec_or_null")
  )]
  balances: ThinVec<WsBalanceUpdate>,
  /// Updated positions (`P`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(rename = "P", default, with = "crate::utils::serde::thin_vec_or_null")
  )]
  positions: ThinVec<WsPositionUpdate>,
}

/// Balance and position update push (`"e": "ACCOUNT_UPDATE"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountUpdate {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Transaction timestamp in Unix milliseconds (`T`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  transaction_time: TimestampMs,
  /// Account update payload (`a`).
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  update: WsAccountUpdateData,
}

/// Order and execution fill details inside [`WsOrderTradeUpdate`] (`o`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsOrderUpdateData {
  /// Trading symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Client order identifier (`c`).
  #[cfg_attr(feature = "serde", serde(rename = "c"))]
  client_order_id: ClientOrderId,
  /// Order direction (`S`).
  #[cfg_attr(feature = "serde", serde(rename = "S"))]
  side: OrderSide,
  /// Order type (`o`).
  #[cfg_attr(feature = "serde", serde(rename = "o"))]
  order_type: OrderType,
  /// Time-in-force policy (`f`).
  #[cfg_attr(feature = "serde", serde(rename = "f"))]
  time_in_force: TimeInForce,
  /// Original quantity (`q`).
  #[cfg_attr(feature = "serde", serde(rename = "q"))]
  orig_qty: Decimal,
  /// Original limit price (`p`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  orig_price: Decimal,
  /// Average fill price (`ap`).
  #[cfg_attr(feature = "serde", serde(rename = "ap"))]
  avg_price: Decimal,
  /// Stop trigger price (`sp`).
  #[cfg_attr(feature = "serde", serde(rename = "sp"))]
  stop_price: Decimal,
  /// Execution event type (`x`).
  #[cfg_attr(feature = "serde", serde(rename = "x"))]
  execution_type: ExecutionType,
  /// Current order status (`X`).
  #[cfg_attr(feature = "serde", serde(rename = "X"))]
  order_status: OrderStatus,
  /// Exchange order identifier (`i`).
  #[cfg_attr(feature = "serde", serde(rename = "i"))]
  order_id: OrderId,
  /// Last filled quantity (`l`).
  #[cfg_attr(feature = "serde", serde(rename = "l"))]
  last_filled_qty: Decimal,
  /// Cumulative filled quantity (`z`).
  #[cfg_attr(feature = "serde", serde(rename = "z"))]
  accumulated_filled_qty: Decimal,
  /// Last filled price (`L`).
  #[cfg_attr(feature = "serde", serde(rename = "L"))]
  last_filled_price: Decimal,
  /// Commission asset (`N`, optional when no fill occurred).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "N",
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  commission_asset: Option<Asset>,
  /// Commission amount (`n`, optional when no fill occurred).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "n",
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  commission: Option<Decimal>,
  /// Order trade timestamp in Unix milliseconds (`T`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  trade_time: TimestampMs,
  /// Trade identifier (`t`, `0` if not a fill).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  trade_id: TradeId,
  /// Bids notional or builder attribution string (`b`; `""` normalizes to `None`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "b",
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  bids_notional_or_builder: Option<Utf8Bytes>,
  /// Asks notional (`a`).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "a",
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  asks_notional: Option<Decimal>,
  /// `true` if this fill was the resting maker side (`m`).
  #[cfg_attr(feature = "serde", serde(rename = "m"))]
  is_maker: bool,
  /// `true` if order is reduce-only (`R`).
  #[cfg_attr(feature = "serde", serde(rename = "R"))]
  is_reduce_only: bool,
  /// Trigger price reference type (`wt`).
  #[cfg_attr(feature = "serde", serde(rename = "wt"))]
  working_type: WorkingType,
  /// Original order type (`ot`).
  #[cfg_attr(feature = "serde", serde(rename = "ot"))]
  orig_order_type: OrderType,
  /// Position side (`ps`).
  #[cfg_attr(feature = "serde", serde(rename = "ps"))]
  position_side: PositionSide,
  /// `true` if close-all conditional order (`cp`).
  #[cfg_attr(feature = "serde", serde(rename = "cp", default))]
  is_close_all: bool,
  /// Optional trailing stop activation price (`AP`).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "AP",
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  activation_price: Option<Decimal>,
  /// Optional trailing stop callback rate (`cr`).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "cr",
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  callback_rate: Option<Decimal>,
  /// Optional conditional trigger price protection flag (`pP`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "pP", default, skip_serializing_if = "Option::is_none")
  )]
  price_protect: Option<bool>,
  /// Realized profit of this fill (`rp`).
  #[cfg_attr(feature = "serde", serde(rename = "rp"))]
  realized_profit: Decimal,
  /// Optional self-trade prevention mode (`V`; `""` normalizes to `None`).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "V",
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  stp_mode: Option<StpMode>,
  /// Optional BBO peg / price-match mode (`pm`; `""` normalizes to `None`).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "pm",
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  price_match: Option<PegPriceType>,
  /// Optional good-til-date expiry timestamp (`gtd`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "gtd", default, skip_serializing_if = "Option::is_none")
  )]
  good_till_date: Option<TimestampMs>,
  /// Optional Aster Code builder fee paid on this fill (`bf`).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "bf",
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  builder_fee: Option<Decimal>,
}

/// Order lifecycle and fill update push (`"e": "ORDER_TRADE_UPDATE"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsOrderTradeUpdate {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Transaction timestamp in Unix milliseconds (`T`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  transaction_time: TimestampMs,
  /// Nested order and execution update payload (`o`).
  #[cfg_attr(feature = "serde", serde(rename = "o"))]
  order: WsOrderUpdateData,
}

/// Per-symbol leverage update inside [`WsAccountConfigUpdate`] (`ac`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountLeverageConfig {
  /// Futures symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Updated leverage multiplier (`l`).
  #[cfg_attr(feature = "serde", serde(rename = "l"))]
  leverage: u32,
}

/// Multi-assets margin mode update inside [`WsAccountConfigUpdate`] (`ai`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountMultiAssetConfig {
  /// `true` when multi-assets margin mode is enabled (`j`).
  #[cfg_attr(feature = "serde", serde(rename = "j"))]
  multi_assets_margin: bool,
}

/// Account leverage or multi-assets configuration change push (`"e": "ACCOUNT_CONFIG_UPDATE"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountConfigUpdate {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Transaction timestamp in Unix milliseconds (`T`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  transaction_time: TimestampMs,
  /// Leverage change payload (`ac`), present on leverage updates.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "ac", default, skip_serializing_if = "Option::is_none")
  )]
  leverage_config: Option<WsAccountLeverageConfig>,
  /// Multi-assets mode change payload (`ai`), present on multi-assets toggles.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "ai", default, skip_serializing_if = "Option::is_none")
  )]
  account_info: Option<WsAccountMultiAssetConfig>,
}

/// Low-latency trade execution push (`"e": "TRADE_PRO"` or `"tradepro"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsTradePro {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Optional transaction timestamp in Unix milliseconds (`T`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "T", default, skip_serializing_if = "Option::is_none")
  )]
  transaction_time: Option<TimestampMs>,
  /// Trading symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Trade fill identifier (`t`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  trade_id: TradeId,
  /// Optional order identifier (`i`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "i", default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Fill execution price (`p`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  price: Decimal,
  /// Fill quantity (`q`).
  #[cfg_attr(feature = "serde", serde(rename = "q"))]
  quantity: Decimal,
  /// Optional order direction (`S`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "S", default, skip_serializing_if = "Option::is_none")
  )]
  side: Option<OrderSide>,
  /// Optional maker flag (`m`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "m", default, skip_serializing_if = "Option::is_none")
  )]
  is_maker: Option<bool>,
}

/// Flat Spot order and fill update (`"e": "executionReport"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsSpotExecutionReport {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Trading symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Client order identifier (`c`).
  #[cfg_attr(feature = "serde", serde(rename = "c"))]
  client_order_id: ClientOrderId,
  /// Order side (`S`).
  #[cfg_attr(feature = "serde", serde(rename = "S"))]
  side: OrderSide,
  /// Order type (`o`).
  #[cfg_attr(feature = "serde", serde(rename = "o"))]
  order_type: OrderType,
  /// Time in force (`f`).
  #[cfg_attr(feature = "serde", serde(rename = "f"))]
  time_in_force: TimeInForce,
  /// Original order quantity (`q`).
  #[cfg_attr(feature = "serde", serde(rename = "q"))]
  orig_qty: Decimal,
  /// Order price (`p`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  price: Decimal,
  /// Average execution price (`ap`), when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "ap", default, skip_serializing_if = "Option::is_none")
  )]
  avg_price: Option<Decimal>,
  /// Stop price (`P`), when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "P", default, skip_serializing_if = "Option::is_none")
  )]
  stop_price: Option<Decimal>,
  /// Execution type (`x`), including values introduced by the venue.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(rename = "x"))]
  execution_type: Utf8Bytes,
  /// Order status (`X`).
  #[cfg_attr(feature = "serde", serde(rename = "X"))]
  order_status: OrderStatus,
  /// Exchange order identifier (`i`).
  #[cfg_attr(feature = "serde", serde(rename = "i"))]
  order_id: OrderId,
  /// Last executed quantity (`l`).
  #[cfg_attr(feature = "serde", serde(rename = "l"))]
  last_filled_qty: Decimal,
  /// Cumulative executed quantity (`z`).
  #[cfg_attr(feature = "serde", serde(rename = "z"))]
  accumulated_filled_qty: Decimal,
  /// Last execution price (`L`).
  #[cfg_attr(feature = "serde", serde(rename = "L"))]
  last_filled_price: Decimal,
  /// Commission amount (`n`), when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "n", default, skip_serializing_if = "Option::is_none")
  )]
  commission: Option<Decimal>,
  /// Commission asset (`N`), when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "N", default, skip_serializing_if = "Option::is_none")
  )]
  commission_asset: Option<Asset>,
  /// Transaction timestamp in Unix milliseconds (`T`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  transaction_time: TimestampMs,
  /// Trade identifier (`t`), when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "t", default, skip_serializing_if = "Option::is_none")
  )]
  trade_id: Option<TradeId>,
  /// Whether the fill was on the maker side (`m`), when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "m", default, skip_serializing_if = "Option::is_none")
  )]
  is_maker: Option<bool>,
  /// Original order type (`ot`), when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "ot", default, skip_serializing_if = "Option::is_none")
  )]
  original_order_type: Option<OrderType>,
  /// Order creation timestamp in Unix milliseconds (`O`), when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "O", default, skip_serializing_if = "Option::is_none")
  )]
  order_creation_time: Option<TimestampMs>,
  /// Cumulative quote asset quantity (`Z`), when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "Z", default, skip_serializing_if = "Option::is_none")
  )]
  cumulative_quote_qty: Option<Decimal>,
  /// Last quote asset quantity (`Y`), when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "Y", default, skip_serializing_if = "Option::is_none")
  )]
  last_quote_qty: Option<Decimal>,
  /// Requested quote asset quantity (`Q`), when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "Q", default, skip_serializing_if = "Option::is_none")
  )]
  quote_order_qty: Option<Decimal>,
}

/// A Spot asset's free and locked balances inside [`WsSpotAccountPosition`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsSpotBalance {
  /// Asset ticker (`a`).
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  asset: Asset,
  /// Free amount (`f`).
  #[cfg_attr(feature = "serde", serde(rename = "f"))]
  free: Decimal,
  /// Locked amount (`l`).
  #[cfg_attr(feature = "serde", serde(rename = "l"))]
  locked: Decimal,
}

/// Spot balance update (`"e": "outboundAccountPosition"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsSpotAccountPosition {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Last account update timestamp in Unix milliseconds (`T`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  update_time: TimestampMs,
  /// Reason text (`m`), when supplied.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(rename = "m", default, skip_serializing_if = "Option::is_none")
  )]
  reason: Option<Utf8Bytes>,
  /// Asset balances reported in this update (`B`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(rename = "B"))]
  balances: ThinVec<WsSpotBalance>,
}

/// Platform or account-targeted announcement push (`"PUBLIC_ANNOUNCEMENT"` / `"DIRECT_ANNOUNCEMENT"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAnnouncement {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Optional announcement identifier (`id`, accepts string or integer).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_utf8_or_int"
    )
  )]
  id: Option<Utf8Bytes>,
  /// Optional announcement title (`title`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  title: Option<Utf8Bytes>,
  /// Optional announcement body text (`content` or `msg`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, alias = "msg", skip_serializing_if = "Option::is_none")
  )]
  content: Option<Utf8Bytes>,
}

/// Discriminated union of all AsterDEX private user data stream WebSocket events (`"e"` tag).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "e"))]
#[non_exhaustive]
pub enum WsUserEvent {
  /// Listen key expired (`"listenKeyExpired"`).
  #[cfg_attr(feature = "serde", serde(rename = "listenKeyExpired"))]
  ListenKeyExpired(WsListenKeyExpired),
  /// Margin call warning (`"MARGIN_CALL"`).
  #[cfg_attr(feature = "serde", serde(rename = "MARGIN_CALL"))]
  MarginCall(WsMarginCall),
  /// Balance and position update (`"ACCOUNT_UPDATE"`).
  #[cfg_attr(feature = "serde", serde(rename = "ACCOUNT_UPDATE"))]
  AccountUpdate(WsAccountUpdate),
  /// Order and execution fill update (`"ORDER_TRADE_UPDATE"`).
  #[cfg_attr(feature = "serde", serde(rename = "ORDER_TRADE_UPDATE"))]
  OrderTradeUpdate(Box<WsOrderTradeUpdate>),
  /// Spot order and execution update (`"executionReport"`).
  #[cfg_attr(feature = "serde", serde(rename = "executionReport"))]
  SpotExecutionReport(Box<WsSpotExecutionReport>),
  /// Spot free and locked balance update (`"outboundAccountPosition"`).
  #[cfg_attr(feature = "serde", serde(rename = "outboundAccountPosition"))]
  SpotAccountPosition(WsSpotAccountPosition),
  /// Leverage or multi-assets margin config update (`"ACCOUNT_CONFIG_UPDATE"`).
  #[cfg_attr(feature = "serde", serde(rename = "ACCOUNT_CONFIG_UPDATE"))]
  AccountConfigUpdate(WsAccountConfigUpdate),
  /// Low-latency trade execution push (`"TRADE_PRO"` / `"tradepro"`).
  #[cfg_attr(feature = "serde", serde(rename = "TRADE_PRO", alias = "tradepro"))]
  TradePro(WsTradePro),
  /// Broadcast system announcement (`"PUBLIC_ANNOUNCEMENT"`).
  #[cfg_attr(feature = "serde", serde(rename = "PUBLIC_ANNOUNCEMENT"))]
  PublicAnnouncement(WsAnnouncement),
  /// Account-specific direct announcement (`"DIRECT_ANNOUNCEMENT"`).
  #[cfg_attr(feature = "serde", serde(rename = "DIRECT_ANNOUNCEMENT"))]
  DirectAnnouncement(WsAnnouncement),
}
