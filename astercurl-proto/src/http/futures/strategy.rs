use astercurl_types::{
  InvalidBuilderFeeError, InvalidClientOrderIdError, OrderType, PositionSide, StrategyType,
  TimeInForce, Utf8Bytes,
  rest::{
    builder::MAX_FUTURES_BUILDER_FEE_RATE,
    futures::{StrategyOrderRequest, StrategyOrderResponse, StrategySubOrder},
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

fn validate_trigger(
  id: Option<&str>,
  event: Option<&str>,
  action: Option<&str>,
  leg_count: usize,
) -> Result<(), EncodeError> {
  if id.is_none() && event.is_none() && action.is_none() {
    return Ok(());
  }
  let (Some(id), Some(event), Some(action)) = (id, event, action) else {
    return Err(invalid(
      "strategy trigger requires driven ID, event, and action",
    ));
  };
  if !matches!(id, "1" | "2" | "3")
    || id
      .parse::<usize>()
      .ok()
      .is_none_or(|index| index > leg_count)
  {
    return Err(invalid("strategy trigger references an unknown leg"));
  }
  if !matches!(
    event,
    "NEW"
      | "PARTIALLY_FILLED_OR_FILLED"
      | "FILLED"
      | "CANCELED"
      | "REPLACED"
      | "STOPPED"
      | "REJECTED"
      | "EXPIRED"
  ) {
    return Err(invalid("unsupported strategy trigger event"));
  }
  if !matches!(action, "PLACE_ORDER" | "CANCEL_ORDER") {
    return Err(invalid("unsupported strategy trigger action"));
  }
  Ok(())
}

fn validate_leg(leg: &StrategySubOrder, index: usize, leg_count: usize) -> Result<(), EncodeError> {
  let expected_id = match index {
    0 => "1",
    1 => "2",
    2 => "3",
    _ => return Err(invalid("too many strategy legs")),
  };
  if leg.strategy_sub_id() != expected_id {
    return Err(invalid("strategySubId must match the 1-based leg position"));
  }
  if let Some(client_id) = leg.client_order_id()
    && !client_id.is_valid()
  {
    return Err(EncodeError::InvalidClientOrderId(
      InvalidClientOrderIdError::new(),
    ));
  }
  let close = leg.close_position() == Some(true);
  if close && (leg.quantity().is_some() || leg.reduce_only().is_some()) {
    return Err(invalid(
      "closePosition cannot be combined with quantity or reduceOnly",
    ));
  }
  if !close && leg.quantity().is_none() {
    return Err(invalid(
      "strategy leg requires quantity unless closePosition is true",
    ));
  }
  if leg
    .quantity()
    .is_some_and(|quantity| !quantity.is_positive())
  {
    return Err(invalid("strategy quantity must be positive"));
  }
  if leg.reduce_only().is_some()
    && leg
      .position_side()
      .is_some_and(|side| side != PositionSide::Both)
  {
    return Err(invalid(
      "reduceOnly cannot be sent with a hedge-mode position side",
    ));
  }
  if matches!(
    leg.time_in_force(),
    Some(TimeInForce::Ioc | TimeInForce::Fok)
  ) {
    return Err(invalid("IOC and FOK are not supported for strategy legs"));
  }
  let conditional = matches!(
    leg.order_type(),
    OrderType::Stop | OrderType::StopMarket | OrderType::TakeProfit | OrderType::TakeProfitMarket
  );
  let priced = matches!(
    leg.order_type(),
    OrderType::Limit | OrderType::Stop | OrderType::TakeProfit
  );
  let trailing = matches!(leg.order_type(), OrderType::TrailingStopMarket);
  if !matches!(
    leg.order_type(),
    OrderType::Limit
      | OrderType::Market
      | OrderType::Stop
      | OrderType::StopMarket
      | OrderType::TakeProfit
      | OrderType::TakeProfitMarket
      | OrderType::TrailingStopMarket
  ) {
    return Err(invalid("unsupported strategy leg order type"));
  }
  if close
    && !matches!(
      leg.order_type(),
      OrderType::StopMarket | OrderType::TakeProfitMarket
    )
  {
    return Err(invalid(
      "closePosition is supported only for stop-market and take-profit-market legs",
    ));
  }
  if priced != leg.price().is_some() {
    return Err(invalid(
      "price must be supplied exactly for LIMIT, STOP, and TAKE_PROFIT legs",
    ));
  }
  if conditional != leg.stop_price().is_some() {
    return Err(invalid(
      "stopPrice must be supplied exactly for stop and take-profit legs",
    ));
  }
  if matches!(leg.order_type(), OrderType::Limit) && leg.time_in_force().is_none() {
    return Err(invalid("LIMIT strategy legs require timeInForce"));
  }
  if !conditional && !trailing && leg.working_type().is_some() {
    return Err(invalid(
      "workingType requires a conditional or trailing-stop strategy leg",
    ));
  }
  if !conditional && leg.price_protect().is_some() {
    return Err(invalid("priceProtect requires a conditional strategy leg"));
  }
  if !trailing && (leg.activation_price().is_some() || leg.callback_rate().is_some()) {
    return Err(invalid(
      "activationPrice and callbackRate require a trailing-stop leg",
    ));
  }
  if trailing && leg.callback_rate().is_none() {
    return Err(invalid("trailing-stop strategy legs require callbackRate"));
  }
  if leg.peg_price_type().is_some() && (!priced || leg.price().is_none_or(|price| !price.is_zero()))
  {
    return Err(invalid(
      "a pegged strategy leg requires LIMIT, STOP, or TAKE_PROFIT and price=0",
    ));
  }
  validate_trigger(
    leg.first_driven_id(),
    leg.first_driven_on(),
    leg.first_trigger(),
    leg_count,
  )?;
  validate_trigger(
    leg.second_driven_id(),
    leg.second_driven_on(),
    leg.second_trigger(),
    leg_count,
  )
}

/// `POST /fapi/v3/placeStrategyOrder` — places an OTO, OCO, or OTOCO strategy.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PlaceStrategyOrder {
  /// Strategy placement parameters.
  request: StrategyOrderRequest,
}

impl HttpOperation for PlaceStrategyOrder {
  type Response = StrategyOrderResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let request = &self.request;
    let required = match request.strategy_type() {
      StrategyType::Oto | StrategyType::Oco => 2,
      StrategyType::Otoco => 3,
      StrategyType::Chase => return Err(invalid("Chase strategies use the Chase endpoint")),
    };
    let legs = request.sub_order_list();
    if legs.len() != required {
      return Err(invalid("strategy type requires exactly two or three legs"));
    }
    if let Some(fee_rate) = request.fee_rate()
      && (fee_rate.is_negative() || fee_rate > MAX_FUTURES_BUILDER_FEE_RATE)
    {
      return Err(EncodeError::InvalidBuilderFee(InvalidBuilderFeeError::new(
        fee_rate,
        MAX_FUTURES_BUILDER_FEE_RATE,
      )));
    }
    for (index, leg) in legs.iter().enumerate() {
      validate_leg(leg, index, legs.len())?;
    }
    let json = codec.encode_vec(legs)?;
    let json = core::str::from_utf8(&json).map_err(|_| invalid("JSON codec returned non-UTF-8"))?;
    let mut query = QueryBuilder::new();
    query.push_str("strategyType", request.strategy_type().as_str());
    query.push_str("subOrderList", json);
    if let Some(value) = request.client_strategy_id() {
      query.push_str("clientStrategyId", value);
    }
    if let Some(value) = request.builder() {
      query.push_str("builder", value.as_str());
    }
    if let Some(value) = request.fee_rate() {
      query.push_display("feeRate", value);
    }
    if let Some(value) = request.nonce_window() {
      query.push_u16("nonceWindow", value.as_millis());
    }
    Ok(EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/placeStrategyOrder"),
      EncodedBody::FormUrlEncoded(query.into_query().into_bytes()),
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

#[cfg(test)]
mod tests;
