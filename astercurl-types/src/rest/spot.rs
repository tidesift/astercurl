//! Spot V3 (`/api/v3/*`) exchange metadata, symbol filters, orders, trades, and account wire
//! models.

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{
    NewOrderRespType, OrderSide, OrderStatus, OrderType, StpMode, SymbolStatus, TimeInForce,
  },
  ids::{
    Asset, ClientOrderId, EvmAddress, NonceWindow, OrderId, Symbol, TimestampMs, TradeId,
    WalletAddress,
  },
  rest::{
    builder::BuilderFeeParams,
    futures::{
      LotSizeFilter, MaxNumOrdersFilter, MinNotionalFilter, PercentPriceFilter, PriceFilter,
      RateLimit,
    },
  },
};

#[cfg(all(test, feature = "serde"))]
mod tests;

/// Spot `NOTIONAL` filter bounds.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct NotionalFilter {
  /// Minimum order notional value.
  min_notional: Decimal,
  /// Whether `min_notional` applies to market orders.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  apply_min_to_market: Option<bool>,
  /// Maximum order notional value.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_notional: Option<Decimal>,
  /// Whether `max_notional` applies to market orders.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  apply_max_to_market: Option<bool>,
  /// Reference average-price window in minutes (`0` means last price).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  avg_price_mins: Option<u32>,
}

/// Spot `MAX_NOTIONAL` filter cap.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MaxNotionalFilter {
  /// Maximum allowed order notional value.
  max_notional: Decimal,
}

/// Spot `PERCENT_PRICE_BY_SIDE` asymmetric bid/ask price band filter.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PercentPriceBySideFilter {
  /// Upper multiplier for buy orders.
  bid_multiplier_up: Decimal,
  /// Lower multiplier for buy orders.
  bid_multiplier_down: Decimal,
  /// Upper multiplier for sell orders.
  ask_multiplier_up: Decimal,
  /// Lower multiplier for sell orders.
  ask_multiplier_down: Decimal,
  /// Reference average-price window in minutes (`0` means last price).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  avg_price_mins: Option<u32>,
  /// Optional decimal precision used when rounding multiplier bounds (string or integer on wire).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u32_str_or_num"
    )
  )]
  multiplier_decimal: Option<u32>,
}

/// Spot `TRAILING_DELTA` filter bounds (in basis points).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TrailingDeltaFilter {
  /// Minimum trailing-above delta in bips.
  min_trailing_above_delta: u32,
  /// Maximum trailing-above delta in bips.
  max_trailing_above_delta: u32,
  /// Minimum trailing-below delta in bips.
  min_trailing_below_delta: u32,
  /// Maximum trailing-below delta in bips.
  max_trailing_below_delta: u32,
}

/// Spot `ICEBERG_PARTS` filter limiting the maximum number of iceberg slices.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct IcebergPartsFilter {
  /// Maximum number of iceberg slices permitted.
  limit: u32,
}

/// Spot V3 symbol validation filter discriminated by `"filterType"`.
///
/// Includes Spot-specific [`SpotSymbolFilter::Notional`] and
/// [`SpotSymbolFilter::PercentPriceBySide`] alongside shared price/lot/count filters.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  is(attrs(inline)),
  unwrap(attrs(inline)),
  try_unwrap(attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "filterType"))]
#[non_exhaustive]
pub enum SpotSymbolFilter {
  /// Price bounds and tick size (`"PRICE_FILTER"`).
  #[cfg_attr(feature = "serde", serde(rename = "PRICE_FILTER"))]
  PriceFilter(PriceFilter),
  /// Quantity bounds and step size (`"LOT_SIZE"`).
  #[cfg_attr(feature = "serde", serde(rename = "LOT_SIZE"))]
  LotSize(LotSizeFilter),
  /// Market order quantity bounds and step size (`"MARKET_LOT_SIZE"`).
  #[cfg_attr(feature = "serde", serde(rename = "MARKET_LOT_SIZE"))]
  MarketLotSize(LotSizeFilter),
  /// Minimum order notional (`"MIN_NOTIONAL"`).
  #[cfg_attr(feature = "serde", serde(rename = "MIN_NOTIONAL"))]
  MinNotional(MinNotionalFilter),
  /// Maximum order notional (`"MAX_NOTIONAL"`).
  #[cfg_attr(feature = "serde", serde(rename = "MAX_NOTIONAL"))]
  MaxNotional(MaxNotionalFilter),
  /// Min/max order notional bounds (`"NOTIONAL"`).
  #[cfg_attr(feature = "serde", serde(rename = "NOTIONAL"))]
  Notional(NotionalFilter),
  /// Symmetric percentage price band (`"PERCENT_PRICE"`).
  #[cfg_attr(feature = "serde", serde(rename = "PERCENT_PRICE"))]
  PercentPrice(PercentPriceFilter),
  /// Asymmetric bid/ask percentage price band (`"PERCENT_PRICE_BY_SIDE"`).
  #[cfg_attr(feature = "serde", serde(rename = "PERCENT_PRICE_BY_SIDE"))]
  PercentPriceBySide(PercentPriceBySideFilter),
  /// Maximum concurrent open orders (`"MAX_NUM_ORDERS"`).
  #[cfg_attr(feature = "serde", serde(rename = "MAX_NUM_ORDERS"))]
  MaxNumOrders(MaxNumOrdersFilter),
  /// Maximum concurrent open algo orders (`"MAX_NUM_ALGO_ORDERS"`).
  #[cfg_attr(feature = "serde", serde(rename = "MAX_NUM_ALGO_ORDERS"))]
  MaxNumAlgoOrders(MaxNumOrdersFilter),
  /// Trailing stop delta bounds (`"TRAILING_DELTA"`).
  #[cfg_attr(feature = "serde", serde(rename = "TRAILING_DELTA"))]
  TrailingDelta(TrailingDeltaFilter),
  /// Maximum iceberg slices (`"ICEBERG_PARTS"`).
  #[cfg_attr(feature = "serde", serde(rename = "ICEBERG_PARTS"))]
  IcebergParts(IcebergPartsFilter),
}

/// Spot asset descriptor inside [`SpotExchangeInfo`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotAsset {
  /// Asset ticker (for example, `ASTER`, `BTC`, or `USDT`).
  asset: Asset,
  /// Optional on-chain token contract address (`None` on native / test assets).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  address: Option<WalletAddress>,
}

/// Spot trading pair specification returned by `GET /api/v3/exchangeInfo`.
///
/// **Live-verified wire quirk:** `baseAssetAddress` is nullable (`null` on native and test tokens).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotSymbol {
  /// Canonical spot symbol (for example, `ASTERUSDT`).
  symbol: Symbol,
  /// Trading lifecycle status.
  status: SymbolStatus,
  /// Base asset ticker.
  base_asset: Asset,
  /// Quote asset ticker.
  quote_asset: Asset,
  /// Price decimal precision.
  price_precision: u32,
  /// Quantity decimal precision.
  quantity_precision: u32,
  /// Base asset display precision.
  base_asset_precision: u32,
  /// Quote asset display precision.
  quote_precision: u32,
  /// Optional on-chain base asset contract address (`null` or `""` normalizes to `None`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  base_asset_address: Option<WalletAddress>,
  /// Optional on-chain quote asset contract address (`null` or `""` normalizes to `None`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  quote_asset_address: Option<WalletAddress>,
  /// Active Spot symbol filters.
  #[view(get(const = false))]
  filters: ThinVec<SpotSymbolFilter>,
  /// Order types supported on this spot pair.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(alias = "OrderType"))]
  order_types: ThinVec<OrderType>,
  /// Time-in-force policies supported on this spot pair.
  #[view(get(const = false))]
  time_in_force: ThinVec<TimeInForce>,
  /// Optional OCO support indicator.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  oco_allowed: Option<bool>,
  /// Optional iceberg order support indicator.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  iceberg_allowed: Option<bool>,
  /// Optional spot trading enabled indicator.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_spot_trading_allowed: Option<bool>,
  /// Optional margin trading enabled indicator.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_margin_trading_allowed: Option<bool>,
  /// Optional display name.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  name: Option<Utf8Bytes>,
  /// Optional listing timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  listing_time: Option<TimestampMs>,
  /// Optional Aster-specific symbol classification (`symbolType`; integer or string on wire).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_utf8_or_int"
    )
  )]
  symbol_type: Option<Utf8Bytes>,
}

/// Complete Spot V3 exchange metadata returned by `GET /api/v3/exchangeInfo`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotExchangeInfo {
  /// Exchange timezone identifier (typically `"UTC"`).
  #[view(get(const = false))]
  timezone: Utf8Bytes,
  /// Exchange server time in Unix milliseconds.
  server_time: TimestampMs,
  /// Spot rate-limit buckets (`6000/1m` weight & orders).
  #[view(get(const = false))]
  rate_limits: ThinVec<RateLimit>,
  /// Global exchange-level filters.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, with = "crate::utils::serde::thin_vec_or_null")
  )]
  exchange_filters: ThinVec<Utf8Bytes>,
  /// Optional listed Spot assets.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, with = "crate::utils::serde::thin_vec_or_null")
  )]
  assets: ThinVec<SpotAsset>,
  /// Listed Spot trading pairs.
  #[view(get(const = false))]
  symbols: ThinVec<SpotSymbol>,
}

/// Spot order placement request for `POST /api/v3/order`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotOrderRequest {
  /// Target spot symbol.
  symbol: Symbol,
  /// Order direction (`BUY` or `SELL`).
  side: OrderSide,
  /// Order execution type (`LIMIT`, `MARKET`, `STOP`, `STOP_MARKET`, `LIMIT_MAKER`, etc.).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  order_type: OrderType,
  /// Time-in-force policy.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  time_in_force: Option<TimeInForce>,
  /// Base asset order quantity.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quantity: Option<Decimal>,
  /// Quote asset order quantity (for Spot `MARKET` quote-denominated orders).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quote_order_qty: Option<Decimal>,
  /// Limit price.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  price: Option<Decimal>,
  /// Client-assigned order identifier (`^[\.A-Z\:/a-z0-9_-]{1,36}$`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  new_client_order_id: Option<ClientOrderId>,
  /// Trigger price for conditional orders.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stop_price: Option<Decimal>,
  /// Visible iceberg quantity slice.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  iceberg_qty: Option<Decimal>,
  /// Requested response verbosity (`ACK`, `RESULT`, or `FULL`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  new_order_resp_type: Option<NewOrderRespType>,
  /// Self-trade prevention mode.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stp_mode: Option<StpMode>,
  /// Aster Code authorized builder EVM address.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder: Option<EvmAddress>,
  /// Aster Code builder fee rate fraction (up to `0.01` = 100 bps for Spot V3).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee_rate: Option<Decimal>,
  /// Optional V3 agent `nonceWindow` validity duration (`1..=60_000` ms).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  nonce_window: Option<NonceWindow>,
}

impl SpotOrderRequest {
  /// Attaches validated [`BuilderFeeParams`] (`builder` and `fee_rate`) to this spot order request.
  #[inline]
  #[must_use]
  pub fn with_builder_fee(mut self, params: &BuilderFeeParams) -> Self {
    self.builder = Some(params.builder().clone());
    self.fee_rate = Some(params.fee_rate());
    self
  }
}

/// Immediate fill entry embedded in [`SpotOrderResponse::fills`] when `newOrderRespType == FULL`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotOrderFill {
  /// Execution price.
  price: Decimal,
  /// Executed base quantity.
  qty: Decimal,
  /// Trading commission charged on this fill.
  commission: Decimal,
  /// Asset in which `commission` was paid.
  commission_asset: Asset,
  /// Optional trade fill identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trade_id: Option<TradeId>,
}

/// Spot order response returned by `POST`/`GET`/`DELETE /api/v3/order`, `openOrder`,
/// `openOrders`, and `allOrders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotOrderResponse {
  /// Spot symbol.
  symbol: Symbol,
  /// Exchange order identifier.
  order_id: OrderId,
  /// Client-assigned order identifier.
  client_order_id: ClientOrderId,
  /// Transaction timestamp in Unix milliseconds (present on `POST /api/v3/order`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  transact_time: Option<TimestampMs>,
  /// Order creation timestamp in Unix milliseconds (present on order queries).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  time: Option<TimestampMs>,
  /// Last state update timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  update_time: Option<TimestampMs>,
  /// Limit price.
  price: Decimal,
  /// Original requested base quantity.
  orig_qty: Decimal,
  /// Cumulative executed base quantity.
  executed_qty: Decimal,
  /// Cumulative executed quote notional (`cumQuote` or `cummulativeQuoteQty`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      alias = "cummulativeQuoteQty",
      skip_serializing_if = "Option::is_none"
    )
  )]
  cum_quote: Option<Decimal>,
  /// Current order lifecycle status.
  status: OrderStatus,
  /// Order time-in-force policy.
  time_in_force: TimeInForce,
  /// Order execution type.
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  order_type: OrderType,
  /// Order direction (`BUY` or `SELL`).
  side: OrderSide,
  /// Optional trigger price for conditional orders.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  stop_price: Option<Decimal>,
  /// Optional original quote-denominated order quantity.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  orig_quote_order_qty: Option<Decimal>,
  /// Optional self-trade prevention mode (`""` normalizes to `None`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  stp_mode: Option<StpMode>,
  /// Immediate fills returned when `newOrderRespType == FULL`.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, with = "crate::utils::serde::thin_vec_or_null")
  )]
  fills: ThinVec<SpotOrderFill>,
}

/// Per-asset Spot wallet balance inside [`SpotAccountInfo`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotBalance {
  /// Asset ticker.
  asset: Asset,
  /// Available unlocked balance.
  free: Decimal,
  /// Balance locked in open orders or pending withdrawals.
  locked: Decimal,
}

/// Spot account permissions and balances returned by `GET /api/v3/account`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotAccountInfo {
  /// Optional commission fee tier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee_tier: Option<u32>,
  /// Whether spot trading is enabled.
  can_trade: bool,
  /// Whether withdrawals are enabled.
  can_withdraw: bool,
  /// Whether deposits are enabled.
  can_deposit: bool,
  /// Last account update timestamp in Unix milliseconds.
  update_time: TimestampMs,
  /// Optional account type label (for example, `"SPOT"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  account_type: Option<Utf8Bytes>,
  /// Per-asset Spot balances.
  #[view(get(const = false))]
  balances: ThinVec<SpotBalance>,
}

/// Executed Spot trade fill returned by `GET /api/v3/userTrades`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotAccountTrade {
  /// Spot symbol.
  symbol: Symbol,
  /// Trade fill identifier.
  id: TradeId,
  /// Associated order identifier.
  order_id: OrderId,
  /// Execution price.
  price: Decimal,
  /// Executed base quantity.
  qty: Decimal,
  /// Executed quote notional value.
  quote_qty: Decimal,
  /// Commission paid on this fill.
  commission: Decimal,
  /// Commission asset ticker.
  commission_asset: Asset,
  /// Execution timestamp in Unix milliseconds.
  time: TimestampMs,
  /// Trade direction, when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  side: Option<OrderSide>,
  /// Exchange-assigned counterparty identifier, when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  counterparty_id: Option<i64>,
  /// Creation update identifier, when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  create_update_id: Option<i64>,
  /// `true` if user was on the buy side.
  #[cfg_attr(feature = "serde", serde(rename = "buyer", alias = "isBuyer"))]
  is_buyer: bool,
  /// `true` if user was the resting maker.
  #[cfg_attr(feature = "serde", serde(rename = "maker", alias = "isMaker"))]
  is_maker: bool,
  /// Optional best-match indicator.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_best_match: Option<bool>,
}
