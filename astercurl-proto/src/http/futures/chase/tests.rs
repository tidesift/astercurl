use std::string::ToString;

use astercurl_types::{
  ChaseOffsetType, ChaseQuantityUnit, Decimal, OrderSide, Symbol, Utf8Bytes,
  rest::futures::{ChaseOrderRequest, QueryChaseRequest, StrategyId, UpdateChaseRequest},
};

use super::{PlaceChaseOrder, QueryChaseOrder, UpdateChaseOrder};
use crate::{HttpOperation, SerdeJson};

fn placement() -> ChaseOrderRequest {
  ChaseOrderRequest::new(
    Symbol::from("BTCUSDT"),
    OrderSide::Buy,
    "0.1".parse().unwrap(),
    ChaseQuantityUnit::Base,
  )
  .with_client_strategy_id(Utf8Bytes::from_static("my_chase_1"))
}

#[test]
fn chase_placement_uses_strategy_identity_and_explicit_unit() {
  let operation = PlaceChaseOrder::new(placement());
  let request = operation.encode(&SerdeJson).unwrap();
  let form = core::str::from_utf8(request.body().as_bytes()).unwrap();
  assert!(
    form
      .split('&')
      .any(|part| part == "clientStrategyId=my_chase_1")
  );
  assert!(form.split('&').any(|part| part == "quantityUnit=BASE"));
  assert!(form.split('&').any(|part| part == "quantity=0.1"));
  assert!(!form.contains("newClientOrderId"));
  assert!(!request.idempotent());
}

#[test]
fn client_strategy_id_uses_the_venue_boundaries() {
  for accepted in ["a", "1234567890123456789012345678"] {
    let request = placement().with_client_strategy_id(Utf8Bytes::copy_from_str(accepted));
    assert!(PlaceChaseOrder::new(request).encode(&SerdeJson).is_ok());
  }
  for rejected in ["", "bad id", "12345678901234567890123456789"] {
    let request = placement().with_client_strategy_id(Utf8Bytes::copy_from_str(rejected));
    assert!(PlaceChaseOrder::new(request).encode(&SerdeJson).is_err());
  }
}

#[test]
fn update_uses_strategy_id_and_quantity_unit_and_refuses_ignored_type() {
  let request = UpdateChaseRequest::new(Symbol::from("BTCUSDT"))
    .with_strategy_id(StrategyId::new(12_345))
    .with_quantity("0.200".parse().unwrap())
    .with_quantity_unit(ChaseQuantityUnit::Base);
  let encoded = UpdateChaseOrder::new(request.clone())
    .encode(&SerdeJson)
    .unwrap();
  let form = core::str::from_utf8(encoded.body().as_bytes()).unwrap();
  assert!(form.split('&').any(|part| part == "strategyId=12345"));
  assert!(form.split('&').any(|part| part == "quantity=0.200"));
  assert!(form.split('&').any(|part| part == "quantityUnit=BASE"));
  assert!(!form.contains("orderId="));
  assert!(!form.contains("origClientOrderId="));
  assert!(!encoded.idempotent());
  assert!(
    UpdateChaseOrder::new(request.with_max_chase_offset_type(ChaseOffsetType::Absolute))
      .encode(&SerdeJson)
      .is_err()
  );
  let missing_unit = UpdateChaseRequest::new(Symbol::from("BTCUSDT"))
    .with_strategy_id(StrategyId::new(12_345))
    .with_quantity(Decimal::ONE);
  assert!(
    UpdateChaseOrder::new(missing_unit)
      .encode(&SerdeJson)
      .is_err()
  );
  let no_changes =
    UpdateChaseRequest::new(Symbol::from("BTCUSDT")).with_strategy_id(StrategyId::new(12_345));
  assert!(
    UpdateChaseOrder::new(no_changes)
      .encode(&SerdeJson)
      .is_err()
  );
}

#[test]
fn chase_query_is_explicitly_read_only() {
  let query = QueryChaseOrder::new(
    QueryChaseRequest::new(Symbol::from("BTCUSDT")).with_strategy_id(StrategyId::new(12_345)),
  );
  let request = query.encode(&SerdeJson).unwrap();
  let form = core::str::from_utf8(request.body().as_bytes()).unwrap();
  assert!(form.split('&').any(|part| part == "query=true"));
  assert!(request.idempotent());
}

#[test]
fn chase_placement_and_update_responses_keep_strategy_fields() {
  let place = PlaceChaseOrder::new(placement());
  let created = place.decode(200, br#"{"strategyId":12345,"clientStrategyId":"my_chase_1","symbol":"BTCUSDT","side":"BUY","positionSide":"BOTH","quantity":"0.1","quantityUnit":"BASE","reduceOnly":false,"chaseOffset":"0.5","chaseOffsetType":"ABSOLUTE","maxChaseOffset":"10.0","maxChaseOffsetType":"ABSOLUTE","timeInForce":"GTX","strategyStatus":"NEW","bookTime":1747728000000,"updateTime":1747728000000}"#, &SerdeJson).unwrap();
  assert_eq!(created.strategy_id(), StrategyId::new(12_345));
  assert_eq!(created.strategy_status(), "NEW");
  assert_eq!(created.quantity().to_string(), "0.1");

  let update = UpdateChaseOrder::new(
    UpdateChaseRequest::new(Symbol::from("BTCUSDT"))
      .with_strategy_id(StrategyId::new(12_345))
      .with_quantity("0.200".parse().unwrap())
      .with_quantity_unit(ChaseQuantityUnit::Base),
  );
  let success = update.decode(200, br#"{"strategyId":12345,"clientStrategyId":"my_chase_1","strategyType":"CHASE","strategyStatus":"WORKING","updateStatus":"SUCCESS","updateTime":1747728060000,"failureCode":0,"quantity":"0.200","executedQty":"0.050","chaseOffset":"0.5","maxChaseOffset":"10.0","maxChaseOffsetType":"ABSOLUTE","maxChasePrice":"67010.5","currentPrice":"67000.5","currentQty":"0.200"}"#, &SerdeJson).unwrap();
  assert_eq!(success.strategy_id(), StrategyId::new(12_345));
  assert_eq!(success.update_status(), "SUCCESS");
  assert_eq!(success.executed_qty().unwrap().to_string(), "0.050");
  let failure = update.decode(200, br#"{"strategyId":12345,"clientStrategyId":"my_chase_1","strategyType":"CHASE","strategyStatus":"WORKING","updateStatus":"FAIL","updateTime":1747728060000,"failureCode":-1130,"failureReason":"nothing to update"}"#, &SerdeJson).unwrap();
  assert_eq!(failure.update_status(), "FAIL");
  assert_eq!(failure.failure_code().get(), -1130);
  assert_eq!(failure.failure_reason(), Some("nothing to update"));
  assert!(failure.executed_qty().is_none());
}
