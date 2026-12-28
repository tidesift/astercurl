use super::SpotAccountTrade;
use crate::{OrderSide, TradeId};

#[test]
fn documented_trade_preserves_direction_and_counters() {
  let trade: SpotAccountTrade = serde_json::from_str(
    r#"{"symbol":"BNBUSDT","id":1002,"orderId":266358,"side":"BUY","price":"1","qty":"2","quoteQty":"2","commission":"0.00105000","commissionAsset":"BNB","time":1755656788798,"counterpartyId":19,"createUpdateId":null,"maker":false,"buyer":true}"#,
  ).unwrap();
  assert_eq!(trade.id(), TradeId::new(1002));
  assert_eq!(trade.side(), Some(OrderSide::Buy));
  assert_eq!(trade.counterparty_id(), Some(19));
  assert_eq!(trade.create_update_id(), None);
  assert!(trade.is_buyer());
  assert!(!trade.is_maker());
  let wire = serde_json::to_value(&trade).unwrap();
  assert_eq!(wire["buyer"], true);
  assert_eq!(wire["maker"], false);
  assert!(wire.get("isBuyer").is_none());
  assert!(wire.get("isMaker").is_none());
}

#[test]
fn legacy_boolean_names_do_not_invent_optional_fields() {
  let trade: SpotAccountTrade = serde_json::from_str(
    r#"{"symbol":"BNBUSDT","id":1002,"orderId":266358,"price":"1","qty":"2","quoteQty":"2","commission":"0.00105000","commissionAsset":"BNB","time":1755656788798,"isBuyer":true,"isMaker":false}"#,
  ).unwrap();
  assert!(trade.is_buyer());
  assert!(!trade.is_maker());
  assert_eq!(trade.side(), None);
  assert_eq!(trade.counterparty_id(), None);
  assert_eq!(trade.create_update_id(), None);
}
