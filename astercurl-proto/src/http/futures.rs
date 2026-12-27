//! Futures V3 (`/fapi/v3/*`) public market data, orders, batch orders, Chase, Strategy, Guarded
//! Cancel, MMP, account, wallet transfer, and listen-key REST operations.

use std::vec::Vec;

use astercurl_types::{
  AggTradeId, ApiError, ClientOrderId, ClientTranId, Empty, ErrorCode, IncomeType,
  InvalidBuilderFeeError, InvalidClientOrderIdError, InvalidClientTranIdError, KlineInterval,
  OrderId, Symbol, ThinVec, TimestampMs, TradeId, Utf8Bytes,
  rest::{
    builder::MAX_FUTURES_BUILDER_FEE_RATE,
    futures::{
      AccountBalance, AccountInfo, AccountTrade, AggTrade, AssetLogo, BookTicker,
      ChaseOrderRequest, CommissionRate, ExchangeInfo, FundingInfo, FundingRateRecord,
      GuardedCancelOrderRequest, IncomePage, IncomeRecord, IndexReferences, Kline, LeverageBracket,
      ListenKeyResponse, MmpConfig, ModifyOrderRequest, NewOrderRequest, OrderBook, OrderResponse,
      PositionRisk, PremiumIndex, PriceTicker, PublicTrade, RemainingNotional, ServerTime,
      StrategyOrderRequest, Ticker24hr, UpdateChaseRequest, WalletTransferRequest,
      WalletTransferResponse,
    },
  },
};
use serde::{Deserialize, Serialize};
use tidecurl_utils::{
  EncodedBody, HttpMethod, JsonCodec, JsonError, QueryBuilder,
  http::{is_success_status, trim_ascii_whitespace},
  utf8_from_string,
};
use vitrina::View;

use crate::{
  error::{ApiErrorResponse, DecodeError, EncodeError},
  http::operation::{
    AuthRequirement, EncodedRequest, HttpOperation, decode_aster_empty, decode_aster_response,
  },
  network::{EndpointHost, MAX_BATCH_ORDERS},
};

mod batch;

pub use batch::{BatchOrderResponse, BatchOrderResult, BatchUnknownReason, UnknownBatchOrder};

fn futures_depth_weight(limit: Option<u32>) -> u32 {
  match limit.unwrap_or(500) {
    0..=50 => 2,
    51..=100 => 5,
    101..=500 => 10,
    _ => 20,
  }
}

fn futures_klines_weight(limit: Option<u32>) -> u32 {
  match limit.unwrap_or(500) {
    0..=99 => 1,
    100..=499 => 2,
    500..=1_000 => 5,
    _ => 10,
  }
}

fn validate_futures_order(req: &NewOrderRequest) -> Result<(), EncodeError> {
  if let Some(cid) = req.new_client_order_id()
    && !cid.is_valid()
  {
    return Err(EncodeError::InvalidClientOrderId(
      InvalidClientOrderIdError::new(),
    ));
  }
  if let Some(fee_rate) = req.fee_rate()
    && (fee_rate.is_negative() || fee_rate > MAX_FUTURES_BUILDER_FEE_RATE)
  {
    return Err(EncodeError::InvalidBuilderFee(InvalidBuilderFeeError::new(
      fee_rate,
      MAX_FUTURES_BUILDER_FEE_RATE,
    )));
  }
  Ok(())
}

fn decode_mmp_empty<C: JsonCodec>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<Empty, DecodeError> {
  if !is_success_status(status) {
    return decode_aster_empty(status, body, codec);
  }
  let trimmed = trim_ascii_whitespace(body);
  if trimmed.is_empty()
    || trimmed == b"true"
    || trimmed == b"null"
    || matches!(trimmed, [b'{', inner @ .., b'}'] if trim_ascii_whitespace(inner).is_empty())
  {
    return Ok(Empty);
  }
  if let Ok(ack) = codec.decode_slice::<StatusAck>(trimmed)
    && ack.code.get() < 0
  {
    return Err(DecodeError::Api(ApiErrorResponse::new(
      status,
      ApiError::new(ack.code, ack.msg),
    )));
  }
  Err(DecodeError::Json(JsonError::new(
    "unrecognized MMP acknowledgement",
  )))
}

/// Generic `{ "code": 200, "msg": "..." }` status acknowledgement returned by bulk-cancel
/// endpoints (`DELETE /fapi/v3/allOpenOrders`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, View)]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
pub struct StatusAck {
  /// Status code (typically `200`).
  #[serde(deserialize_with = "deserialize_status_code")]
  code: ErrorCode,
  /// Server diagnostic status text.
  #[view(new(into), get(const = false))]
  msg: Utf8Bytes,
}

fn deserialize_status_code<'de, D: serde::Deserializer<'de>>(
  deserializer: D,
) -> Result<ErrorCode, D::Error> {
  #[derive(Deserialize)]
  #[serde(untagged)]
  enum Code {
    Number(i32),
    String(std::string::String),
  }

  let code = match Code::deserialize(deserializer)? {
    Code::Number(code) => code,
    Code::String(code) => code.parse().map_err(serde::de::Error::custom)?,
  };
  Ok(ErrorCode::new(code))
}

/// `GET /fapi/v3/ping` — Futures V3 connectivity check.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct Ping;

impl HttpOperation for Ping {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/fapi/v3/ping"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_empty(status, body, codec)
  }
}

/// `GET /fapi/v3/time` — Futures V3 server clock.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetServerTime;

impl HttpOperation for GetServerTime {
  type Response = ServerTime;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/fapi/v3/time"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/exchangeInfo` — Futures V3 exchange metadata and symbol filters.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetExchangeInfo;

impl HttpOperation for GetExchangeInfo {
  type Response = ExchangeInfo;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/fapi/v3/exchangeInfo"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/depth` — Futures L2 order book snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetDepth {
  /// Futures symbol.
  symbol: Symbol,
  /// Optional depth limit (`5`, `10`, `20`, `50`, `100`, `500`, `1000`).
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetDepth {
  type Response = OrderBook;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    if let Some(limit) = self.limit {
      q.push_u64("limit", u64::from(limit));
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/depth")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      futures_depth_weight(self.limit),
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/trades` — recent public Futures trades.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetTrades {
  /// Futures symbol.
  symbol: Symbol,
  /// Optional trade limit (default `500`, max `1000`).
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetTrades {
  type Response = ThinVec<PublicTrade>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    if let Some(limit) = self.limit {
      q.push_u64("limit", u64::from(limit));
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/trades")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/aggTrades` — compressed Futures aggregate trades.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetAggTrades {
  /// Futures symbol.
  symbol: Symbol,
  /// Optional inclusive starting aggregate trade ID.
  #[view(option, default(value = None))]
  from_id: Option<AggTradeId>,
  /// Optional start timestamp (Unix ms).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional end timestamp (Unix ms).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional result limit (default `500`, max `1000`).
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetAggTrades {
  type Response = ThinVec<AggTrade>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    if let Some(from_id) = self.from_id {
      q.push_i64("fromId", from_id.get());
    }
    if let Some(start) = self.start_time {
      q.push_i64("startTime", start.as_millis());
    }
    if let Some(end) = self.end_time {
      q.push_i64("endTime", end.as_millis());
    }
    if let Some(limit) = self.limit {
      q.push_u64("limit", u64::from(limit));
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/aggTrades")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      20,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/klines` — Futures candlestick bars.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetKlines {
  /// Futures symbol.
  symbol: Symbol,
  /// Candlestick interval.
  interval: KlineInterval,
  /// Optional start timestamp (Unix ms).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional end timestamp (Unix ms).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional bar limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetKlines {
  type Response = ThinVec<Kline>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    q.push_str("interval", self.interval.as_str());
    if let Some(start) = self.start_time {
      q.push_i64("startTime", start.as_millis());
    }
    if let Some(end) = self.end_time {
      q.push_i64("endTime", end.as_millis());
    }
    if let Some(limit) = self.limit {
      q.push_u64("limit", u64::from(limit));
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/klines")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      futures_klines_weight(self.limit),
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/indexPriceKlines` — oracle index price candlestick bars.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetIndexPriceKlines {
  /// Underlying pair (for example, `BTCUSDT`).
  pair: Symbol,
  /// Candlestick interval.
  interval: KlineInterval,
  /// Optional start timestamp (Unix ms).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional end timestamp (Unix ms).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional bar limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetIndexPriceKlines {
  type Response = ThinVec<Kline>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("pair", self.pair.as_str());
    q.push_str("interval", self.interval.as_str());
    if let Some(start) = self.start_time {
      q.push_i64("startTime", start.as_millis());
    }
    if let Some(end) = self.end_time {
      q.push_i64("endTime", end.as_millis());
    }
    if let Some(limit) = self.limit {
      q.push_u64("limit", u64::from(limit));
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/indexPriceKlines")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      futures_klines_weight(self.limit),
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/markPriceKlines` — mark price candlestick bars.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetMarkPriceKlines {
  /// Futures symbol.
  symbol: Symbol,
  /// Candlestick interval.
  interval: KlineInterval,
  /// Optional start timestamp (Unix ms).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional end timestamp (Unix ms).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional bar limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetMarkPriceKlines {
  type Response = ThinVec<Kline>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    q.push_str("interval", self.interval.as_str());
    if let Some(start) = self.start_time {
      q.push_i64("startTime", start.as_millis());
    }
    if let Some(end) = self.end_time {
      q.push_i64("endTime", end.as_millis());
    }
    if let Some(limit) = self.limit {
      q.push_u64("limit", u64::from(limit));
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/markPriceKlines")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      futures_klines_weight(self.limit),
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/premiumIndex?symbol=...` — mark/index price and funding snapshot for one symbol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetPremiumIndex {
  /// Futures symbol.
  symbol: Symbol,
}

impl HttpOperation for GetPremiumIndex {
  type Response = PremiumIndex;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/premiumIndex")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/premiumIndex` — mark/index price and funding snapshots for all symbols.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetAllPremiumIndexes;

impl HttpOperation for GetAllPremiumIndexes {
  type Response = ThinVec<PremiumIndex>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/fapi/v3/premiumIndex"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      10,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/fundingRate` — historical funding rate settlements.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetFundingRate {
  /// Optional futures symbol filter.
  #[view(option, default(value = None))]
  symbol: Option<Symbol>,
  /// Optional start timestamp (Unix ms).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional end timestamp (Unix ms).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional record limit (default `100`, max `1000`).
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetFundingRate {
  type Response = ThinVec<FundingRateRecord>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    if let Some(symbol) = &self.symbol {
      q.push_str("symbol", symbol.as_str());
    }
    if let Some(start) = self.start_time {
      q.push_i64("startTime", start.as_millis());
    }
    if let Some(end) = self.end_time {
      q.push_i64("endTime", end.as_millis());
    }
    if let Some(limit) = self.limit {
      q.push_u64("limit", u64::from(limit));
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/fundingRate")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/fundingInfo` — per-symbol funding interval and fee cap/floor parameters.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetFundingInfo;

impl HttpOperation for GetFundingInfo {
  type Response = ThinVec<FundingInfo>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/fapi/v3/fundingInfo"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/ticker/24hr?symbol=...` — 24-hour rolling statistics for one symbol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetTicker24hr {
  /// Futures symbol.
  symbol: Symbol,
}

impl HttpOperation for GetTicker24hr {
  type Response = Ticker24hr;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/ticker/24hr")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/ticker/24hr` — 24-hour rolling statistics for all symbols.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetAllTickers24hr;

impl HttpOperation for GetAllTickers24hr {
  type Response = ThinVec<Ticker24hr>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/fapi/v3/ticker/24hr"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      40,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/ticker/price?symbol=...` — latest trade price for one Futures symbol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetPriceTicker {
  /// Futures symbol.
  symbol: Symbol,
}

impl HttpOperation for GetPriceTicker {
  type Response = PriceTicker;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/ticker/price")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/ticker/price` — latest trade prices for all Futures symbols.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetAllPriceTickers;

impl HttpOperation for GetAllPriceTickers {
  type Response = ThinVec<PriceTicker>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/fapi/v3/ticker/price"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      2,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/ticker/bookTicker?symbol=...` — best bid/ask for one Futures symbol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetBookTicker {
  /// Futures symbol.
  symbol: Symbol,
}

impl HttpOperation for GetBookTicker {
  type Response = BookTicker;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/ticker/bookTicker")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/ticker/bookTicker` — best bid/ask for all Futures symbols.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetAllBookTickers;

impl HttpOperation for GetAllBookTickers {
  type Response = ThinVec<BookTicker>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/fapi/v3/ticker/bookTicker"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      2,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/indexreferences` — oracle index price constituent venues for a symbol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetIndexReferences {
  /// Futures symbol.
  symbol: Symbol,
}

impl HttpOperation for GetIndexReferences {
  type Response = IndexReferences;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/indexreferences")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/remainingOpenableNotionalValue` — remaining openable OI notional headroom
/// for a symbol at the specified leverage tier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetRemainingNotional {
  /// Futures symbol.
  symbol: Symbol,
  /// Positive integer leverage tier (mandatory on AsterDEX V3).
  leverage: u32,
}

impl HttpOperation for GetRemainingNotional {
  type Response = RemainingNotional;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.leverage == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "leverage must be greater than zero",
      )));
    }
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    q.push_u64("leverage", u64::from(self.leverage));
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/remainingOpenableNotionalValue")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      50,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/common/asset/all-asset-logo` — public icon URLs for listed assets.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetAllAssetLogos;

impl HttpOperation for GetAllAssetLogos {
  type Response = ThinVec<AssetLogo>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/fapi/v3/common/asset/all-asset-logo"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `POST /fapi/v3/order` — places a single Futures V3 order.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PlaceOrder {
  /// Futures order request parameters.
  request: NewOrderRequest,
}

impl HttpOperation for PlaceOrder {
  type Response = OrderResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let req = &self.request;
    validate_futures_order(req)?;
    let mut q = QueryBuilder::new();
    q.push_str("symbol", req.symbol().as_str());
    q.push_str("side", req.side().as_str());
    q.push_str("type", req.order_type().as_str());
    if let Some(ps) = req.position_side() {
      q.push_str("positionSide", ps.as_str());
    }
    if let Some(tif) = req.time_in_force() {
      q.push_str("timeInForce", tif.as_str());
    }
    if let Some(qty) = req.quantity() {
      q.push_display("quantity", qty);
    }
    if let Some(ro) = req.reduce_only() {
      q.push_bool("reduceOnly", ro);
    }
    if let Some(price) = req.price() {
      q.push_display("price", price);
    }
    if let Some(cid) = req.new_client_order_id() {
      q.push_str("newClientOrderId", cid.as_str());
    }
    if let Some(sp) = req.stop_price() {
      q.push_display("stopPrice", sp);
    }
    if let Some(cp) = req.close_position() {
      q.push_bool("closePosition", cp);
    }
    if let Some(ap) = req.activation_price() {
      q.push_display("activationPrice", ap);
    }
    if let Some(cr) = req.callback_rate() {
      q.push_display("callbackRate", cr);
    }
    if let Some(wt) = req.working_type() {
      q.push_str("workingType", wt.as_str());
    }
    if let Some(pp) = req.price_protect() {
      q.push_str("priceProtect", if pp { "TRUE" } else { "FALSE" });
    }
    if let Some(rt) = req.new_order_resp_type() {
      q.push_str("newOrderRespType", rt.as_str());
    }
    if let Some(peg) = req.peg_price_type() {
      q.push_str("pegPriceType", peg.as_str());
    }
    if let Some(stp) = req.stp_mode() {
      q.push_str("stpMode", stp.as_str());
    }
    if let Some(builder) = req.builder() {
      q.push_str("builder", builder.as_str());
    }
    if let Some(fee_rate) = req.fee_rate() {
      q.push_display("feeRate", fee_rate);
    }
    if let Some(win) = req.nonce_window() {
      q.push_u16("nonceWindow", win.as_millis());
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/order"),
      EncodedBody::FormUrlEncoded(q.into_query().into_bytes()),
      AuthRequirement::AgentSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `POST /fapi/v3/batchOrders` — places `1..=5` Futures V3 orders in a single signed request.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PlaceBatchOrders {
  /// Constituent order legs (`1..=5`).
  #[view(get(const = false))]
  orders: Vec<NewOrderRequest>,
}

impl HttpOperation for PlaceBatchOrders {
  type Response = BatchOrderResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let count = self.orders.len();
    if count == 0 || count > MAX_BATCH_ORDERS {
      return Err(EncodeError::InvalidBatchSize {
        actual: count,
        max: MAX_BATCH_ORDERS,
      });
    }
    for leg in &self.orders {
      validate_futures_order(leg)?;
    }
    let nonce_window = self.orders[0].nonce_window();
    if self
      .orders
      .iter()
      .any(|leg| leg.nonce_window() != nonce_window)
    {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "all batch orders must specify the same nonceWindow, or all omit it",
      )));
    }
    let wire_orders: Vec<_> = self.orders.iter().map(batch::WireOrder).collect();
    let json = codec.encode_vec(&wire_orders)?;
    let json_str = core::str::from_utf8(&json).map_err(|_| {
      EncodeError::InvalidParameter(Utf8Bytes::from_static("JSON codec returned non-UTF-8"))
    })?;
    let mut q = QueryBuilder::new();
    q.push_str("batchOrders", json_str);
    if let Some(window) = nonce_window {
      q.push_u16("nonceWindow", window.as_millis());
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/batchOrders"),
      EncodedBody::FormUrlEncoded(q.into_query().into_bytes()),
      AuthRequirement::AgentSigned,
      5,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    batch::decode(&self.orders, status, body, codec)
  }
}

/// `PUT /fapi/v3/order` — modifies an active resting Futures limit order.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct ModifyOrder {
  /// Order modification payload.
  request: ModifyOrderRequest,
}

impl HttpOperation for ModifyOrder {
  type Response = OrderResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let req = &self.request;
    if req.order_id().is_none() && req.orig_client_order_id().is_none() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "orderId or origClientOrderId is required",
      )));
    }
    let mut q = QueryBuilder::new();
    q.push_str("symbol", req.symbol().as_str());
    q.push_str("side", req.side().as_str());
    q.push_display("quantity", req.quantity());
    q.push_display("price", req.price());
    if let Some(id) = req.order_id() {
      q.push_i64("orderId", id.get());
    }
    if let Some(cid) = req.orig_client_order_id() {
      q.push_str("origClientOrderId", cid.as_str());
    }
    if let Some(win) = req.nonce_window() {
      q.push_u16("nonceWindow", win.as_millis());
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Put,
      Utf8Bytes::from_static("/fapi/v3/order"),
      EncodedBody::FormUrlEncoded(q.into_query().into_bytes()),
      AuthRequirement::AgentSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/order` — queries a Futures order by `order_id` or `orig_client_order_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct QueryOrder {
  /// Futures symbol.
  symbol: Symbol,
  /// Optional exchange order ID.
  #[view(option, default(value = None))]
  order_id: Option<OrderId>,
  /// Optional original client order ID.
  #[view(option, default(value = None))]
  orig_client_order_id: Option<ClientOrderId>,
}

impl HttpOperation for QueryOrder {
  type Response = OrderResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.order_id.is_none() && self.orig_client_order_id.is_none() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "orderId or origClientOrderId is required",
      )));
    }
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    if let Some(id) = self.order_id {
      q.push_i64("orderId", id.get());
    }
    if let Some(cid) = &self.orig_client_order_id {
      q.push_str("origClientOrderId", cid.as_str());
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/order")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `DELETE /fapi/v3/order` — cancels a Futures order by `order_id` or `orig_client_order_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct CancelOrder {
  /// Futures symbol.
  symbol: Symbol,
  /// Optional exchange order ID.
  #[view(option, default(value = None))]
  order_id: Option<OrderId>,
  /// Optional original client order ID.
  #[view(option, default(value = None))]
  orig_client_order_id: Option<ClientOrderId>,
}

impl HttpOperation for CancelOrder {
  type Response = OrderResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.order_id.is_none() && self.orig_client_order_id.is_none() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "orderId or origClientOrderId is required",
      )));
    }
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    if let Some(id) = self.order_id {
      q.push_i64("orderId", id.get());
    }
    if let Some(cid) = &self.orig_client_order_id {
      q.push_str("origClientOrderId", cid.as_str());
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Delete,
      utf8_from_string(q.finish("/fapi/v3/order")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `DELETE /fapi/v3/guardedCancelOrder` — cancels a Futures order with V3 nonce-window guarding.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GuardedCancelOrder {
  /// Guarded cancel payload.
  request: GuardedCancelOrderRequest,
}

impl HttpOperation for GuardedCancelOrder {
  type Response = OrderResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let req = &self.request;
    if req.order_id().is_none() && req.orig_client_order_id().is_none() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "orderId or origClientOrderId is required",
      )));
    }
    let mut q = QueryBuilder::new();
    q.push_str("symbol", req.symbol().as_str());
    q.push_u64("nonce", req.original_nonce().get());
    if let Some(id) = req.order_id() {
      q.push_i64("orderId", id.get());
    }
    if let Some(cid) = req.orig_client_order_id() {
      q.push_str("origClientOrderId", cid.as_str());
    }
    if let Some(win) = req.nonce_window() {
      q.push_u16("nonceWindow", win.as_millis());
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Delete,
      utf8_from_string(q.finish("/fapi/v3/guardedCancelOrder")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `DELETE /fapi/v3/allOpenOrders` — cancels all open Futures orders for a symbol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct CancelAllOpenOrders {
  /// Futures symbol.
  symbol: Symbol,
}

impl HttpOperation for CancelAllOpenOrders {
  type Response = StatusAck;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Delete,
      utf8_from_string(q.finish("/fapi/v3/allOpenOrders")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    let ack: StatusAck = decode_aster_response(status, body, codec)?;
    if ack.code.get() < 0 {
      return Err(DecodeError::Api(ApiErrorResponse::new(
        status,
        ApiError::new(ack.code, ack.msg),
      )));
    }
    Ok(ack)
  }
}

/// `GET /fapi/v3/openOrders` — fetches all currently open Futures orders.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetOpenOrders {
  /// Optional futures symbol filter (weight `1` when provided, `40` when omitted).
  #[view(option, default(value = None))]
  symbol: Option<Symbol>,
}

impl HttpOperation for GetOpenOrders {
  type Response = ThinVec<OrderResponse>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    let weight = if let Some(symbol) = &self.symbol {
      q.push_str("symbol", symbol.as_str());
      1
    } else {
      40
    };
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/openOrders")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      weight,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/allOrders` — fetches historical Futures orders for a symbol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetAllOrders {
  /// Futures symbol.
  symbol: Symbol,
  /// Optional inclusive starting order ID.
  #[view(option, default(value = None))]
  order_id: Option<OrderId>,
  /// Optional start timestamp (Unix ms).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional end timestamp (Unix ms).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional result limit (default `500`, max `1000`).
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetAllOrders {
  type Response = ThinVec<OrderResponse>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    if let Some(id) = self.order_id {
      q.push_i64("orderId", id.get());
    }
    if let Some(start) = self.start_time {
      q.push_i64("startTime", start.as_millis());
    }
    if let Some(end) = self.end_time {
      q.push_i64("endTime", end.as_millis());
    }
    if let Some(limit) = self.limit {
      q.push_u64("limit", u64::from(limit));
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/allOrders")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      5,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `POST /fapi/v3/chase` — places a BBO-pegged auto-tracking Chase order.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PlaceChaseOrder {
  /// Chase order request parameters.
  request: ChaseOrderRequest,
}

impl HttpOperation for PlaceChaseOrder {
  type Response = OrderResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let req = &self.request;
    if let Some(cid) = req.new_client_order_id()
      && !cid.is_valid()
    {
      return Err(EncodeError::InvalidClientOrderId(
        InvalidClientOrderIdError::new(),
      ));
    }
    if let Some(fee_rate) = req.fee_rate()
      && (fee_rate.is_negative() || fee_rate > MAX_FUTURES_BUILDER_FEE_RATE)
    {
      return Err(EncodeError::InvalidBuilderFee(InvalidBuilderFeeError::new(
        fee_rate,
        MAX_FUTURES_BUILDER_FEE_RATE,
      )));
    }
    let mut q = QueryBuilder::new();
    q.push_str("symbol", req.symbol().as_str());
    q.push_str("side", req.side().as_str());
    q.push_display("quantity", req.quantity());
    q.push_str("quantityUnit", req.quantity_unit().as_str());
    if let Some(ps) = req.position_side() {
      q.push_str("positionSide", ps.as_str());
    }
    if let Some(ro) = req.reduce_only() {
      q.push_bool("reduceOnly", ro);
    }
    if let Some(offset) = req.chase_offset() {
      q.push_display("chaseOffset", offset);
    }
    if let Some(max_off) = req.max_chase_offset() {
      q.push_display("maxChaseOffset", max_off);
    }
    if let Some(max_off_type) = req.max_chase_offset_type() {
      q.push_str("maxChaseOffsetType", max_off_type.as_str());
    }
    if let Some(cid) = req.new_client_order_id() {
      q.push_str("newClientOrderId", cid.as_str());
    }
    if let Some(stp) = req.stp_mode() {
      q.push_str("stpMode", stp.as_str());
    }
    if let Some(builder) = req.builder() {
      q.push_str("builder", builder.as_str());
    }
    if let Some(fee_rate) = req.fee_rate() {
      q.push_display("feeRate", fee_rate);
    }
    if let Some(win) = req.nonce_window() {
      q.push_u16("nonceWindow", win.as_millis());
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/chase"),
      EncodedBody::FormUrlEncoded(q.into_query().into_bytes()),
      AuthRequirement::AgentSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `POST /fapi/v3/updateChase` — updates parameters on an active Chase order.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct UpdateChaseOrder {
  /// Chase order modification parameters.
  request: UpdateChaseRequest,
}

impl HttpOperation for UpdateChaseOrder {
  type Response = OrderResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let req = &self.request;
    if req.order_id().is_none() && req.orig_client_order_id().is_none() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "orderId or origClientOrderId is required",
      )));
    }
    let mut q = QueryBuilder::new();
    q.push_str("symbol", req.symbol().as_str());
    if let Some(id) = req.order_id() {
      q.push_i64("orderId", id.get());
    }
    if let Some(cid) = req.orig_client_order_id() {
      q.push_str("origClientOrderId", cid.as_str());
    }
    if let Some(qty) = req.quantity() {
      q.push_display("quantity", qty);
    }
    if let Some(offset) = req.chase_offset() {
      q.push_display("chaseOffset", offset);
    }
    if let Some(max_off) = req.max_chase_offset() {
      q.push_display("maxChaseOffset", max_off);
    }
    if let Some(max_off_type) = req.max_chase_offset_type() {
      q.push_str("maxChaseOffsetType", max_off_type.as_str());
    }
    if let Some(win) = req.nonce_window() {
      q.push_u16("nonceWindow", win.as_millis());
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/updateChase"),
      EncodedBody::FormUrlEncoded(q.into_query().into_bytes()),
      AuthRequirement::AgentSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `POST /fapi/v3/placeStrategyOrder` — places an `OTO`, `OCO`, or `OTOCO` composite strategy.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PlaceStrategyOrder {
  /// Composite strategy order request.
  request: StrategyOrderRequest,
}

impl HttpOperation for PlaceStrategyOrder {
  type Response = OrderResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let req = &self.request;
    if req.orders().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "strategy order requires at least one leg",
      )));
    }
    for leg in req.orders() {
      validate_futures_order(leg)?;
    }
    if let Some(fee_rate) = req.fee_rate()
      && (fee_rate.is_negative() || fee_rate > MAX_FUTURES_BUILDER_FEE_RATE)
    {
      return Err(EncodeError::InvalidBuilderFee(InvalidBuilderFeeError::new(
        fee_rate,
        MAX_FUTURES_BUILDER_FEE_RATE,
      )));
    }
    let orders_json = codec.encode_vec(req.orders())?;
    let orders_str = core::str::from_utf8(&orders_json).unwrap_or("[]");
    let mut q = QueryBuilder::new();
    q.push_str("symbol", req.symbol().as_str());
    q.push_str("strategyType", req.strategy_type().as_str());
    q.push_str("orders", orders_str);
    if let Some(builder) = req.builder() {
      q.push_str("builder", builder.as_str());
    }
    if let Some(fee_rate) = req.fee_rate() {
      q.push_display("feeRate", fee_rate);
    }
    if let Some(win) = req.nonce_window() {
      q.push_u16("nonceWindow", win.as_millis());
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/placeStrategyOrder"),
      EncodedBody::FormUrlEncoded(q.into_query().into_bytes()),
      AuthRequirement::AgentSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/balance` — fetches Futures wallet balances.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetBalance;

impl HttpOperation for GetBalance {
  type Response = ThinVec<AccountBalance>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/fapi/v3/balance"),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      5,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/accountWithJoinMargin` — fetches full Futures account margin and position state.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetAccountInfo;

impl HttpOperation for GetAccountInfo {
  type Response = AccountInfo;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/fapi/v3/accountWithJoinMargin"),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      5,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/positionRisk` — fetches position risk metrics across symbols.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetPositionRisk {
  /// Optional futures symbol filter.
  #[view(option, default(value = None))]
  symbol: Option<Symbol>,
}

impl HttpOperation for GetPositionRisk {
  type Response = ThinVec<PositionRisk>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    if let Some(symbol) = &self.symbol {
      q.push_str("symbol", symbol.as_str());
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/positionRisk")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      5,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/userTrades` — fetches executed Futures account trade fills.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetUserTrades {
  /// Futures symbol.
  symbol: Symbol,
  /// Optional start timestamp (Unix ms).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional end timestamp (Unix ms).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional inclusive starting trade ID.
  #[view(option, default(value = None))]
  from_id: Option<TradeId>,
  /// Optional result limit (default `500`, max `1000`).
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetUserTrades {
  type Response = ThinVec<AccountTrade>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    if let Some(start) = self.start_time {
      q.push_i64("startTime", start.as_millis());
    }
    if let Some(end) = self.end_time {
      q.push_i64("endTime", end.as_millis());
    }
    if let Some(from_id) = self.from_id {
      q.push_i64("fromId", from_id.get());
    }
    if let Some(limit) = self.limit {
      q.push_u64("limit", u64::from(limit));
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/userTrades")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      5,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/income` — fetches Futures ledger income and funding cashflows.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetIncome {
  /// Optional futures symbol filter.
  #[view(option, default(value = None))]
  symbol: Option<Symbol>,
  /// Optional ledger income category filter.
  #[view(option, default(value = None))]
  income_type: Option<IncomeType>,
  /// Optional start timestamp (Unix ms).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional end timestamp (Unix ms).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional result limit (default `100`, max `1000`).
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetIncome {
  type Response = ThinVec<IncomeRecord>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    if let Some(symbol) = &self.symbol {
      q.push_str("symbol", symbol.as_str());
    }
    if let Some(kind) = &self.income_type {
      q.push_str("incomeType", kind.as_str());
    }
    if let Some(start) = self.start_time {
      q.push_i64("startTime", start.as_millis());
    }
    if let Some(end) = self.end_time {
      q.push_i64("endTime", end.as_millis());
    }
    if let Some(limit) = self.limit {
      q.push_u64("limit", u64::from(limit));
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/income")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      30,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/incomePage` — paginated Futures ledger income history.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetIncomePage {
  /// Optional futures symbol filter.
  #[view(option, default(value = None))]
  symbol: Option<Symbol>,
  /// Optional ledger income category filter.
  #[view(option, default(value = None))]
  income_type: Option<IncomeType>,
  /// Optional start timestamp (Unix ms).
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional end timestamp (Unix ms).
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional 1-based page number.
  #[view(option, default(value = None))]
  page: Option<u32>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetIncomePage {
  type Response = IncomePage;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    if let Some(symbol) = &self.symbol {
      q.push_str("symbol", symbol.as_str());
    }
    if let Some(kind) = &self.income_type {
      q.push_str("incomeType", kind.as_str());
    }
    if let Some(start) = self.start_time {
      q.push_i64("startTime", start.as_millis());
    }
    if let Some(end) = self.end_time {
      q.push_i64("endTime", end.as_millis());
    }
    if let Some(page) = self.page {
      q.push_u64("page", u64::from(page));
    }
    if let Some(limit) = self.limit {
      q.push_u64("limit", u64::from(limit));
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/incomePage")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      30,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `GET /fapi/v3/leverageBrackets` — fetches notional leverage bracket tables.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetLeverageBrackets {
  /// Optional futures symbol filter.
  #[view(option, default(value = None))]
  symbol: Option<Symbol>,
}

impl HttpOperation for GetLeverageBrackets {
  type Response = ThinVec<LeverageBracket>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    if let Some(symbol) = &self.symbol {
      q.push_str("symbol", symbol.as_str());
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/leverageBrackets")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum BracketResponse {
      List(ThinVec<LeverageBracket>),
      Single(LeverageBracket),
    }

    match decode_aster_response(status, body, codec)? {
      BracketResponse::List(brackets) => Ok(brackets),
      BracketResponse::Single(bracket) if self.symbol.is_some() => {
        Ok(ThinVec::from(std::vec![bracket]))
      }
      BracketResponse::Single(_) => Err(DecodeError::Json(JsonError::new(
        "unfiltered leverage brackets response must be a list",
      ))),
    }
  }
}

/// `GET /fapi/v3/commissionRate` — fetches account maker/taker fee rates for a symbol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetCommissionRate {
  /// Futures symbol.
  symbol: Symbol,
}

impl HttpOperation for GetCommissionRate {
  type Response = CommissionRate;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/commissionRate")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      20,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `POST /fapi/v3/mmp` — configures Market Maker Protection thresholds for a symbol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct SetMmpConfig {
  /// MMP configuration parameters.
  config: MmpConfig,
}

impl HttpOperation for SetMmpConfig {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let cfg = &self.config;
    let mut q = QueryBuilder::new();
    q.push_str("symbol", cfg.symbol().as_str());
    q.push_u64(
      "windowTimeInMilliseconds",
      cfg.window_time_in_milliseconds(),
    );
    q.push_u64(
      "frozenTimeInMilliseconds",
      cfg.frozen_time_in_milliseconds(),
    );
    if let Some(qty) = cfg.qty_limit() {
      q.push_display("qtyLimit", qty);
    }
    if let Some(val) = cfg.value_limit() {
      q.push_display("valueLimit", val);
    }
    if let Some(delta) = cfg.delta_limit() {
      q.push_display("deltaLimit", delta);
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/mmp"),
      EncodedBody::FormUrlEncoded(q.into_query().into_bytes()),
      AuthRequirement::AgentSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_mmp_empty(status, body, codec)
  }
}

/// `GET /fapi/v3/mmp` — retrieves active Market Maker Protection configuration for a symbol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetMmpConfig {
  /// Futures symbol.
  symbol: Symbol,
}

impl HttpOperation for GetMmpConfig {
  type Response = MmpConfig;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/fapi/v3/mmp")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      1,
      true,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum MmpResponse {
      Object(MmpConfig),
      List([MmpConfig; 1]),
    }

    let config = match decode_aster_response(status, body, codec)? {
      MmpResponse::Object(config) | MmpResponse::List([config]) => config,
    };
    if !config
      .symbol()
      .as_str()
      .eq_ignore_ascii_case(self.symbol.as_str())
    {
      return Err(DecodeError::Json(JsonError::new(
        "MMP configuration symbol does not match request",
      )));
    }
    Ok(config)
  }
}

/// `POST /fapi/v3/mmpReset` — resets a tripped Market Maker Protection freeze for a symbol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct ResetMmp {
  /// Futures symbol.
  symbol: Symbol,
}

impl HttpOperation for ResetMmp {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/mmpReset"),
      EncodedBody::FormUrlEncoded(q.into_query().into_bytes()),
      AuthRequirement::AgentSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_mmp_empty(status, body, codec)
  }
}

/// `POST /fapi/v3/asset/wallet/transfer` — transfers collateral between Futures and Spot wallets.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WalletTransfer {
  /// Internal wallet transfer parameters.
  request: WalletTransferRequest,
}

impl HttpOperation for WalletTransfer {
  type Response = WalletTransferResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let req = &self.request;
    if !ClientTranId::is_valid_wallet_str(req.client_tran_id().as_str()) {
      return Err(EncodeError::InvalidClientTranId(
        InvalidClientTranIdError::new(),
      ));
    }
    let mut q = QueryBuilder::new();
    q.push_display("amount", req.amount());
    q.push_str("asset", req.asset().as_str());
    q.push_str("clientTranId", req.client_tran_id().as_str());
    q.push_str("kindType", req.kind_type().as_str());
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/asset/wallet/transfer"),
      EncodedBody::FormUrlEncoded(q.into_query().into_bytes()),
      AuthRequirement::AgentSigned,
      50,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `POST /fapi/v3/listenKey` — creates a Futures user-data stream listen key.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct CreateListenKey;

impl HttpOperation for CreateListenKey {
  type Response = ListenKeyResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/listenKey"),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_response(status, body, codec)
  }
}

/// `PUT /fapi/v3/listenKey` — extends a Futures user-data stream listen key TTL by 60 minutes.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct KeepaliveListenKey;

impl HttpOperation for KeepaliveListenKey {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Put,
      Utf8Bytes::from_static("/fapi/v3/listenKey"),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_empty(status, body, codec)
  }
}

/// `DELETE /fapi/v3/listenKey` — closes the active Futures user-data stream listen key.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct CloseListenKey;

impl HttpOperation for CloseListenKey {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Delete,
      Utf8Bytes::from_static("/fapi/v3/listenKey"),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      1,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_aster_empty(status, body, codec)
  }
}
