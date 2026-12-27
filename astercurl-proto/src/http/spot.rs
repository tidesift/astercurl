//! Spot V3 (`/api/v3/*`) public market data, orders, account, listen-key, and bridge withdrawal
//! fee estimation REST operations.

use astercurl_types::{
  AggTradeId, Asset, ChainId, ClientOrderId, Empty, InvalidBuilderFeeError,
  InvalidClientOrderIdError, KlineInterval, OrderId, StpMode, Symbol, ThinVec, TimestampMs,
  TradeId, Utf8Bytes,
  rest::{
    builder::MAX_SPOT_BUILDER_FEE_RATE,
    chain::WithdrawFeeEstimate,
    futures::{
      AggTrade, BookTicker, Kline, ListenKeyResponse, OrderBook, PriceTicker, PublicTrade,
      ServerTime,
    },
    spot::{
      SpotAccountInfo, SpotAccountTrade, SpotExchangeInfo, SpotOrderRequest, SpotOrderResponse,
    },
  },
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, QueryBuilder, utf8_from_string};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{
    AuthRequirement, EncodedRequest, HttpOperation, decode_aster_empty, decode_aster_response,
  },
  network::EndpointHost,
};

fn spot_depth_weight(limit: Option<u32>) -> u32 {
  match limit.unwrap_or(100) {
    0..=100 => 1,
    101..=500 => 5,
    501..=1_000 => 10,
    _ => 50,
  }
}

/// `GET /api/v3/ping` — Spot V3 connectivity check.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct SpotPing;

impl HttpOperation for SpotPing {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/api/v3/ping"),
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

/// `GET /api/v3/time` — Spot V3 server clock.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetSpotServerTime;

impl HttpOperation for GetSpotServerTime {
  type Response = ServerTime;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/api/v3/time"),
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

/// `GET /api/v3/exchangeInfo` — Spot V3 exchange metadata and symbol filters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetSpotExchangeInfo {
  /// Optional spot symbol filter.
  #[view(option, default(value = None))]
  symbol: Option<Symbol>,
}

impl HttpOperation for GetSpotExchangeInfo {
  type Response = SpotExchangeInfo;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    if let Some(symbol) = &self.symbol {
      q.push_str("symbol", symbol.as_str());
    }
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/api/v3/exchangeInfo")),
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

/// `GET /api/v3/depth` — Spot L2 order book snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetSpotDepth {
  /// Spot symbol.
  symbol: Symbol,
  /// Optional depth level limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetSpotDepth {
  type Response = OrderBook;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    if let Some(limit) = self.limit {
      q.push_u64("limit", u64::from(limit));
    }
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/api/v3/depth")),
      EncodedBody::Empty,
      AuthRequirement::Public,
      spot_depth_weight(self.limit),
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

/// `GET /api/v3/trades` — recent public Spot trades.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetSpotTrades {
  /// Spot symbol.
  symbol: Symbol,
  /// Optional trade count limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetSpotTrades {
  type Response = ThinVec<PublicTrade>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    if let Some(limit) = self.limit {
      q.push_u64("limit", u64::from(limit));
    }
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/api/v3/trades")),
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

/// `GET /api/v3/aggTrades` — compressed Spot aggregate trades.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetSpotAggTrades {
  /// Spot symbol.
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
  /// Optional result limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetSpotAggTrades {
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
      EndpointHost::SpotRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/api/v3/aggTrades")),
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

/// `GET /api/v3/klines` — Spot candlestick bars.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetSpotKlines {
  /// Spot symbol.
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

impl HttpOperation for GetSpotKlines {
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
      EndpointHost::SpotRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/api/v3/klines")),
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

/// `GET /api/v3/ticker/price?symbol=...` — latest Spot trade price for one symbol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetSpotPriceTicker {
  /// Spot symbol.
  symbol: Symbol,
}

impl HttpOperation for GetSpotPriceTicker {
  type Response = PriceTicker;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/api/v3/ticker/price")),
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

/// `GET /api/v3/ticker/price` — latest Spot trade prices for all symbols.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetAllSpotPriceTickers;

impl HttpOperation for GetAllSpotPriceTickers {
  type Response = ThinVec<PriceTicker>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/api/v3/ticker/price"),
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

/// `GET /api/v3/ticker/bookTicker?symbol=...` — Spot best bid/ask for one symbol.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetSpotBookTicker {
  /// Spot symbol.
  symbol: Symbol,
}

impl HttpOperation for GetSpotBookTicker {
  type Response = BookTicker;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_str("symbol", self.symbol.as_str());
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/api/v3/ticker/bookTicker")),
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

/// `GET /api/v3/ticker/bookTicker` — Spot best bid/ask for all symbols.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetAllSpotBookTickers;

impl HttpOperation for GetAllSpotBookTickers {
  type Response = ThinVec<BookTicker>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/api/v3/ticker/bookTicker"),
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

/// `POST /api/v3/order` — places a Spot V3 order.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PlaceSpotOrder {
  /// Spot order placement parameters.
  request: SpotOrderRequest,
}

impl HttpOperation for PlaceSpotOrder {
  type Response = SpotOrderResponse;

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
      && (fee_rate.is_negative() || fee_rate > MAX_SPOT_BUILDER_FEE_RATE)
    {
      return Err(EncodeError::InvalidBuilderFee(InvalidBuilderFeeError::new(
        fee_rate,
        MAX_SPOT_BUILDER_FEE_RATE,
      )));
    }
    let mut q = QueryBuilder::new();
    q.push_str("symbol", req.symbol().as_str());
    q.push_str("side", req.side().as_str());
    q.push_str("type", req.order_type().as_str());
    if let Some(tif) = req.time_in_force() {
      q.push_str("timeInForce", tif.as_str());
    }
    if let Some(qty) = req.quantity() {
      q.push_display("quantity", qty);
    }
    if let Some(quote_qty) = req.quote_order_qty() {
      q.push_display("quoteOrderQty", quote_qty);
    }
    if let Some(price) = req.price() {
      q.push_display("price", price);
    }
    if let Some(cid) = req.new_client_order_id() {
      q.push_str("newClientOrderId", cid.as_str());
    }
    if let Some(stop_price) = req.stop_price() {
      q.push_display("stopPrice", stop_price);
    }
    if let Some(iceberg_qty) = req.iceberg_qty() {
      q.push_display("icebergQty", iceberg_qty);
    }
    if let Some(resp_type) = req.new_order_resp_type() {
      q.push_str("newOrderRespType", resp_type.as_str());
    }
    if let Some(stp) = req.stp_mode() {
      let value = match stp {
        StpMode::None => 1,
        StpMode::ExpireTaker => 2,
        StpMode::ExpireMaker => 4,
        StpMode::ExpireBoth => 8,
      };
      q.push_u64("selfTradingProtectionMode", value);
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
      EndpointHost::SpotRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/api/v3/order"),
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

/// `GET /api/v3/order` — queries a Spot V3 order by `order_id` or `orig_client_order_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct QuerySpotOrder {
  /// Spot symbol.
  symbol: Symbol,
  /// Optional exchange order ID.
  #[view(option, default(value = None))]
  order_id: Option<OrderId>,
  /// Optional client order ID.
  #[view(option, default(value = None))]
  orig_client_order_id: Option<ClientOrderId>,
}

impl HttpOperation for QuerySpotOrder {
  type Response = SpotOrderResponse;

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
      EndpointHost::SpotRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/api/v3/order")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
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

/// `DELETE /api/v3/order` — cancels a Spot V3 order by `order_id` or `orig_client_order_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct CancelSpotOrder {
  /// Spot symbol.
  symbol: Symbol,
  /// Optional exchange order ID.
  #[view(option, default(value = None))]
  order_id: Option<OrderId>,
  /// Optional client order ID.
  #[view(option, default(value = None))]
  orig_client_order_id: Option<ClientOrderId>,
}

impl HttpOperation for CancelSpotOrder {
  type Response = SpotOrderResponse;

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
      EndpointHost::SpotRest,
      HttpMethod::Delete,
      utf8_from_string(q.finish("/api/v3/order")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      1,
      self.orig_client_order_id.is_none(),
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

/// `GET /api/v3/openOrders` — lists open Spot orders.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetSpotOpenOrders {
  /// Optional spot symbol filter.
  #[view(option, default(value = None))]
  symbol: Option<Symbol>,
}

impl HttpOperation for GetSpotOpenOrders {
  type Response = ThinVec<SpotOrderResponse>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    let weight = if let Some(symbol) = &self.symbol {
      q.push_str("symbol", symbol.as_str());
      3
    } else {
      40
    };
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/api/v3/openOrders")),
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

/// `GET /api/v3/account` — fetches Spot account permissions and balances.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct GetSpotAccount;

impl HttpOperation for GetSpotAccount {
  type Response = SpotAccountInfo;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/api/v3/account"),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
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

/// `GET /api/v3/userTrades` — fetches executed Spot account trade fills.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetSpotUserTrades {
  /// Spot symbol.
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
  /// Optional result limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetSpotUserTrades {
  type Response = ThinVec<SpotAccountTrade>;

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
      EndpointHost::SpotRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/api/v3/userTrades")),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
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

/// `POST /api/v3/listenKey` — creates a Spot user-data stream listen key.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct CreateSpotListenKey;

impl HttpOperation for CreateSpotListenKey {
  type Response = ListenKeyResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/api/v3/listenKey"),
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

/// `PUT /api/v3/listenKey` — extends a Spot user-data stream listen key TTL by 60 minutes.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct KeepaliveSpotListenKey;

impl HttpOperation for KeepaliveSpotListenKey {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Put,
      Utf8Bytes::from_static("/api/v3/listenKey"),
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
    decode_aster_empty(status, body, codec)
  }
}

/// `DELETE /api/v3/listenKey` — closes the active Spot user-data stream listen key.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct CloseSpotListenKey;

impl HttpOperation for CloseSpotListenKey {
  type Response = Empty;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Delete,
      Utf8Bytes::from_static("/api/v3/listenKey"),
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
    decode_aster_empty(status, body, codec)
  }
}

/// `GET /api/v3/aster/withdraw/estimateFee` — estimates cross-chain withdrawal gas & bridge fee.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct EstimateWithdrawFee {
  /// Target destination EVM chain ID (for example, `56` BNB Chain or `42161` Arbitrum).
  chain_id: ChainId,
  /// Asset ticker to withdraw.
  asset: Asset,
}

impl HttpOperation for EstimateWithdrawFee {
  type Response = WithdrawFeeEstimate;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut q = QueryBuilder::new();
    q.push_u64("chainId", self.chain_id.get());
    q.push_str("asset", self.asset.as_str());
    Ok(EncodedRequest::new(
      EndpointHost::SpotRest,
      HttpMethod::Get,
      utf8_from_string(q.finish("/api/v3/aster/withdraw/estimateFee")),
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
