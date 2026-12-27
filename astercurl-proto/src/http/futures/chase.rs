use astercurl_types::{
  ChaseOffsetType, InvalidBuilderFeeError, Utf8Bytes,
  rest::{
    builder::MAX_FUTURES_BUILDER_FEE_RATE,
    futures::{
      ChaseOrderRequest, ChaseOrderResponse, QueryChaseRequest, StrategyId, UpdateChaseRequest,
      UpdateChaseResponse,
    },
  },
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, QueryBuilder};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{AuthRequirement, EncodedRequest, HttpOperation, decode_aster_response},
  network::EndpointHost,
};

fn invalid(message: &'static str) -> EncodeError {
  EncodeError::InvalidParameter(Utf8Bytes::from_static(message))
}

fn validate_client_strategy_id(id: Option<&str>) -> Result<(), EncodeError> {
  if let Some(id) = id
    && (id.is_empty()
      || id.len() > 28
      || !id.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b':' | b'/' | b'_' | b'-')
      }))
  {
    return Err(invalid(
      "clientStrategyId must match the 1..=28 character strategy ID pattern",
    ));
  }
  Ok(())
}

fn write_identity(
  query: &mut QueryBuilder,
  strategy_id: Option<StrategyId>,
  client_strategy_id: Option<&str>,
) -> Result<(), EncodeError> {
  validate_client_strategy_id(client_strategy_id)?;
  if strategy_id.is_none() && client_strategy_id.is_none() {
    return Err(invalid("strategyId or clientStrategyId is required"));
  }
  if let Some(id) = strategy_id {
    query.push_i64("strategyId", id.get());
  }
  if let Some(id) = client_strategy_id {
    query.push_str("clientStrategyId", id);
  }
  Ok(())
}

/// `POST /fapi/v3/chase` — places an automatically re-pegged Chase strategy.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PlaceChaseOrder {
  /// Chase placement parameters.
  request: ChaseOrderRequest,
}

impl HttpOperation for PlaceChaseOrder {
  type Response = ChaseOrderResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let request = &self.request;
    validate_client_strategy_id(request.client_strategy_id())?;
    if !request.quantity().is_positive() {
      return Err(invalid("Chase quantity must be positive"));
    }
    if request
      .chase_offset()
      .is_some_and(|offset| offset.is_negative())
    {
      return Err(invalid("chaseOffset must not be negative"));
    }
    if request
      .chase_offset_type()
      .is_some_and(|kind| kind != ChaseOffsetType::Absolute)
    {
      return Err(invalid("only ABSOLUTE chaseOffsetType is supported"));
    }
    if request
      .max_chase_offset()
      .is_some_and(|offset| !offset.is_positive())
    {
      return Err(invalid(
        "maxChaseOffset must be positive when placing a Chase",
      ));
    }
    if request.max_chase_offset_type().is_some() && request.max_chase_offset().is_none() {
      return Err(invalid("maxChaseOffsetType requires maxChaseOffset"));
    }
    if let Some(fee_rate) = request.fee_rate()
      && (fee_rate.is_negative() || fee_rate > MAX_FUTURES_BUILDER_FEE_RATE)
    {
      return Err(EncodeError::InvalidBuilderFee(InvalidBuilderFeeError::new(
        fee_rate,
        MAX_FUTURES_BUILDER_FEE_RATE,
      )));
    }
    if request.stp_mode().is_some() || request.builder().is_some() || request.fee_rate().is_some() {
      return Err(invalid(
        "stpMode, builder, and feeRate are not documented for Chase placement",
      ));
    }

    let mut query = QueryBuilder::new();
    query.push_str("symbol", request.symbol().as_str());
    query.push_str("side", request.side().as_str());
    query.push_display("quantity", request.quantity());
    query.push_str("quantityUnit", request.quantity_unit().as_str());
    if let Some(value) = request.position_side() {
      query.push_str("positionSide", value.as_str());
    }
    if let Some(value) = request.reduce_only() {
      query.push_bool("reduceOnly", value);
    }
    if let Some(value) = request.chase_offset() {
      query.push_display("chaseOffset", value);
    }
    if let Some(value) = request.chase_offset_type() {
      query.push_str("chaseOffsetType", value.as_str());
    }
    if let Some(value) = request.max_chase_offset() {
      query.push_display("maxChaseOffset", value);
    }
    if let Some(value) = request.max_chase_offset_type() {
      query.push_str("maxChaseOffsetType", value.as_str());
    }
    if let Some(value) = request.time_in_force() {
      query.push_str("timeInForce", value.as_str());
    }
    if let Some(value) = request.client_strategy_id() {
      query.push_str("clientStrategyId", value);
    }
    if let Some(value) = request.nonce_window() {
      query.push_u16("nonceWindow", value.as_millis());
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/chase"),
      EncodedBody::FormUrlEncoded(query.into_query().into_bytes()),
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

/// `POST /fapi/v3/updateChase` — changes an active Chase strategy.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct UpdateChaseOrder {
  /// Chase modification parameters.
  request: UpdateChaseRequest,
}

impl HttpOperation for UpdateChaseOrder {
  type Response = UpdateChaseResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let request = &self.request;
    if request.max_chase_offset_type().is_some() {
      return Err(invalid("maxChaseOffsetType cannot be changed"));
    }
    if request.quantity().is_some() != request.quantity_unit().is_some() {
      return Err(invalid(
        "quantity and quantityUnit must be supplied together",
      ));
    }
    if request.quantity().is_none()
      && request.chase_offset().is_none()
      && request.max_chase_offset().is_none()
    {
      return Err(invalid(
        "Chase update requires quantity, chaseOffset, or maxChaseOffset",
      ));
    }
    if request
      .quantity()
      .is_some_and(|quantity| !quantity.is_positive())
    {
      return Err(invalid("Chase quantity must be positive"));
    }
    if request
      .chase_offset()
      .is_some_and(|offset| offset.is_negative())
      || request
        .max_chase_offset()
        .is_some_and(|offset| offset.is_negative())
    {
      return Err(invalid("Chase offsets must not be negative"));
    }
    let mut query = QueryBuilder::new();
    query.push_str("symbol", request.symbol().as_str());
    write_identity(
      &mut query,
      request.strategy_id(),
      request.client_strategy_id(),
    )?;
    if let Some(value) = request.quantity() {
      query.push_display("quantity", value);
    }
    if let Some(value) = request.quantity_unit() {
      query.push_str("quantityUnit", value.as_str());
    }
    if let Some(value) = request.chase_offset() {
      query.push_display("chaseOffset", value);
    }
    if let Some(value) = request.max_chase_offset() {
      query.push_display("maxChaseOffset", value);
    }
    if let Some(value) = request.nonce_window() {
      query.push_u16("nonceWindow", value.as_millis());
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/updateChase"),
      EncodedBody::FormUrlEncoded(query.into_query().into_bytes()),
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

/// `POST /fapi/v3/updateChase` with `query=true` — reads an active Chase strategy.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct QueryChaseOrder {
  /// Chase query parameters.
  request: QueryChaseRequest,
}

impl HttpOperation for QueryChaseOrder {
  type Response = UpdateChaseResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let request = &self.request;
    let mut query = QueryBuilder::new();
    query.push_str("symbol", request.symbol().as_str());
    write_identity(
      &mut query,
      request.strategy_id(),
      request.client_strategy_id(),
    )?;
    query.push_bool("query", true);
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/updateChase"),
      EncodedBody::FormUrlEncoded(query.into_query().into_bytes()),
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

#[cfg(test)]
mod tests;
