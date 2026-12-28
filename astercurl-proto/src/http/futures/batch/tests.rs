use std::{collections::BTreeMap, string::String, vec, vec::Vec};

use astercurl_types::{
  ClientOrderId, Decimal, NonceWindow, OrderId, OrderSide, OrderType, Symbol, TimeInForce,
  rest::futures::NewOrderRequest,
};

use super::{BatchOrderResult, BatchUnknownReason};
use crate::{
  HttpOperation, JsonCodec, SerdeJson,
  http::futures::{PlaceBatchOrders, PlaceOrder},
};

fn decode_form_value(value: &str) -> Vec<u8> {
  let mut result = Vec::new();
  let bytes = value.as_bytes();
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

fn orders() -> PlaceBatchOrders {
  PlaceBatchOrders::new(vec![
    NewOrderRequest::new(Symbol::from("BTCUSDT"), OrderSide::Buy, OrderType::Limit)
      .with_new_client_order_id(ClientOrderId::from_static("batch-a")),
    NewOrderRequest::new(Symbol::from("BTCUSDT"), OrderSide::Sell, OrderType::Limit)
      .with_new_client_order_id(ClientOrderId::from_static("batch-b")),
  ])
}

#[test]
fn batch_wire_preserves_flags_prices_and_one_outer_deadline() {
  let window = NonceWindow::try_new(5).unwrap();
  let first = NewOrderRequest::new(Symbol::from("BTCUSDT"), OrderSide::Buy, OrderType::Limit)
    .with_quantity(Decimal::ONE)
    .with_time_in_force(TimeInForce::Gtc)
    .with_price("100.00".parse().unwrap())
    .with_reduce_only(true)
    .with_price_protect(false)
    .with_new_client_order_id(ClientOrderId::from_static("batch-a"))
    .with_nonce_window(window);
  let second = NewOrderRequest::new(
    Symbol::from("BTCUSDT"),
    OrderSide::Sell,
    OrderType::StopMarket,
  )
  .with_quantity(Decimal::ONE)
  .with_stop_price(Decimal::from(95_u32))
  .with_reduce_only(false)
  .with_price_protect(true)
  .with_new_client_order_id(ClientOrderId::from_static("batch-b"))
  .with_nonce_window(window);
  let request = PlaceBatchOrders::new(vec![first, second])
    .encode(&SerdeJson)
    .unwrap();
  let form = core::str::from_utf8(request.body().as_bytes()).unwrap();
  assert_eq!(form.matches("nonceWindow").count(), 1);
  assert!(form.split('&').any(|part| part == "nonceWindow=5"));
  let batch = form
    .split('&')
    .find_map(|part| part.strip_prefix("batchOrders="))
    .unwrap();
  let decoded: Vec<BTreeMap<String, String>> =
    SerdeJson.decode_slice(&decode_form_value(batch)).unwrap();
  assert_eq!(decoded.len(), 2);
  assert_eq!(decoded[0].get("price").map(String::as_str), Some("100.00"));
  assert_eq!(
    decoded[0].get("reduceOnly").map(String::as_str),
    Some("true")
  );
  assert_eq!(
    decoded[0].get("priceProtect").map(String::as_str),
    Some("FALSE")
  );
  assert_eq!(decoded[1].get("stopPrice").map(String::as_str), Some("95"));
  assert_eq!(
    decoded[1].get("reduceOnly").map(String::as_str),
    Some("false")
  );
  assert_eq!(
    decoded[1].get("priceProtect").map(String::as_str),
    Some("TRUE")
  );
  assert!(decoded.iter().all(|leg| !leg.contains_key("nonceWindow")));
}

#[test]
fn batch_deadlines_must_all_be_absent_or_equal() {
  let make_order =
    || NewOrderRequest::new(Symbol::from("BTCUSDT"), OrderSide::Buy, OrderType::Market);
  let five = NonceWindow::try_new(5).unwrap();
  let six = NonceWindow::try_new(6).unwrap();
  assert!(
    PlaceBatchOrders::new(vec![make_order(), make_order()])
      .encode(&SerdeJson)
      .is_ok()
  );
  assert!(
    PlaceBatchOrders::new(vec![make_order().with_nonce_window(five), make_order()])
      .encode(&SerdeJson)
      .is_err()
  );
  assert!(
    PlaceBatchOrders::new(vec![make_order(), make_order().with_nonce_window(five)])
      .encode(&SerdeJson)
      .is_err()
  );
  assert!(
    PlaceBatchOrders::new(vec![
      make_order().with_nonce_window(five),
      make_order().with_nonce_window(six)
    ])
    .encode(&SerdeJson)
    .is_err()
  );
}

#[test]
fn single_order_price_protection_uses_documented_case_and_can_be_omitted() {
  for (flag, expected) in [(true, "priceProtect=TRUE"), (false, "priceProtect=FALSE")] {
    let order = NewOrderRequest::new(
      Symbol::from("BTCUSDT"),
      OrderSide::Sell,
      OrderType::StopMarket,
    )
    .with_quantity(Decimal::ONE)
    .with_stop_price(Decimal::from(95_u32))
    .with_price_protect(flag);
    let request = PlaceOrder::new(order).encode(&SerdeJson).unwrap();
    let form = core::str::from_utf8(request.body().as_bytes()).unwrap();
    assert!(form.split('&').any(|part| part == expected));
  }
  let order = NewOrderRequest::new(Symbol::from("BTCUSDT"), OrderSide::Buy, OrderType::Market);
  let request = PlaceOrder::new(order).encode(&SerdeJson).unwrap();
  assert!(
    !core::str::from_utf8(request.body().as_bytes())
      .unwrap()
      .contains("priceProtect=")
  );
}

#[test]
fn mixed_acceptance_and_refusal_keep_their_positions() {
  let body = br#"[{"orderId":22542179,"symbol":"BTCUSDT","status":"NEW","clientOrderId":"batch-a","price":"0","avgPrice":"0.00000","origQty":"10","executedQty":"0","cumQty":"0","cumQuote":"0","timeInForce":"GTC","type":"TRAILING_STOP_MARKET","reduceOnly":false,"side":"BUY","positionSide":"SHORT","stopPrice":"9300","workingType":"CONTRACT_PRICE","priceProtect":false,"origType":"TRAILING_STOP_MARKET","activatePrice":"9020","priceRate":"0.3","updateTime":1566818724722},{"code":-2022,"msg":"ReduceOnly Order is rejected."}]"#;
  let response = orders().decode(200, body, &SerdeJson).unwrap();
  assert_eq!(response.results().len(), 2);
  assert!(
    matches!(&response.results()[0], BatchOrderResult::Accepted(order)
    if order.order_id() == OrderId::new(22_542_179))
  );
  assert!(
    matches!(&response.results()[1], BatchOrderResult::Rejected(error)
    if error.code().get() == -2022)
  );
  assert!(response.extra_results().is_empty());
  assert_eq!(response.raw_body(), body);
}

#[test]
fn positional_or_nonnegative_error_rows_remain_unknown() {
  let body = br#"[[-2022,"denied"],{"code":0,"msg":"ok"}]"#;
  let response = orders().decode(200, body, &SerdeJson).unwrap();
  assert_eq!(response.results().len(), 2);
  for (index, client_id) in ["batch-a", "batch-b"].into_iter().enumerate() {
    let BatchOrderResult::Unknown(unknown) = &response.results()[index] else {
      panic!("unlabeled or nonnegative response must remain unknown");
    };
    assert_eq!(unknown.reason(), BatchUnknownReason::Incomplete);
    assert_eq!(
      unknown.request_client_order_id().unwrap().as_str(),
      client_id
    );
    assert!(unknown.error().is_none());
  }
  assert_eq!(response.raw_body(), body);

  let body = br#"[{"code":-2022},{"code":-2022,"msg":null}]"#;
  let response = orders().decode(200, body, &SerdeJson).unwrap();
  assert!(response.results().iter().all(BatchOrderResult::is_unknown));
  assert_eq!(response.raw_body(), body);

  let body = br#"[{"code":-2022,"msg":"denied","extra":23},{"code":-1007,"msg":"timeout"}]"#;
  let response = orders().decode(200, body, &SerdeJson).unwrap();
  assert!(
    matches!(&response.results()[0], BatchOrderResult::Rejected(error) if error.code().get() == -2022)
  );
  assert!(
    matches!(&response.results()[1], BatchOrderResult::Unknown(unknown)
    if unknown.reason() == BatchUnknownReason::ExecutionUnknown
      && unknown.error().unwrap().code().get() == -1007)
  );
  assert_eq!(response.raw_body(), body);
}

#[test]
fn missing_result_is_unknown_and_keeps_the_submitted_id() {
  let body = br#"[{"code":-2022,"msg":"rejected"}]"#;
  let response = orders().decode(200, body, &SerdeJson).unwrap();
  assert!(
    matches!(&response.results()[0], BatchOrderResult::Rejected(error) if error.code().get() == -2022)
  );
  let BatchOrderResult::Unknown(unknown) = &response.results()[1] else {
    panic!("missing response must be unknown");
  };
  assert_eq!(unknown.reason(), BatchUnknownReason::Missing);
  assert_eq!(
    unknown.request_client_order_id().unwrap().as_str(),
    "batch-b"
  );
  assert_eq!(response.raw_body(), body);
}

#[test]
fn extra_results_and_raw_response_are_retained() {
  let body = br#"[{"code":-2022,"msg":"a"},{"code":-2022,"msg":"b"},{"code":-2022,"msg":"c"}]"#;
  let response = orders().decode(200, body, &SerdeJson).unwrap();
  assert_eq!(response.results().len(), 2);
  assert_eq!(response.extra_results().len(), 1);
  assert!(
    matches!(&response.extra_results()[0], BatchOrderResult::Rejected(error) if error.msg() == "c")
  );
  assert_eq!(response.raw_body(), body);
}

#[test]
fn incomplete_rows_keep_identifiers_and_do_not_hide_other_positions() {
  let body = br#"[{"orderId":12345,"clientOrderId":"partial-a"},null]"#;
  let response = orders().decode(200, body, &SerdeJson).unwrap();
  let BatchOrderResult::Unknown(first) = &response.results()[0] else {
    panic!("incomplete response must be unknown");
  };
  assert_eq!(first.reason(), BatchUnknownReason::Incomplete);
  assert_eq!(first.request_client_order_id().unwrap().as_str(), "batch-a");
  assert_eq!(first.response_order_id(), Some(OrderId::new(12_345)));
  assert_eq!(
    first.response_client_order_id().unwrap().as_str(),
    "partial-a"
  );
  let BatchOrderResult::Unknown(second) = &response.results()[1] else {
    panic!("null response must be unknown");
  };
  assert_eq!(second.reason(), BatchUnknownReason::Incomplete);
  assert_eq!(
    second.request_client_order_id().unwrap().as_str(),
    "batch-b"
  );
  assert_eq!(response.raw_body(), body);
}

#[test]
fn execution_unknown_error_codes_are_not_definite_refusals() {
  let body = br#"[{"code":-1006,"msg":"unexpected"},{"code":-1007,"msg":"timeout"}]"#;
  let response = orders().decode(200, body, &SerdeJson).unwrap();
  for (index, code) in [-1006, -1007].into_iter().enumerate() {
    let BatchOrderResult::Unknown(unknown) = &response.results()[index] else {
      panic!("execution-unknown code must remain unknown");
    };
    assert_eq!(unknown.reason(), BatchUnknownReason::ExecutionUnknown);
    assert_eq!(unknown.error().unwrap().code().get(), code);
  }
  assert_eq!(response.raw_body(), body);
}

#[test]
fn a_mismatched_client_id_is_not_reported_as_acceptance() {
  let body = br#"[{"orderId":22542179,"symbol":"BTCUSDT","status":"NEW","clientOrderId":"other","price":"0","avgPrice":"0","origQty":"10","executedQty":"0","cumQuote":"0","timeInForce":"GTC","type":"LIMIT","reduceOnly":false,"side":"BUY","positionSide":"BOTH","stopPrice":"0","workingType":"CONTRACT_PRICE","priceProtect":false,"origType":"LIMIT","updateTime":1566818724722},{"code":-2022,"msg":"rejected"}]"#;
  let response = orders().decode(200, body, &SerdeJson).unwrap();
  let BatchOrderResult::Unknown(unknown) = &response.results()[0] else {
    panic!("mismatched response must be unknown");
  };
  assert_eq!(unknown.reason(), BatchUnknownReason::IdentityMismatch);
  assert_eq!(
    unknown.request_client_order_id().unwrap().as_str(),
    "batch-a"
  );
  assert_eq!(
    unknown.response_client_order_id().unwrap().as_str(),
    "other"
  );
  assert_eq!(unknown.response_order_id(), Some(OrderId::new(22_542_179)));
  assert_eq!(response.raw_body(), body);
}
