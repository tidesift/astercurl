use std::{collections::BTreeMap, string::String, vec, vec::Vec};

use astercurl_types::{
  ClientOrderId, Decimal, OrderSide, OrderType, PegPriceType, StrategyType, Symbol, ThinVec,
  TimeInForce, Utf8Bytes,
  rest::futures::{StrategyId, StrategyOrderRequest, StrategySecurityType, StrategySubOrder},
};

use super::PlaceStrategyOrder;
use crate::{HttpOperation, JsonCodec, SerdeJson};

fn entry() -> StrategySubOrder {
  StrategySubOrder::new(
    Utf8Bytes::from_static("1"),
    StrategySecurityType::UsdtFutures,
    Symbol::from("BTCUSDT"),
    OrderSide::Buy,
    OrderType::Limit,
  )
  .with_quantity(Decimal::ONE)
  .with_price("100.00".parse().unwrap())
  .with_time_in_force(TimeInForce::Gtc)
  .with_client_order_id(ClientOrderId::from_static("entry-1"))
}

fn stop() -> StrategySubOrder {
  StrategySubOrder::new(
    Utf8Bytes::from_static("2"),
    StrategySecurityType::UsdtFutures,
    Symbol::from("BTCUSDT"),
    OrderSide::Sell,
    OrderType::StopMarket,
  )
  .with_quantity(Decimal::ONE)
  .with_stop_price(Decimal::from(95_u32))
  .with_reduce_only(true)
  .with_price_protect(true)
  .with_client_order_id(ClientOrderId::from_static("stop-2"))
  .with_first_driven_id(Utf8Bytes::from_static("1"))
  .with_first_driven_on(Utf8Bytes::from_static("FILLED"))
  .with_first_trigger(Utf8Bytes::from_static("PLACE_ORDER"))
  .with_second_driven_id(Utf8Bytes::from_static("1"))
  .with_second_driven_on(Utf8Bytes::from_static("CANCELED"))
  .with_second_trigger(Utf8Bytes::from_static("CANCEL_ORDER"))
}

fn take() -> StrategySubOrder {
  StrategySubOrder::new(
    Utf8Bytes::from_static("3"),
    StrategySecurityType::UsdtFutures,
    Symbol::from("BTCUSDT"),
    OrderSide::Sell,
    OrderType::TakeProfitMarket,
  )
  .with_quantity(Decimal::ONE)
  .with_stop_price(Decimal::from(110_u32))
  .with_first_driven_id(Utf8Bytes::from_static("1"))
  .with_first_driven_on(Utf8Bytes::from_static("FILLED"))
  .with_first_trigger(Utf8Bytes::from_static("PLACE_ORDER"))
}

fn operation(kind: StrategyType, legs: Vec<StrategySubOrder>) -> PlaceStrategyOrder {
  PlaceStrategyOrder::new(StrategyOrderRequest::new(kind, ThinVec::from(legs)))
}

fn decode_form_value(value: &str) -> Vec<u8> {
  let bytes = value.as_bytes();
  let mut result = Vec::new();
  let mut index = 0;
  while index < bytes.len() {
    if bytes[index] == b'%' {
      let hex = core::str::from_utf8(&bytes[index + 1..index + 3]).unwrap();
      result.push(u8::from_str_radix(hex, 16).unwrap());
      index += 3;
    } else {
      result.push(bytes[index]);
      index += 1;
    }
  }
  result
}

#[test]
fn oto_sends_leg_ids_protection_prices_and_trigger_relation() {
  let request = PlaceStrategyOrder::new(
    StrategyOrderRequest::new(StrategyType::Oto, ThinVec::from(vec![entry(), stop()]))
      .with_client_strategy_id(Utf8Bytes::from_static("myStrategy1")),
  )
  .encode(&SerdeJson)
  .unwrap();
  assert_eq!(request.weight(), 50);
  assert!(!request.idempotent());
  let form = core::str::from_utf8(request.body().as_bytes()).unwrap();
  assert!(form.split('&').any(|part| part == "strategyType=OTO"));
  assert!(
    form
      .split('&')
      .any(|part| part == "clientStrategyId=myStrategy1")
  );
  assert!(!form.split('&').any(|part| part.starts_with("orders=")));
  let encoded = form
    .split('&')
    .find_map(|part| part.strip_prefix("subOrderList="))
    .unwrap();
  let legs: Vec<BTreeMap<String, String>> =
    SerdeJson.decode_slice(&decode_form_value(encoded)).unwrap();
  assert_eq!(legs.len(), 2);
  assert_eq!(legs[0].get("strategySubId").map(String::as_str), Some("1"));
  assert_eq!(
    legs[0].get("securityType").map(String::as_str),
    Some("USDT_FUTURES")
  );
  assert_eq!(
    legs[0].get("clientOrderId").map(String::as_str),
    Some("entry-1")
  );
  assert_eq!(legs[0].get("price").map(String::as_str), Some("100.00"));
  assert_eq!(legs[1].get("strategySubId").map(String::as_str), Some("2"));
  assert_eq!(legs[1].get("stopPrice").map(String::as_str), Some("95"));
  assert_eq!(legs[1].get("reduceOnly").map(String::as_str), Some("true"));
  assert_eq!(
    legs[1].get("priceProtect").map(String::as_str),
    Some("TRUE")
  );
  assert_eq!(legs[1].get("firstDrivenId").map(String::as_str), Some("1"));
  assert_eq!(
    legs[1].get("firstDrivenOn").map(String::as_str),
    Some("FILLED")
  );
  assert_eq!(
    legs[1].get("firstTrigger").map(String::as_str),
    Some("PLACE_ORDER")
  );
  assert_eq!(legs[1].get("secondDrivenId").map(String::as_str), Some("1"));
  assert_eq!(
    legs[1].get("secondDrivenOn").map(String::as_str),
    Some("CANCELED")
  );
  assert_eq!(
    legs[1].get("secondTrigger").map(String::as_str),
    Some("CANCEL_ORDER")
  );
}

#[test]
fn strategy_type_requires_documented_number_and_order_of_legs() {
  assert!(
    operation(StrategyType::Oto, vec![entry(), stop()])
      .encode(&SerdeJson)
      .is_ok()
  );
  assert!(
    operation(StrategyType::Oco, vec![entry(), stop()])
      .encode(&SerdeJson)
      .is_ok()
  );
  assert!(
    operation(StrategyType::Otoco, vec![entry(), stop(), take()])
      .encode(&SerdeJson)
      .is_ok()
  );
  assert!(
    operation(StrategyType::Oto, vec![entry()])
      .encode(&SerdeJson)
      .is_err()
  );
  assert!(
    operation(StrategyType::Oco, vec![entry(), stop(), take()])
      .encode(&SerdeJson)
      .is_err()
  );
  assert!(
    operation(StrategyType::Otoco, vec![entry(), stop()])
      .encode(&SerdeJson)
      .is_err()
  );
  assert!(
    operation(StrategyType::Oto, vec![stop(), entry()])
      .encode(&SerdeJson)
      .is_err()
  );
  assert!(
    operation(StrategyType::Chase, vec![entry(), stop()])
      .encode(&SerdeJson)
      .is_err()
  );
}

#[test]
fn strategy_rejects_missing_trigger_or_incompatible_price() {
  let incomplete = StrategySubOrder::new(
    Utf8Bytes::from_static("2"),
    StrategySecurityType::UsdtFutures,
    Symbol::from("BTCUSDT"),
    OrderSide::Sell,
    OrderType::StopMarket,
  )
  .with_quantity(Decimal::ONE)
  .with_stop_price(Decimal::from(95_u32))
  .with_first_driven_id(Utf8Bytes::from_static("1"));
  assert!(
    operation(StrategyType::Oto, vec![entry(), incomplete])
      .encode(&SerdeJson)
      .is_err()
  );

  let missing_stop = StrategySubOrder::new(
    Utf8Bytes::from_static("2"),
    StrategySecurityType::UsdtFutures,
    Symbol::from("BTCUSDT"),
    OrderSide::Sell,
    OrderType::StopMarket,
  )
  .with_quantity(Decimal::ONE);
  assert!(
    operation(StrategyType::Oto, vec![entry(), missing_stop])
      .encode(&SerdeJson)
      .is_err()
  );
}

#[test]
fn close_position_leg_keeps_the_explicit_flag_and_rejects_quantity() {
  let close = StrategySubOrder::new(
    Utf8Bytes::from_static("2"),
    StrategySecurityType::UsdtFutures,
    Symbol::from("BTCUSDT"),
    OrderSide::Sell,
    OrderType::StopMarket,
  )
  .with_close_position(true)
  .with_stop_price(Decimal::from(95_u32));
  let request = operation(StrategyType::Oto, vec![entry(), close.clone()])
    .encode(&SerdeJson)
    .unwrap();
  let form = core::str::from_utf8(request.body().as_bytes()).unwrap();
  assert!(form.contains("%22closePosition%22%3A%22true%22"));
  assert!(
    operation(
      StrategyType::Oto,
      vec![entry(), close.with_quantity(Decimal::ONE)]
    )
    .encode(&SerdeJson)
    .is_err()
  );
}

#[test]
fn pegged_conditional_leg_preserves_zero_price_and_refuses_another_price() {
  let peg = StrategySubOrder::new(
    Utf8Bytes::from_static("2"),
    StrategySecurityType::UsdtFutures,
    Symbol::from("BTCUSDT"),
    OrderSide::Sell,
    OrderType::Stop,
  )
  .with_quantity(Decimal::ONE)
  .with_stop_price(Decimal::from(95_u32))
  .with_price(Decimal::ZERO)
  .with_peg_price_type(PegPriceType::Queue1);
  assert!(
    operation(StrategyType::Oto, vec![entry(), peg.clone()])
      .encode(&SerdeJson)
      .is_ok()
  );
  assert!(
    operation(
      StrategyType::Oto,
      vec![entry(), peg.with_price(Decimal::ONE)]
    )
    .encode(&SerdeJson)
    .is_err()
  );
}

#[test]
fn strategy_response_keeps_service_acceptance_and_refusal() {
  let op = operation(StrategyType::Oto, vec![entry(), stop()]);
  let success = op.decode(200, br#"{"strategyId":123456789,"clientStrategyId":"myStrategy1","strategyType":"OTO","strategyStatus":"WORKING","updateTime":1699900000000,"failureCode":0,"failureReason":""}"#, &SerdeJson).unwrap();
  assert_eq!(success.strategy_id(), StrategyId::new(123_456_789));
  assert_eq!(success.strategy_status(), "WORKING");
  assert_eq!(success.failure_code().get(), 0);
  let failure = op.decode(200, br#"{"strategyId":123456789,"clientStrategyId":"myStrategy1","strategyType":"OTO","strategyStatus":"REJECTED","updateTime":1699900000000,"failureCode":-4142,"failureReason":"invalid trigger price"}"#, &SerdeJson).unwrap();
  assert_eq!(failure.failure_code().get(), -4142);
  assert_eq!(failure.failure_reason(), Some("invalid trigger price"));
}
