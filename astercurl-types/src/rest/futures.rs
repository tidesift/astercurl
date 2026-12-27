//! Futures V3 (`/fapi/v3/*`) public market data, orders, Chase, Strategy, Guarded Cancel, MMP,
//! and account wire models.

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{decimal::Decimal, ids::TimestampMs};
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::{
  enums::{
    ChaseOffsetType, ChaseQuantityUnit, ContractType, IncomeType, MarginType, NewOrderRespType,
    OrderSide, OrderStatus, OrderType, PegPriceType, PositionSide, RateLimitInterval,
    RateLimitType, StpMode, StrategyType, SymbolStatus, TimeInForce, WalletTransferKind,
    WorkingType,
  },
  error::ErrorCode,
  ids::{
    AggTradeId, Asset, ClientOrderId, ClientTranId, EvmAddress, ListenKey, NonceUs, NonceWindow,
    OrderId, Symbol, TradeId, UpdateId,
  },
  rest::builder::BuilderFeeParams,
};

/// Server clock response returned by `GET /fapi/v3/time` and `GET /api/v3/time`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ServerTime {
  /// Exchange server time in Unix milliseconds.
  server_time: TimestampMs,
}

/// Candlestick / kline bar serialized as a 12-element heterogeneous JSON array:
/// `[openTime, open, high, low, close, volume, closeTime, quoteAssetVolume, trades, takerBuyBase, takerBuyQuote, ignore]`.
///
/// Returned by `GET /fapi/v3/klines`, `indexPriceKlines`, `markPriceKlines`, and `GET /api/v3/klines`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  new(
    const,
    attrs(
      inline,
      allow(
        clippy::too_many_arguments,
        reason = "AsterDEX 12-element kline wire tuple has 11 semantic OHLCV fields"
      )
    )
  ),
  get(const, attrs(inline))
)]
pub struct Kline {
  /// Bar open timestamp in Unix milliseconds (index `0`).
  open_time: TimestampMs,
  /// Opening price (index `1`).
  open: Decimal,
  /// Highest traded price (index `2`).
  high: Decimal,
  /// Lowest traded price (index `3`).
  low: Decimal,
  /// Closing price (index `4`).
  close: Decimal,
  /// Base asset trading volume (index `5`).
  volume: Decimal,
  /// Bar close timestamp in Unix milliseconds (index `6`).
  close_time: TimestampMs,
  /// Quote asset trading volume (index `7`).
  quote_asset_volume: Decimal,
  /// Number of trades in the interval (index `8`).
  number_of_trades: u64,
  /// Taker buy base asset volume (index `9`).
  taker_buy_base_asset_volume: Decimal,
  /// Taker buy quote asset volume (index `10`).
  taker_buy_quote_asset_volume: Decimal,
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, IgnoredAny, SeqAccess, Visitor},
    ser::SerializeTuple,
  };

  impl Serialize for Kline {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut tup = serializer.serialize_tuple(12)?;
      tup.serialize_element(&self.open_time)?;
      tup.serialize_element(&self.open)?;
      tup.serialize_element(&self.high)?;
      tup.serialize_element(&self.low)?;
      tup.serialize_element(&self.close)?;
      tup.serialize_element(&self.volume)?;
      tup.serialize_element(&self.close_time)?;
      tup.serialize_element(&self.quote_asset_volume)?;
      tup.serialize_element(&self.number_of_trades)?;
      tup.serialize_element(&self.taker_buy_base_asset_volume)?;
      tup.serialize_element(&self.taker_buy_quote_asset_volume)?;
      tup.serialize_element("0")?;
      tup.end()
    }
  }

  impl<'de> Deserialize<'de> for Kline {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct KlineVisitor;

      impl<'de> Visitor<'de> for KlineVisitor {
        type Value = Kline;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a 12-element AsterDEX kline JSON array")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
          let open_time = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(0, &self))?;
          let open = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(1, &self))?;
          let high = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(2, &self))?;
          let low = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(3, &self))?;
          let close = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(4, &self))?;
          let volume = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(5, &self))?;
          let close_time = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(6, &self))?;
          let quote_asset_volume = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(7, &self))?;
          let number_of_trades = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(8, &self))?;
          let taker_buy_base_asset_volume = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(9, &self))?;
          let taker_buy_quote_asset_volume = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(10, &self))?;
          let _: IgnoredAny = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(11, &self))?;
          if seq.next_element::<IgnoredAny>()?.is_some() {
            return Err(A::Error::invalid_length(13, &self));
          }
          Ok(Kline {
            open_time,
            open,
            high,
            low,
            close,
            volume,
            close_time,
            quote_asset_volume,
            number_of_trades,
            taker_buy_base_asset_volume,
            taker_buy_quote_asset_volume,
          })
        }
      }

      deserializer.deserialize_seq(KlineVisitor)
    }
  }
};

/// Exchange rate-limit bucket advertised in `exchangeInfo.rateLimits`.
///
/// **Live-verified wire quirk:** Testnet `/fapi/v3/exchangeInfo` returns negative `"limit": -2`,
/// so `limit` is typed as signed `i64`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RateLimit {
  /// Rate-limit category (`REQUEST_WEIGHT`, `ORDERS`, `RAW_REQUESTS`).
  rate_limit_type: RateLimitType,
  /// Window time unit (`SECOND`, `MINUTE`, `DAY`).
  interval: RateLimitInterval,
  /// Multiplier applied to `interval`.
  interval_num: u32,
  /// Maximum budget within the window (`i64` because testnet returns negative sentinels like `-2`).
  limit: i64,
}

/// Collateral asset entry inside [`ExchangeInfo`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FuturesAsset {
  /// Asset ticker (for example, `USDT` or `USDF`).
  asset: Asset,
  /// Whether this asset may be used as futures margin collateral.
  margin_available: bool,
  /// Auto-asset-exchange threshold in multi-assets mode (`None` when disabled or null).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  auto_asset_exchange: Option<Decimal>,
  /// Optional collateral asset classification (for example, `"crypto"`, `"stable_coin"`, `"stock"`, `"other"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  asset_type: Option<Utf8Bytes>,
}

/// `PRICE_FILTER` symbol filter bounds.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PriceFilter {
  /// Minimum allowed order price.
  min_price: Decimal,
  /// Maximum allowed order price.
  max_price: Decimal,
  /// Required price tick increment.
  tick_size: Decimal,
}

/// `LOT_SIZE` and `MARKET_LOT_SIZE` symbol filter bounds.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LotSizeFilter {
  /// Minimum allowed order quantity.
  min_qty: Decimal,
  /// Maximum allowed order quantity.
  max_qty: Decimal,
  /// Required quantity step increment.
  step_size: Decimal,
}

/// `MAX_NUM_ORDERS` and `MAX_NUM_ALGO_ORDERS` symbol filter limit.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MaxNumOrdersFilter {
  /// Maximum concurrent open orders permitted on this symbol.
  limit: u32,
}

/// `MIN_NOTIONAL` symbol filter threshold.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MinNotionalFilter {
  /// Minimum required notional value (`price * quantity`; `"notional"` on Futures, `"minNotional"` on Spot).
  #[cfg_attr(feature = "serde", serde(alias = "minNotional"))]
  notional: Decimal,
}

/// `PERCENT_PRICE` symbol filter bounds relative to mark price.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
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
pub struct PercentPriceFilter {
  /// Upper multiplier applied to reference price.
  multiplier_up: Decimal,
  /// Lower multiplier applied to reference price.
  multiplier_down: Decimal,
  /// Decimal precision used when rounding multiplier bounds (accepts string or integer on wire).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u32_str_or_num"))]
  multiplier_decimal: u32,
  /// Optional upper limit-order multiplier (`ltMultiplierUp`, present on Futures V3).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  lt_multiplier_up: Option<Decimal>,
  /// Optional lower limit-order multiplier (`ltMultiplierDown`, present on Futures V3).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  lt_multiplier_down: Option<Decimal>,
}

/// Futures symbol validation filter discriminated by `"filterType"`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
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
pub enum SymbolFilter {
  /// Price bounds and tick size (`"PRICE_FILTER"`).
  #[cfg_attr(feature = "serde", serde(rename = "PRICE_FILTER"))]
  PriceFilter(PriceFilter),
  /// Quantity bounds and step size (`"LOT_SIZE"`).
  #[cfg_attr(feature = "serde", serde(rename = "LOT_SIZE"))]
  LotSize(LotSizeFilter),
  /// Market order quantity bounds and step size (`"MARKET_LOT_SIZE"`).
  #[cfg_attr(feature = "serde", serde(rename = "MARKET_LOT_SIZE"))]
  MarketLotSize(LotSizeFilter),
  /// Maximum concurrent open orders (`"MAX_NUM_ORDERS"`).
  #[cfg_attr(feature = "serde", serde(rename = "MAX_NUM_ORDERS"))]
  MaxNumOrders(MaxNumOrdersFilter),
  /// Maximum concurrent open conditional / algo orders (`"MAX_NUM_ALGO_ORDERS"`).
  #[cfg_attr(feature = "serde", serde(rename = "MAX_NUM_ALGO_ORDERS"))]
  MaxNumAlgoOrders(MaxNumOrdersFilter),
  /// Minimum order notional (`"MIN_NOTIONAL"`).
  #[cfg_attr(feature = "serde", serde(rename = "MIN_NOTIONAL"))]
  MinNotional(MinNotionalFilter),
  /// Percentage price band (`"PERCENT_PRICE"`).
  #[cfg_attr(feature = "serde", serde(rename = "PERCENT_PRICE"))]
  PercentPrice(PercentPriceFilter),
}

/// Perpetual or delivery futures symbol specification returned by `GET /fapi/v3/exchangeInfo`.
///
/// Explicitly models all live-observed AsterDEX fields, including Aster-specific metadata
/// (`channel`, `createTime`, `imn`, `marginModeRestriction`, `name`, `sequenceNo`, `symbolType`,
/// `tags`, `tradingMode`, `twapMinNotional`) and empty-string `contractType: ""` via
/// [`ContractType::Unspecified`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FuturesSymbol {
  /// Canonical trading symbol (for example, `BTCUSDT`).
  symbol: Symbol,
  /// Underlying pair identifier.
  pair: Symbol,
  /// Contract classification (`""` maps to [`ContractType::Unspecified`]).
  contract_type: ContractType,
  /// Contract delivery timestamp in Unix milliseconds.
  delivery_date: TimestampMs,
  /// Listing / onboarding timestamp in Unix milliseconds.
  onboard_date: TimestampMs,
  /// Trading lifecycle status (`TRADING`, `PENDING_TRADING`, `CLOSE`, etc.).
  status: SymbolStatus,
  /// Maintenance margin percentage string.
  maint_margin_percent: Decimal,
  /// Required initial margin percentage string.
  required_margin_percent: Decimal,
  /// Base asset ticker.
  base_asset: Asset,
  /// Quote asset ticker.
  quote_asset: Asset,
  /// Margin settlement asset ticker.
  margin_asset: Asset,
  /// Number of decimal places for price display.
  price_precision: u32,
  /// Number of decimal places for quantity display.
  quantity_precision: u32,
  /// Base asset display precision.
  base_asset_precision: u32,
  /// Quote asset display precision.
  quote_precision: u32,
  /// Underlying instrument category (for example, `"COIN"` or `"INDEX"`).
  #[view(get(const = false))]
  underlying_type: Utf8Bytes,
  /// Underlying sub-category labels (for example, `["DeFi"]`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, with = "crate::utils::serde::thin_vec_or_null")
  )]
  underlying_sub_type: ThinVec<Utf8Bytes>,
  /// Optional settlement plan identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  settle_plan: Option<i64>,
  /// Price deviation threshold for `priceProtect`.
  trigger_protect: Decimal,
  /// Liquidation fee rate.
  liquidation_fee: Decimal,
  /// Maximum market-order take bound relative to mark price.
  market_take_bound: Decimal,
  /// Active symbol order filters.
  #[view(get(const = false))]
  filters: ThinVec<SymbolFilter>,
  /// Order types supported on this symbol.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(alias = "OrderType"))]
  order_types: ThinVec<OrderType>,
  /// Time-in-force policies supported on this symbol (includes live `HIDDEN`).
  #[view(get(const = false))]
  time_in_force: ThinVec<TimeInForce>,
  /// Aster-specific display name.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  name: Option<Utf8Bytes>,
  /// Aster-specific routing or listing channel.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  channel: Option<Utf8Bytes>,
  /// Aster-specific initial margin notional parameter (`imn`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  imn: Option<Decimal>,
  /// Aster-specific symbol classification (`symbolType`; integer or string on wire).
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
  /// Aster-specific trading mode (`tradingMode`; integer or string on wire).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_utf8_or_int"
    )
  )]
  trading_mode: Option<Utf8Bytes>,
  /// Aster-specific margin mode restriction (`marginModeRestriction`, for example `"NORMAL"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  margin_mode_restriction: Option<Utf8Bytes>,
  /// Aster-specific minimum notional value required for TWAP orders (`twapMinNotional`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  twap_min_notional: Option<Decimal>,
  /// Aster-specific UI / category tags (`tags`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, with = "crate::utils::serde::thin_vec_or_null")
  )]
  tags: ThinVec<Utf8Bytes>,
  /// Aster-specific listing sequence number (`sequenceNo`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  sequence_no: Option<i64>,
  /// Aster-specific symbol creation timestamp in Unix milliseconds (`createTime`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  create_time: Option<TimestampMs>,
}

/// Complete Futures V3 exchange metadata returned by `GET /fapi/v3/exchangeInfo`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ExchangeInfo {
  /// Exchange timezone identifier (typically `"UTC"`).
  #[view(get(const = false))]
  timezone: Utf8Bytes,
  /// Exchange server time in Unix milliseconds.
  server_time: TimestampMs,
  /// Optional futures contract family indicator (for example, `"U_MARGINED"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  futures_type: Option<Utf8Bytes>,
  /// Exchange-wide rate-limit buckets.
  #[view(get(const = false))]
  rate_limits: ThinVec<RateLimit>,
  /// Global exchange-level filters.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, with = "crate::utils::serde::thin_vec_or_null")
  )]
  exchange_filters: ThinVec<Utf8Bytes>,
  /// Supported margin collateral assets.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, with = "crate::utils::serde::thin_vec_or_null")
  )]
  assets: ThinVec<FuturesAsset>,
  /// All listed futures symbols.
  #[view(get(const = false))]
  symbols: ThinVec<FuturesSymbol>,
}

/// L2 order book snapshot returned by `GET /fapi/v3/depth` and `GET /api/v3/depth`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderBook {
  /// Last book update sequence ID used to anchor local L2 depth streams.
  last_update_id: UpdateId,
  /// Optional trading symbol (present on Spot V3 depth snapshots).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  symbol: Option<Symbol>,
  /// Message output timestamp in Unix milliseconds (`E`, present on Futures and Spot V3).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "E", default, skip_serializing_if = "Option::is_none")
  )]
  message_output_time: Option<TimestampMs>,
  /// Transaction timestamp in Unix milliseconds (`T`, present on Futures and Spot V3).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "T", default, skip_serializing_if = "Option::is_none")
  )]
  transaction_time: Option<TimestampMs>,
  /// Bid price levels as `[price, quantity]` pairs sorted highest price first.
  #[view(get(const = false))]
  bids: ThinVec<[Decimal; 2]>,
  /// Ask price levels as `[price, quantity]` pairs sorted lowest price first.
  #[view(get(const = false))]
  asks: ThinVec<[Decimal; 2]>,
}

/// Public market trade returned by `GET /fapi/v3/trades`, `historicalTrades`, and Spot equivalents.
///
/// Futures V3 emits `quoteQty` while Spot V3 emits `baseQty`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PublicTrade {
  /// Trade identifier.
  id: TradeId,
  /// Execution price.
  price: Decimal,
  /// Trade quantity.
  qty: Decimal,
  /// Quote asset notional value (present on Futures V3).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quote_qty: Option<Decimal>,
  /// Base asset quantity field emitted by Spot V3 (`baseQty`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  base_qty: Option<Decimal>,
  /// Execution timestamp in Unix milliseconds.
  time: TimestampMs,
  /// `true` if the buyer was the resting maker (sell aggressor).
  is_buyer_maker: bool,
  /// Optional best-match flag (present on some Spot V3 responses).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_best_match: Option<bool>,
}

/// Compressed aggregate trade returned by `GET /fapi/v3/aggTrades` and `GET /api/v3/aggTrades`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AggTrade {
  /// Aggregate trade identifier (`a`).
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  agg_trade_id: AggTradeId,
  /// Execution price (`p`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  price: Decimal,
  /// Aggregated quantity (`q`).
  #[cfg_attr(feature = "serde", serde(rename = "q"))]
  quantity: Decimal,
  /// First constituent trade ID (`f`).
  #[cfg_attr(feature = "serde", serde(rename = "f"))]
  first_trade_id: TradeId,
  /// Last constituent trade ID (`l`).
  #[cfg_attr(feature = "serde", serde(rename = "l"))]
  last_trade_id: TradeId,
  /// Trade timestamp in Unix milliseconds (`T`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  timestamp: TimestampMs,
  /// `true` if buyer was maker (`m`).
  #[cfg_attr(feature = "serde", serde(rename = "m"))]
  is_buyer_maker: bool,
  /// Optional best-match flag (`M`, present on Spot V3).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "M", default, skip_serializing_if = "Option::is_none")
  )]
  is_best_match: Option<bool>,
}

/// Mark price, index price, and funding rate snapshot returned by `GET /fapi/v3/premiumIndex`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PremiumIndex {
  /// Futures symbol.
  symbol: Symbol,
  /// Current mark price.
  mark_price: Decimal,
  /// Current index price.
  index_price: Decimal,
  /// Estimated settlement price (meaningful in the final hour before delivery).
  estimated_settle_price: Decimal,
  /// Most recently calculated funding rate.
  last_funding_rate: Decimal,
  /// Baseline funding interest rate.
  interest_rate: Decimal,
  /// Next funding settlement timestamp in Unix milliseconds.
  next_funding_time: TimestampMs,
  /// Snapshot timestamp in Unix milliseconds.
  time: TimestampMs,
}

/// Historical funding rate record returned by `GET /fapi/v3/fundingRate`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FundingRateRecord {
  /// Futures symbol.
  symbol: Symbol,
  /// Funding settlement timestamp in Unix milliseconds.
  funding_time: TimestampMs,
  /// Settled funding rate.
  funding_rate: Decimal,
  /// Optional mark price recorded at funding time (`""` deserializes as `None`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  mark_price: Option<Decimal>,
}

/// Per-symbol funding interval and cap/floor metadata returned by `GET /fapi/v3/fundingInfo`.
///
/// `fundingFeeCap` (`0.02`) and `fundingFeeFloor` (`-0.02`) are serialized as JSON floats (`f64`)
/// and may be `null` alongside `fundingIntervalHours` for unconfigured symbols, whereas
/// `interestRate` is a base-10 [`Decimal`] string.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FundingInfo {
  /// Futures symbol.
  symbol: Symbol,
  /// Baseline funding interest rate (base-10 decimal string on wire).
  interest_rate: Decimal,
  /// Last update timestamp in Unix milliseconds.
  time: TimestampMs,
  /// Funding settlement cadence in hours (for example, `8` or `4`; `None` when null/unconfigured).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_interval_hours: Option<u32>,
  /// Upper funding fee cap (JSON float on live wire, e.g. `0.02`; `None` when null/unconfigured).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_fee_cap: Option<f64>,
  /// Lower funding fee floor (JSON float on live wire, e.g. `-0.02`; `None` when null/unconfigured).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  funding_fee_floor: Option<f64>,
}

/// 24-hour rolling market statistics returned by `GET /fapi/v3/ticker/24hr`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Ticker24hr {
  /// Trading symbol.
  symbol: Symbol,
  /// Absolute 24-hour price change.
  price_change: Decimal,
  /// Percentage 24-hour price change.
  price_change_percent: Decimal,
  /// 24-hour volume-weighted average price.
  weighted_avg_price: Decimal,
  /// Most recent trade price.
  last_price: Decimal,
  /// Most recent trade quantity.
  last_qty: Decimal,
  /// Opening price 24 hours ago.
  open_price: Decimal,
  /// 24-hour highest trade price.
  high_price: Decimal,
  /// 24-hour lowest trade price.
  low_price: Decimal,
  /// 24-hour base asset volume.
  volume: Decimal,
  /// 24-hour quote asset volume.
  quote_volume: Decimal,
  /// Rolling window start timestamp in Unix milliseconds.
  open_time: TimestampMs,
  /// Rolling window end timestamp in Unix milliseconds.
  close_time: TimestampMs,
  /// First trade ID in window.
  first_id: TradeId,
  /// Last trade ID in window.
  last_id: TradeId,
  /// Total trade count in window.
  count: u64,
}

/// Latest trade price ticker returned by `GET /fapi/v3/ticker/price` and `GET /api/v3/ticker/price`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PriceTicker {
  /// Trading symbol.
  symbol: Symbol,
  /// Latest trade price.
  price: Decimal,
  /// Transaction timestamp in Unix milliseconds (present on Futures and Spot V3).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  time: Option<TimestampMs>,
  /// Optional price source classification (for example, `"listing_price"` on Spot V3).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(rename = "type", default, skip_serializing_if = "Option::is_none")
  )]
  price_type: Option<Utf8Bytes>,
}

/// Best bid/ask ticker returned by `GET /fapi/v3/ticker/bookTicker` and `GET /api/v3/ticker/bookTicker`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BookTicker {
  /// Trading symbol.
  symbol: Symbol,
  /// Best bid price.
  bid_price: Decimal,
  /// Best bid quantity.
  bid_qty: Decimal,
  /// Best ask price.
  ask_price: Decimal,
  /// Best ask quantity.
  ask_qty: Decimal,
  /// Monotonic order book update ID (present on live Futures V3 responses).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  last_update_id: Option<UpdateId>,
  /// Transaction timestamp in Unix milliseconds (present on live Futures V3 responses).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  time: Option<TimestampMs>,
}

/// Oracle constituent entry inside [`IndexReferences`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct IndexConstituent {
  /// Upstream exchange venue name.
  #[view(get(const = false))]
  exchange: Utf8Bytes,
  /// Constituent trading pair symbol on that venue.
  symbol: Symbol,
  /// Optional constituent weight in index composition.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  weight: Option<Decimal>,
}

/// Oracle index constituent list returned by `GET /fapi/v3/indexreferences`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct IndexReferences {
  /// Futures symbol.
  symbol: Symbol,
  /// Snapshot timestamp in Unix milliseconds.
  time: TimestampMs,
  /// Underlying constituent price feeds (`"references"` on the live wire).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "references",
      alias = "constituents",
      default,
      with = "crate::utils::serde::thin_vec_or_null"
    )
  )]
  constituents: ThinVec<IndexConstituent>,
}

/// Remaining market open-interest notional headroom returned by
/// `GET /fapi/v3/remainingOpenableNotionalValue`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RemainingNotional {
  /// Optional futures symbol (omitted by live AsterDEX responses).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  symbol: Option<Symbol>,
  /// Remaining openable notional value in quote currency (`"-1"` indicates unlimited).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  remaining_openable_notional_value: Decimal,
}

/// Asset logo metadata returned by `GET /fapi/v3/common/asset/all-asset-logo`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AssetLogo {
  /// Asset ticker (`"assetCode"` on the live wire).
  #[cfg_attr(feature = "serde", serde(rename = "assetCode", alias = "asset"))]
  asset: Asset,
  /// Public URL of the asset icon.
  #[view(get(const = false))]
  logo_url: Utf8Bytes,
}

/// Futures order placement request for `POST /fapi/v3/order` and legs of `POST /fapi/v3/batchOrders`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct NewOrderRequest {
  /// Target futures symbol.
  symbol: Symbol,
  /// Order direction (`BUY` or `SELL`).
  side: OrderSide,
  /// Order execution type (`LIMIT`, `MARKET`, `STOP`, `STOP_MARKET`, etc.).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  order_type: OrderType,
  /// Position side (`BOTH`, `LONG`, or `SHORT`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  position_side: Option<PositionSide>,
  /// Time-in-force policy (`GTC`, `IOC`, `FOK`, `GTX`, `HIDDEN`, etc.).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  time_in_force: Option<TimeInForce>,
  /// Order quantity in base units.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quantity: Option<Decimal>,
  /// Restrict order to only reducing an existing position.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  reduce_only: Option<bool>,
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
  /// Trigger price for conditional / stop / take-profit orders.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stop_price: Option<Decimal>,
  /// Close-all position trigger flag for `STOP_MARKET` / `TAKE_PROFIT_MARKET`.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  close_position: Option<bool>,
  /// Trailing stop activation price.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  activation_price: Option<Decimal>,
  /// Trailing stop callback rate percentage (`0.1..=5.0`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  callback_rate: Option<Decimal>,
  /// Reference price for conditional triggers (`MARK_PRICE` or `CONTRACT_PRICE`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  working_type: Option<WorkingType>,
  /// Enable conditional trigger mark-price deviation protection.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  price_protect: Option<bool>,
  /// Requested response verbosity (`ACK` or `RESULT`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  new_order_resp_type: Option<NewOrderRespType>,
  /// BBO pegging mode (`COUNTERPARTY_1` or `QUEUE_1`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  peg_price_type: Option<PegPriceType>,
  /// Self-trade prevention mode (`NONE`, `EXPIRE_TAKER`, `EXPIRE_MAKER`, `EXPIRE_BOTH`).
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
  /// Aster Code builder fee rate fraction (up to `0.001` = 10 bps for Futures).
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

#[cfg(any(feature = "std", feature = "alloc"))]
impl NewOrderRequest {
  /// Attaches validated [`BuilderFeeParams`] (`builder` and `fee_rate`) to this order request.
  #[inline]
  #[must_use]
  pub fn with_builder_fee(mut self, params: &BuilderFeeParams) -> Self {
    self.builder = Some(params.builder().clone());
    self.fee_rate = Some(params.fee_rate());
    self
  }
}

/// Request payload for `PUT /fapi/v3/order` (modify resting limit order).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ModifyOrderRequest {
  /// Target futures symbol.
  symbol: Symbol,
  /// Order direction (`BUY` or `SELL`).
  side: OrderSide,
  /// Updated order quantity.
  quantity: Decimal,
  /// Updated limit price.
  price: Decimal,
  /// Exchange order ID to modify (either `order_id` or `orig_client_order_id` must be set).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Original client order ID to modify.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  orig_client_order_id: Option<ClientOrderId>,
  /// Optional V3 agent `nonceWindow` validity duration (`1..=60_000` ms).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  nonce_window: Option<NonceWindow>,
}

/// Request payload for `DELETE /fapi/v3/guardedCancelOrder` (nonce-guarded order cancellation).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct GuardedCancelOrderRequest {
  /// Target futures symbol.
  symbol: Symbol,
  /// The nonce used when the order was originally placed, in microseconds.
  #[cfg_attr(feature = "serde", serde(rename = "nonce"))]
  original_nonce: NonceUs,
  /// Exchange order ID to cancel.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Original client order ID to cancel.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  orig_client_order_id: Option<ClientOrderId>,
  /// Optional V3 agent `nonceWindow` validity duration (`1..=60_000` ms).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  nonce_window: Option<NonceWindow>,
}

/// Request payload for `POST /fapi/v3/chase` (BBO-pegged auto-tracking GTX order).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ChaseOrderRequest {
  /// Target futures symbol.
  symbol: Symbol,
  /// Order direction (`BUY` or `SELL`).
  side: OrderSide,
  /// Chase order quantity denominated in `quantity_unit`.
  quantity: Decimal,
  /// Quantity denomination (`BASE` or `QUOTE`).
  quantity_unit: ChaseQuantityUnit,
  /// Position side (`BOTH`, `LONG`, or `SHORT`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  position_side: Option<PositionSide>,
  /// Restrict order to only reducing an existing position.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  reduce_only: Option<bool>,
  /// Distance maintained behind best bid (for buys) or above best ask (for sells).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  chase_offset: Option<Decimal>,
  /// Maximum allowed price drift before the chase order auto-cancels (`OFFSET_CANCELLED`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_chase_offset: Option<Decimal>,
  /// Interpretation of `max_chase_offset` (`ABSOLUTE` or `PERCENTAGE`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_chase_offset_type: Option<ChaseOffsetType>,
  /// Client-assigned order identifier.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  new_client_order_id: Option<ClientOrderId>,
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
  /// Aster Code builder fee rate fraction.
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

#[cfg(any(feature = "std", feature = "alloc"))]
impl ChaseOrderRequest {
  /// Attaches validated [`BuilderFeeParams`] (`builder` and `fee_rate`) to this chase request.
  #[inline]
  #[must_use]
  pub fn with_builder_fee(mut self, params: &BuilderFeeParams) -> Self {
    self.builder = Some(params.builder().clone());
    self.fee_rate = Some(params.fee_rate());
    self
  }
}

/// Request payload for `POST /fapi/v3/updateChase` (modify an active Chase order).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct UpdateChaseRequest {
  /// Target futures symbol.
  symbol: Symbol,
  /// Exchange order ID of the active chase order.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Original client order ID of the active chase order.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  orig_client_order_id: Option<ClientOrderId>,
  /// Updated order quantity.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quantity: Option<Decimal>,
  /// Updated BBO chase offset.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  chase_offset: Option<Decimal>,
  /// Updated maximum chase deviation threshold.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_chase_offset: Option<Decimal>,
  /// Updated maximum chase offset calculation mode.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_chase_offset_type: Option<ChaseOffsetType>,
  /// Optional V3 agent `nonceWindow` validity duration (`1..=60_000` ms).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  nonce_window: Option<NonceWindow>,
}

/// Strategy order placement request for `POST /fapi/v3/placeStrategyOrder` (`OTO` / `OCO` / `OTOCO`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct StrategyOrderRequest {
  /// Target futures symbol.
  symbol: Symbol,
  /// Strategy composition type (`OTO`, `OCO`, `OTOCO`, `CHASE`).
  strategy_type: StrategyType,
  /// Constituent order legs for the strategy.
  #[view(get(const = false))]
  orders: ThinVec<NewOrderRequest>,
  /// Aster Code authorized builder EVM address.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder: Option<EvmAddress>,
  /// Aster Code builder fee rate fraction.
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

#[cfg(any(feature = "std", feature = "alloc"))]
impl StrategyOrderRequest {
  /// Attaches validated [`BuilderFeeParams`] (`builder` and `fee_rate`) to this strategy request.
  #[inline]
  #[must_use]
  pub fn with_builder_fee(mut self, params: &BuilderFeeParams) -> Self {
    self.builder = Some(params.builder().clone());
    self.fee_rate = Some(params.fee_rate());
    self
  }
}

/// Futures order response returned by `POST`/`PUT`/`GET`/`DELETE /fapi/v3/order`,
/// `openOrder`, `openOrders`, `allOrders`, `chase`, and strategy endpoints.
///
/// **Live-verified wire quirk:** `pegPriceType` and `stpMode` return `""` when unset and normalize
/// to `None` on deserialization. Strategy sanity failures may return HTTP 200 with a populated
/// `failure_code` (for example, `-4142`) and `failure_reason`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderResponse {
  /// Exchange order identifier.
  order_id: OrderId,
  /// Futures symbol.
  symbol: Symbol,
  /// Current order lifecycle status.
  status: OrderStatus,
  /// Client-assigned order identifier.
  client_order_id: ClientOrderId,
  /// Limit price (`"0"` for market orders).
  price: Decimal,
  /// Volume-weighted average fill price, when supplied by the endpoint.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  avg_price: Option<Decimal>,
  /// Original requested order quantity.
  orig_qty: Decimal,
  /// Cumulative executed base quantity.
  executed_qty: Decimal,
  /// Optional cumulative base quantity alias (`cumQty`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cum_qty: Option<Decimal>,
  /// Cumulative executed quote notional value.
  cum_quote: Decimal,
  /// Order time-in-force policy.
  time_in_force: TimeInForce,
  /// Current order execution type.
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  order_type: OrderType,
  /// Whether the order is reduce-only.
  reduce_only: bool,
  /// Whether this is a close-position trigger order, when supplied by the endpoint.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  close_position: Option<bool>,
  /// Order direction (`BUY` or `SELL`).
  side: OrderSide,
  /// Position side (`BOTH`, `LONG`, or `SHORT`).
  position_side: PositionSide,
  /// Conditional trigger price (`"0"` when unset).
  stop_price: Decimal,
  /// Conditional reference price type (`MARK_PRICE` or `CONTRACT_PRICE`).
  working_type: WorkingType,
  /// Whether trigger mark-price protection is enabled.
  price_protect: bool,
  /// Original order type submitted by the client.
  orig_type: OrderType,
  /// BBO pegging mode (`""` normalizes to `None`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  peg_price_type: Option<PegPriceType>,
  /// Self-trade prevention mode (`""` normalizes to `None`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  stp_mode: Option<StpMode>,
  /// Optional trailing stop activation price.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  activate_price: Option<Decimal>,
  /// Optional trailing stop callback rate.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  price_rate: Option<Decimal>,
  /// Optional order creation timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  time: Option<TimestampMs>,
  /// Last state update timestamp in Unix milliseconds.
  update_time: TimestampMs,
  /// Optional update status emitted by chase / strategy modification endpoints (`SUCCESS` / `FAIL`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  update_status: Option<Utf8Bytes>,
  /// Optional failure error code returned on HTTP 200 strategy sanity check rejection (e.g. `-4142`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  failure_code: Option<ErrorCode>,
  /// Optional failure diagnostic message accompanying `failure_code`.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  failure_reason: Option<Utf8Bytes>,
}

/// Futures wallet balance entry returned by `GET /fapi/v3/balance`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountBalance {
  /// Account identifier alias.
  #[view(get(const = false))]
  account_alias: Utf8Bytes,
  /// Collateral asset ticker.
  asset: Asset,
  /// Total wallet balance.
  balance: Decimal,
  /// Cross-margin wallet balance.
  cross_wallet_balance: Decimal,
  /// Unrealized PnL across cross positions.
  cross_un_pnl: Decimal,
  /// Available balance for opening new orders.
  available_balance: Decimal,
  /// Maximum withdrawable amount.
  max_withdraw_amount: Decimal,
  /// Whether this asset is usable as margin in multi-assets mode.
  margin_available: bool,
  /// Last update timestamp in Unix milliseconds.
  update_time: TimestampMs,
}

/// Per-asset margin breakdown inside [`AccountInfo`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountAsset {
  /// Asset ticker.
  asset: Asset,
  /// Wallet balance.
  wallet_balance: Decimal,
  /// Unrealized profit and loss.
  unrealized_profit: Decimal,
  /// Total margin balance (`wallet_balance + unrealized_profit`).
  margin_balance: Decimal,
  /// Maintenance margin required.
  maint_margin: Decimal,
  /// Initial margin required at current mark prices.
  initial_margin: Decimal,
  /// Initial margin allocated to open positions.
  position_initial_margin: Decimal,
  /// Initial margin allocated to open orders.
  open_order_initial_margin: Decimal,
  /// Cross-margin wallet balance.
  cross_wallet_balance: Decimal,
  /// Unrealized PnL of cross positions.
  cross_un_pnl: Decimal,
  /// Available margin balance.
  available_balance: Decimal,
  /// Maximum withdrawable balance.
  max_withdraw_amount: Decimal,
  /// Whether this asset may serve as margin.
  margin_available: bool,
  /// Last update timestamp in Unix milliseconds.
  update_time: TimestampMs,
}

/// Per-symbol position summary inside [`AccountInfo`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountPosition {
  /// Futures symbol.
  symbol: Symbol,
  /// Initial margin required at current mark price.
  initial_margin: Decimal,
  /// Maintenance margin required.
  maint_margin: Decimal,
  /// Unrealized profit and loss.
  unrealized_profit: Decimal,
  /// Initial margin allocated to position.
  position_initial_margin: Decimal,
  /// Initial margin allocated to open orders.
  open_order_initial_margin: Decimal,
  /// Configured leverage multiplier (accepts string or integer on wire).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u32_str_or_num"))]
  leverage: u32,
  /// `true` for isolated margin, `false` for cross margin.
  isolated: bool,
  /// Average entry price.
  entry_price: Decimal,
  /// Maximum allowed notional at current leverage.
  max_notional: Decimal,
  /// Optional open bid order notional.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  bid_notional: Option<Decimal>,
  /// Optional open ask order notional.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  ask_notional: Option<Decimal>,
  /// Position side (`BOTH`, `LONG`, or `SHORT`).
  position_side: PositionSide,
  /// Signed position size (positive for long, negative for short).
  position_amt: Decimal,
  /// Last update timestamp in Unix milliseconds.
  update_time: TimestampMs,
}

/// Full Futures account summary returned by `GET /fapi/v3/accountWithJoinMargin`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountInfo {
  /// Account commission fee tier.
  fee_tier: u32,
  /// Whether trading is enabled.
  can_trade: bool,
  /// Whether deposits are enabled.
  can_deposit: bool,
  /// Whether withdrawals are enabled.
  can_withdraw: bool,
  /// Account update timestamp in Unix milliseconds.
  update_time: TimestampMs,
  /// Whether multi-assets margin mode is active.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  multi_assets_margin: Option<bool>,
  /// Total initial margin required across all assets (USD).
  total_initial_margin: Decimal,
  /// Total maintenance margin required across all assets (USD).
  total_maint_margin: Decimal,
  /// Total wallet balance (USD).
  total_wallet_balance: Decimal,
  /// Total unrealized PnL (USD).
  total_unrealized_profit: Decimal,
  /// Total margin balance (USD).
  total_margin_balance: Decimal,
  /// Total initial margin allocated to positions (USD).
  total_position_initial_margin: Decimal,
  /// Total initial margin allocated to open orders (USD).
  total_open_order_initial_margin: Decimal,
  /// Total cross wallet balance (USD).
  total_cross_wallet_balance: Decimal,
  /// Total unrealized PnL of cross positions (USD).
  total_cross_un_pnl: Decimal,
  /// Total available balance (USD).
  available_balance: Decimal,
  /// Maximum withdrawable amount (USD).
  max_withdraw_amount: Decimal,
  /// Per-asset collateral balances.
  #[view(get(const = false))]
  assets: ThinVec<AccountAsset>,
  /// Per-symbol position summaries.
  #[view(get(const = false))]
  positions: ThinVec<AccountPosition>,
}

/// Position risk snapshot returned by `GET /fapi/v3/positionRisk`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PositionRisk {
  /// Futures symbol.
  symbol: Symbol,
  /// Signed position quantity.
  position_amt: Decimal,
  /// Average entry price.
  entry_price: Decimal,
  /// Current mark price.
  mark_price: Decimal,
  /// Unrealized profit and loss (`unRealizedProfit`).
  #[cfg_attr(feature = "serde", serde(rename = "unRealizedProfit"))]
  unrealized_profit: Decimal,
  /// Estimated liquidation price.
  liquidation_price: Decimal,
  /// Configured leverage multiplier (accepts string or integer on wire).
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::u32_str_or_num"))]
  leverage: u32,
  /// Maximum position notional allowed at current leverage.
  max_notional_value: Decimal,
  /// Margin mode (`ISOLATED` / `isolated` or `CROSSED` / `cross`).
  margin_type: MarginType,
  /// Isolated margin allocated to this position.
  isolated_margin: Decimal,
  /// Whether isolated auto-add-margin is active (accepts `"true"`/`"false"` or boolean).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::bool_str_or_bool")
  )]
  is_auto_add_margin: bool,
  /// Position side (`BOTH`, `LONG`, or `SHORT`).
  position_side: PositionSide,
  /// Current position notional value.
  notional: Decimal,
  /// Isolated wallet balance.
  isolated_wallet: Decimal,
  /// Last update timestamp in Unix milliseconds.
  update_time: TimestampMs,
}

/// Executed account trade fill returned by `GET /fapi/v3/userTrades`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountTrade {
  /// Futures symbol.
  symbol: Symbol,
  /// Trade fill identifier.
  id: TradeId,
  /// Associated order identifier.
  order_id: OrderId,
  /// Order direction (`BUY` or `SELL`).
  side: OrderSide,
  /// Fill execution price.
  price: Decimal,
  /// Executed base quantity.
  qty: Decimal,
  /// Realized PnL from this fill.
  realized_pnl: Decimal,
  /// Margin asset used for this trade, when supplied by the venue.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  margin_asset: Option<Asset>,
  /// Executed quote notional value.
  quote_qty: Decimal,
  /// Trading commission paid.
  commission: Decimal,
  /// Commission asset ticker.
  commission_asset: Asset,
  /// Execution timestamp in Unix milliseconds.
  time: TimestampMs,
  /// Position side (`BOTH`, `LONG`, or `SHORT`).
  position_side: PositionSide,
  /// `true` if account was on the buy side.
  buyer: bool,
  /// `true` if account was the resting maker.
  maker: bool,
  /// Optional Aster Code builder fee paid on this fill.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  builder_fee: Option<Decimal>,
}

/// Ledger income or cashflow entry returned by `GET /fapi/v3/income` and `/fapi/v3/incomePage`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct IncomeRecord {
  /// Associated symbol (may be empty for non-symbol transfers).
  symbol: Symbol,
  /// Ledger event type (`FUNDING_FEE`, `REALIZED_PNL`, `COMMISSION`, `BUILDER_FEE`, etc.).
  income_type: IncomeType,
  /// Signed cashflow amount.
  income: Decimal,
  /// Asset ticker.
  asset: Asset,
  /// Additional server info label.
  #[view(get(const = false))]
  info: Utf8Bytes,
  /// Event timestamp in Unix milliseconds.
  time: TimestampMs,
  /// Unique ledger transaction identifier (accepts string or integer on wire).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::utf8_or_int"))]
  tran_id: Utf8Bytes,
  /// Optional associated trade ID (`""` normalizes to `None`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  trade_id: Option<Utf8Bytes>,
}

/// Paginated income history response returned by `GET /fapi/v3/incomePage`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct IncomePage {
  /// Total matching income records.
  total: u64,
  /// Current 1-based page number.
  page: u32,
  /// Page size limit.
  limit: u32,
  /// Whether additional pages exist.
  has_more: bool,
  /// Income records in this page.
  #[view(get(const = false))]
  rows: ThinVec<IncomeRecord>,
}

/// Single notional leverage bracket tier inside [`LeverageBracket`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LeverageBracketTier {
  /// Bracket tier index (`1`-based).
  bracket: u32,
  /// Maximum initial leverage allowed in this tier.
  initial_leverage: u32,
  /// Maximum notional value cap for this tier.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  notional_cap: Decimal,
  /// Minimum notional value floor for this tier.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  notional_floor: Decimal,
  /// Maintenance margin ratio for this tier.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  maint_margin_ratio: Decimal,
  /// Cumulative maintenance margin amount offset.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  cum: Decimal,
}

/// Per-symbol notional leverage bracket table returned by `GET /fapi/v3/leverageBrackets`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LeverageBracket {
  /// Futures symbol.
  symbol: Symbol,
  /// Optional user-specific notional limit coefficient.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  notional_coef: Option<Decimal>,
  /// Ordered bracket tiers.
  #[view(get(const = false))]
  brackets: ThinVec<LeverageBracketTier>,
}

/// Account maker/taker commission rates returned by `GET /fapi/v3/commissionRate` and Spot V3.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CommissionRate {
  /// Trading symbol.
  symbol: Symbol,
  /// Maker fee rate fraction.
  maker_commission_rate: Decimal,
  /// Taker fee rate fraction.
  taker_commission_rate: Decimal,
}

/// Market Maker Protection (MMP) configuration for `POST`/`GET`/`DELETE /fapi/v3/mmp`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MmpConfig {
  /// Futures symbol.
  symbol: Symbol,
  /// Rolling aggregation window in milliseconds.
  window_time_in_milliseconds: u64,
  /// Freeze duration in milliseconds once a threshold triggers.
  frozen_time_in_milliseconds: u64,
  /// Optional cumulative filled quantity threshold within `window_time_in_milliseconds`.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  qty_limit: Option<Decimal>,
  /// Optional cumulative filled notional value threshold within `window_time_in_milliseconds`.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  value_limit: Option<Decimal>,
  /// Optional net buy-minus-sell delta threshold within `window_time_in_milliseconds`.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  delta_limit: Option<Decimal>,
}

/// Response returned by `POST /fapi/v3/listenKey` and `POST /api/v3/listenKey`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ListenKeyResponse {
  /// Authenticated listen key for the private user data stream.
  listen_key: ListenKey,
}

/// Request payload for internal Futures <-> Spot wallet transfers
/// (`POST /fapi/v3/asset/wallet/transfer` and `POST /api/v3/asset/wallet/transfer`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WalletTransferRequest {
  /// Transfer amount.
  amount: Decimal,
  /// Asset ticker to transfer.
  asset: Asset,
  /// Client-assigned idempotent transfer identifier (`1..=63` chars, unique within 7 days).
  client_tran_id: ClientTranId,
  /// Transfer direction (`FUTURE_SPOT` or `SPOT_FUTURE`).
  kind_type: WalletTransferKind,
}

/// Response returned by `POST /fapi/v3/asset/wallet/transfer` and `POST /api/v3/asset/wallet/transfer`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WalletTransferResponse {
  /// Exchange-assigned transfer identifier.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(with = "crate::utils::serde::utf8_or_int"))]
  tran_id: Utf8Bytes,
  /// Transfer status string (for example, `"SUCCESS"`).
  #[view(get(const = false))]
  status: Utf8Bytes,
}
