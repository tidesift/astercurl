//! Public WebSocket market data stream event models (`aggTrade`, `markPriceUpdate`, `kline`,
//! `24hrMiniTicker`, `24hrTicker`, `bookTicker`, `forceOrder`, `depthUpdate`).

use std::boxed::Box;

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{KlineInterval, OrderSide, OrderStatus, OrderType, TimeInForce},
  ids::{AggTradeId, Symbol, TimestampMs, TradeId, UpdateId},
};

/// Aggregate trade push payload (`"e": "aggTrade"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAggTrade {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Trading symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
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
  /// Trade execution timestamp in Unix milliseconds (`T`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  trade_time: TimestampMs,
  /// `true` if buyer was maker (`m`).
  #[cfg_attr(feature = "serde", serde(rename = "m"))]
  is_buyer_maker: bool,
  /// Optional best-match indicator (`M`, Spot streams).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "M", default, skip_serializing_if = "Option::is_none")
  )]
  is_best_match: Option<bool>,
}

/// Mark price and funding rate update (`"e": "markPriceUpdate"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsMarkPrice {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Futures symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Current mark price (`p`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  mark_price: Decimal,
  /// Current index price (`i`).
  #[cfg_attr(feature = "serde", serde(rename = "i"))]
  index_price: Decimal,
  /// Estimated settlement price (`P`).
  #[cfg_attr(feature = "serde", serde(rename = "P"))]
  estimated_settle_price: Decimal,
  /// Current funding rate (`r`).
  #[cfg_attr(feature = "serde", serde(rename = "r"))]
  funding_rate: Decimal,
  /// Next funding settlement timestamp in Unix milliseconds (`T`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  next_funding_time: TimestampMs,
}

/// Nested candlestick bar details inside [`WsKline`] (`k`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsKlineData {
  /// Bar start timestamp in Unix milliseconds (`t`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  start_time: TimestampMs,
  /// Bar close timestamp in Unix milliseconds (`T`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  close_time: TimestampMs,
  /// Trading symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Candlestick interval (`i`).
  #[cfg_attr(feature = "serde", serde(rename = "i"))]
  interval: KlineInterval,
  /// First trade ID in this bar (`f`).
  #[cfg_attr(feature = "serde", serde(rename = "f"))]
  first_trade_id: TradeId,
  /// Last trade ID in this bar (`L`).
  #[cfg_attr(feature = "serde", serde(rename = "L"))]
  last_trade_id: TradeId,
  /// Opening price (`o`).
  #[cfg_attr(feature = "serde", serde(rename = "o"))]
  open: Decimal,
  /// Closing price (`c`).
  #[cfg_attr(feature = "serde", serde(rename = "c"))]
  close: Decimal,
  /// Highest price (`h`).
  #[cfg_attr(feature = "serde", serde(rename = "h"))]
  high: Decimal,
  /// Lowest price (`l`).
  #[cfg_attr(feature = "serde", serde(rename = "l"))]
  low: Decimal,
  /// Base asset trading volume (`v`).
  #[cfg_attr(feature = "serde", serde(rename = "v"))]
  volume: Decimal,
  /// Number of trades (`n`).
  #[cfg_attr(feature = "serde", serde(rename = "n"))]
  number_of_trades: u64,
  /// `true` once the kline interval has closed (`x`).
  #[cfg_attr(feature = "serde", serde(rename = "x"))]
  is_closed: bool,
  /// Quote asset trading volume (`q`).
  #[cfg_attr(feature = "serde", serde(rename = "q"))]
  quote_volume: Decimal,
  /// Taker buy base asset volume (`V`).
  #[cfg_attr(feature = "serde", serde(rename = "V"))]
  taker_buy_base_volume: Decimal,
  /// Taker buy quote asset volume (`Q`).
  #[cfg_attr(feature = "serde", serde(rename = "Q"))]
  taker_buy_quote_volume: Decimal,
  /// Reserved unused field (`B`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(rename = "B", default, skip_serializing_if = "Option::is_none")
  )]
  ignore: Option<Utf8Bytes>,
}

/// Candlestick stream event (`"e": "kline"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsKline {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Trading symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Nested candlestick bar payload (`k`).
  #[cfg_attr(feature = "serde", serde(rename = "k"))]
  kline: WsKlineData,
}

/// 24-hour rolling mini-ticker event (`"e": "24hrMiniTicker"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsMiniTicker {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Trading symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Latest close price (`c`).
  #[cfg_attr(feature = "serde", serde(rename = "c"))]
  close: Decimal,
  /// Open price 24 hours ago (`o`).
  #[cfg_attr(feature = "serde", serde(rename = "o"))]
  open: Decimal,
  /// 24-hour high price (`h`).
  #[cfg_attr(feature = "serde", serde(rename = "h"))]
  high: Decimal,
  /// 24-hour low price (`l`).
  #[cfg_attr(feature = "serde", serde(rename = "l"))]
  low: Decimal,
  /// 24-hour base asset volume (`v`).
  #[cfg_attr(feature = "serde", serde(rename = "v"))]
  volume: Decimal,
  /// 24-hour quote asset volume (`q`).
  #[cfg_attr(feature = "serde", serde(rename = "q"))]
  quote_volume: Decimal,
}

/// 24-hour full rolling ticker event (`"e": "24hrTicker"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsTicker {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Trading symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Absolute 24-hour price change (`p`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  price_change: Decimal,
  /// Percentage 24-hour price change (`P`).
  #[cfg_attr(feature = "serde", serde(rename = "P"))]
  price_change_percent: Decimal,
  /// 24-hour weighted average price (`w`).
  #[cfg_attr(feature = "serde", serde(rename = "w"))]
  weighted_avg_price: Decimal,
  /// Latest close price (`c`).
  #[cfg_attr(feature = "serde", serde(rename = "c"))]
  last_price: Decimal,
  /// Latest trade quantity (`Q`).
  #[cfg_attr(feature = "serde", serde(rename = "Q"))]
  last_qty: Decimal,
  /// Opening price 24 hours ago (`o`).
  #[cfg_attr(feature = "serde", serde(rename = "o"))]
  open_price: Decimal,
  /// 24-hour high price (`h`).
  #[cfg_attr(feature = "serde", serde(rename = "h"))]
  high_price: Decimal,
  /// 24-hour low price (`l`).
  #[cfg_attr(feature = "serde", serde(rename = "l"))]
  low_price: Decimal,
  /// 24-hour base asset volume (`v`).
  #[cfg_attr(feature = "serde", serde(rename = "v"))]
  volume: Decimal,
  /// 24-hour quote asset volume (`q`).
  #[cfg_attr(feature = "serde", serde(rename = "q"))]
  quote_volume: Decimal,
  /// Statistics window open time in Unix milliseconds (`O`).
  #[cfg_attr(feature = "serde", serde(rename = "O"))]
  open_time: TimestampMs,
  /// Statistics window close time in Unix milliseconds (`C`).
  #[cfg_attr(feature = "serde", serde(rename = "C"))]
  close_time: TimestampMs,
  /// First trade ID in window (`F`).
  #[cfg_attr(feature = "serde", serde(rename = "F"))]
  first_trade_id: TradeId,
  /// Last trade ID in window (`L`).
  #[cfg_attr(feature = "serde", serde(rename = "L"))]
  last_trade_id: TradeId,
  /// Total number of trades (`n`).
  #[cfg_attr(feature = "serde", serde(rename = "n"))]
  count: u64,
}

/// Real-time best bid/ask ticker event (`"e": "bookTicker"`).
///
/// **Live-verified wire quirk:** AsterDEX Spot WebSocket `/ws/<symbol>@bookTicker` emits
/// `"e": "bookTicker"`, `"E"`, and `"T"` alongside `"u"`, matching Futures V3 uniformly.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsBookTicker {
  /// Monotonic order book update ID (`u`).
  #[cfg_attr(feature = "serde", serde(rename = "u"))]
  update_id: UpdateId,
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "E", default, skip_serializing_if = "Option::is_none")
  )]
  event_time: Option<TimestampMs>,
  /// Transaction timestamp in Unix milliseconds (`T`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "T", default, skip_serializing_if = "Option::is_none")
  )]
  transaction_time: Option<TimestampMs>,
  /// Trading symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Best bid price (`b`).
  #[cfg_attr(feature = "serde", serde(rename = "b"))]
  best_bid_price: Decimal,
  /// Best bid quantity (`B`).
  #[cfg_attr(feature = "serde", serde(rename = "B"))]
  best_bid_qty: Decimal,
  /// Best ask price (`a`).
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  best_ask_price: Decimal,
  /// Best ask quantity (`A`).
  #[cfg_attr(feature = "serde", serde(rename = "A"))]
  best_ask_qty: Decimal,
}

/// Liquidation order details nested inside [`WsForceOrder`] (`o`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsForceOrderData {
  /// Futures symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Liquidation side (`S`).
  #[cfg_attr(feature = "serde", serde(rename = "S"))]
  side: OrderSide,
  /// Order type (`o`).
  #[cfg_attr(feature = "serde", serde(rename = "o"))]
  order_type: OrderType,
  /// Time-in-force policy (`f`).
  #[cfg_attr(feature = "serde", serde(rename = "f"))]
  time_in_force: TimeInForce,
  /// Original liquidation quantity (`q`).
  #[cfg_attr(feature = "serde", serde(rename = "q"))]
  orig_qty: Decimal,
  /// Liquidation price (`p`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  price: Decimal,
  /// Average execution price (`ap`).
  #[cfg_attr(feature = "serde", serde(rename = "ap"))]
  avg_price: Decimal,
  /// Order lifecycle status (`X`).
  #[cfg_attr(feature = "serde", serde(rename = "X"))]
  status: OrderStatus,
  /// Last filled quantity (`l`).
  #[cfg_attr(feature = "serde", serde(rename = "l"))]
  last_filled_qty: Decimal,
  /// Cumulative filled quantity (`z`).
  #[cfg_attr(feature = "serde", serde(rename = "z"))]
  accumulated_filled_qty: Decimal,
  /// Trade timestamp in Unix milliseconds (`T`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  trade_time: TimestampMs,
}

/// Forced liquidation order push event (`"e": "forceOrder"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsForceOrder {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Liquidation order details (`o`).
  #[cfg_attr(feature = "serde", serde(rename = "o"))]
  order: WsForceOrderData,
}

/// Incremental L2 order book depth event (`"e": "depthUpdate"`, `b` and `a` fields).
///
/// On Futures V3, consecutive frames satisfy `next.prev_final_update_id == Some(prev.final_update_id)`
/// (`pu == prev.u`), verified via [`WsDepthUpdate::chains_after`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsDepthUpdate {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Transaction timestamp in Unix milliseconds (`T`, present on Futures V3).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "T", default, skip_serializing_if = "Option::is_none")
  )]
  transaction_time: Option<TimestampMs>,
  /// Trading symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// First update ID in this delta (`U`).
  #[cfg_attr(feature = "serde", serde(rename = "U"))]
  first_update_id: UpdateId,
  /// Final update ID in this delta (`u`).
  #[cfg_attr(feature = "serde", serde(rename = "u"))]
  final_update_id: UpdateId,
  /// Final update ID of the immediately preceding depth event (`pu`, Futures V3 chaining key).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "pu", default, skip_serializing_if = "Option::is_none")
  )]
  prev_final_update_id: Option<UpdateId>,
  /// Updated bid `[price, quantity]` levels (`b`; zero quantity deletes the level).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(rename = "b"))]
  bids: ThinVec<[Decimal; 2]>,
  /// Updated ask `[price, quantity]` levels (`a`; zero quantity deletes the level).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  asks: ThinVec<[Decimal; 2]>,
}

impl WsDepthUpdate {
  /// Returns `true` if `self.prev_final_update_id == Some(prev_u)` (strict Futures L2 chain rule).
  #[inline]
  pub const fn chains_after(&self, prev_u: UpdateId) -> bool {
    match self.prev_final_update_id {
      Some(pu) => pu.get() == prev_u.get(),
      None => false,
    }
  }
}

/// Spot limited-depth order book event (`"e": "depthUpdate"`, `bids` and `asks` fields).
///
/// Limited-depth events contain the requested top levels and are distinct from incremental
/// updates. They must not be applied as changes to a full local book.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsSpotPartialDepth {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Transaction timestamp in Unix milliseconds (`T`), when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "T", default, skip_serializing_if = "Option::is_none")
  )]
  transaction_time: Option<TimestampMs>,
  /// Trading symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// First update identifier (`U`).
  #[cfg_attr(feature = "serde", serde(rename = "U"))]
  first_update_id: UpdateId,
  /// Final update identifier (`u`).
  #[cfg_attr(feature = "serde", serde(rename = "u"))]
  final_update_id: UpdateId,
  /// Final update identifier of the previous event (`pu`), when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "pu", default, skip_serializing_if = "Option::is_none")
  )]
  prev_final_update_id: Option<UpdateId>,
  /// Limited bid levels as `[price, quantity]` pairs (`bids`).
  #[view(get(const = false))]
  bids: ThinVec<[Decimal; 2]>,
  /// Limited ask levels as `[price, quantity]` pairs (`asks`).
  #[view(get(const = false))]
  asks: ThinVec<[Decimal; 2]>,
}

/// Public low-latency trade event (`"e": "tradepro"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsPublicTradePro {
  /// Event timestamp in Unix milliseconds (`E`).
  #[cfg_attr(feature = "serde", serde(rename = "E"))]
  event_time: TimestampMs,
  /// Transaction timestamp in Unix milliseconds (`T`), when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "T", default, skip_serializing_if = "Option::is_none")
  )]
  transaction_time: Option<TimestampMs>,
  /// Trading symbol (`s`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Trade identifier (`t`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  trade_id: TradeId,
  /// Trade price (`p`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  price: Decimal,
  /// Trade quantity (`q`).
  #[cfg_attr(feature = "serde", serde(rename = "q"))]
  quantity: Decimal,
  /// Transaction hash (`h`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(rename = "h"))]
  transaction_hash: Utf8Bytes,
  /// Participant strings (`m`), ordered taker then maker in the documented response.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(rename = "m"))]
  participants: ThinVec<Utf8Bytes>,
}

/// Discriminated union of all AsterDEX public market data WebSocket events (`"e"` tag).
///
/// Deserializes seamlessly from raw `/ws/<stream>` frames, combined `/stream` envelopes
/// (`WsCombinedEnvelope<WsMarketEvent>`), `!arr` arrays (`ThinVec<WsMarketEvent>`), and
/// `serde_json::Value` regardless of JSON key ordering.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "e"))]
#[non_exhaustive]
pub enum WsMarketEvent {
  /// Aggregate trade (`"aggTrade"`).
  #[cfg_attr(feature = "serde", serde(rename = "aggTrade"))]
  AggTrade(WsAggTrade),
  /// Mark price and funding update (`"markPriceUpdate"`).
  #[cfg_attr(feature = "serde", serde(rename = "markPriceUpdate"))]
  MarkPrice(WsMarkPrice),
  /// Candlestick / kline update (`"kline"`).
  #[cfg_attr(feature = "serde", serde(rename = "kline"))]
  Kline(Box<WsKline>),
  /// 24-hour mini ticker (`"24hrMiniTicker"`).
  #[cfg_attr(feature = "serde", serde(rename = "24hrMiniTicker"))]
  MiniTicker(WsMiniTicker),
  /// 24-hour full ticker (`"24hrTicker"`).
  #[cfg_attr(feature = "serde", serde(rename = "24hrTicker"))]
  Ticker(Box<WsTicker>),
  /// Best bid/ask book ticker (`"bookTicker"`).
  #[cfg_attr(feature = "serde", serde(rename = "bookTicker"))]
  BookTicker(WsBookTicker),
  /// Forced liquidation order (`"forceOrder"`).
  #[cfg_attr(feature = "serde", serde(rename = "forceOrder"))]
  ForceOrder(Box<WsForceOrder>),
  /// Incremental L2 depth update (`"depthUpdate"`, `b` and `a` fields).
  #[cfg_attr(feature = "serde", serde(rename = "depthUpdate"))]
  DepthUpdate(WsDepthUpdate),
  /// Spot limited-depth update (`"depthUpdate"`, `bids` and `asks` fields).
  #[cfg_attr(feature = "serde", serde(rename = "depthUpdate"))]
  SpotPartialDepth(WsSpotPartialDepth),
  /// Public trade with transaction hash and participants (`"tradepro"`).
  #[cfg_attr(feature = "serde", serde(rename = "tradepro"))]
  TradePro(WsPublicTradePro),
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for WsMarketEvent {
  fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
  where
    D: serde::Deserializer<'de>,
  {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum DepthWire {
      Incremental(WsDepthUpdate),
      SpotPartial(WsSpotPartialDepth),
    }

    #[derive(Deserialize)]
    #[serde(tag = "e")]
    enum Wire {
      #[serde(rename = "aggTrade")]
      AggTrade(WsAggTrade),
      #[serde(rename = "markPriceUpdate")]
      MarkPrice(WsMarkPrice),
      #[serde(rename = "kline")]
      Kline(Box<WsKline>),
      #[serde(rename = "24hrMiniTicker")]
      MiniTicker(WsMiniTicker),
      #[serde(rename = "24hrTicker")]
      Ticker(Box<WsTicker>),
      #[serde(rename = "bookTicker")]
      BookTicker(WsBookTicker),
      #[serde(rename = "forceOrder")]
      ForceOrder(Box<WsForceOrder>),
      #[serde(rename = "depthUpdate")]
      Depth(DepthWire),
      #[serde(rename = "tradepro")]
      TradePro(WsPublicTradePro),
    }

    Ok(match Wire::deserialize(deserializer)? {
      Wire::AggTrade(value) => Self::AggTrade(value),
      Wire::MarkPrice(value) => Self::MarkPrice(value),
      Wire::Kline(value) => Self::Kline(value),
      Wire::MiniTicker(value) => Self::MiniTicker(value),
      Wire::Ticker(value) => Self::Ticker(value),
      Wire::BookTicker(value) => Self::BookTicker(value),
      Wire::ForceOrder(value) => Self::ForceOrder(value),
      Wire::Depth(DepthWire::Incremental(value)) => Self::DepthUpdate(value),
      Wire::Depth(DepthWire::SpotPartial(value)) => Self::SpotPartialDepth(value),
      Wire::TradePro(value) => Self::TradePro(value),
    })
  }
}

#[cfg(all(test, feature = "serde"))]
mod tests;
