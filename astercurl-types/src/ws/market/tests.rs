use std::string::ToString;

use crate::{
  Decimal, TradeId,
  ws::{WsCombinedEnvelope, WsUserEvent},
};

use super::WsMarketEvent;

#[test]
fn limited_and_incremental_depth_are_distinct_and_round_trip() {
  let limited = r#"{"e":"depthUpdate","E":123456789,"T":123456788,"s":"BTCUSDT","U":100,"u":120,"pu":99,"bids":[["0.0024","10"]],"asks":[["0.0026","100"]]}"#;
  let event: WsMarketEvent = serde_json::from_str(limited).unwrap();
  let WsMarketEvent::SpotPartialDepth(depth) = &event else {
    panic!("expected limited depth")
  };
  assert_eq!(depth.bids()[0][0].to_string(), "0.0024");
  assert_eq!(depth.bids()[0][1], Decimal::from(10_u32));
  let encoded = serde_json::to_value(&event).unwrap();
  assert!(encoded.get("bids").is_some());
  assert!(encoded.get("b").is_none());
  assert_eq!(
    serde_json::from_value::<WsMarketEvent>(encoded).unwrap(),
    event
  );

  let incremental = r#"{"e":"depthUpdate","E":123456789,"T":123456788,"s":"BTCUSDT","U":100,"u":120,"pu":99,"b":[["5.4","10"]],"a":[["5.6","100"]]}"#;
  let event: WsMarketEvent = serde_json::from_str(incremental).unwrap();
  let WsMarketEvent::DepthUpdate(depth) = &event else {
    panic!("expected incremental depth")
  };
  assert_eq!(depth.bids()[0][0].to_string(), "5.4");
  let encoded = serde_json::to_value(&event).unwrap();
  assert!(encoded.get("b").is_some());
  assert!(encoded.get("bids").is_none());
  assert_eq!(
    serde_json::from_value::<WsMarketEvent>(encoded).unwrap(),
    event
  );
}

#[test]
fn combined_public_trade_preserves_hash_and_both_participants() {
  let input = r#"{"stream":"btcusdt@tradepro","data":{"e":"tradepro","E":1773751963081,"T":1773751963079,"s":"BTCUSDT","t":128884613,"p":"73685.5","q":"0.297","h":"0X0000000000000000000000000000000000000000000000000000000000000000","m":["taker","maker"]}}"#;
  let env: WsCombinedEnvelope<WsMarketEvent> = serde_json::from_str(input).unwrap();
  let WsMarketEvent::TradePro(trade) = env.data() else {
    panic!("expected public trade")
  };
  assert_eq!(trade.trade_id(), TradeId::new(128884613));
  assert_eq!(trade.quantity().to_string(), "0.297");
  assert_eq!(
    trade.transaction_hash().as_str(),
    "0X0000000000000000000000000000000000000000000000000000000000000000"
  );
  assert_eq!(trade.participants().len(), 2);
  assert_eq!(trade.participants()[0].as_str(), "taker");
  assert_eq!(trade.participants()[1].as_str(), "maker");
  let encoded = serde_json::to_value(&env).unwrap();
  assert_eq!(
    serde_json::from_value::<WsCombinedEnvelope<WsMarketEvent>>(encoded).unwrap(),
    env
  );
}

#[test]
fn legacy_user_tradepro_keeps_boolean_maker_flag() {
  let input = r#"{"e":"tradepro","E":1,"s":"BTCUSDT","t":12,"p":"2.5","q":"3.0","m":true}"#;
  assert!(serde_json::from_str::<WsMarketEvent>(input).is_err());
  let event: WsUserEvent = serde_json::from_str(input).unwrap();
  let WsUserEvent::TradePro(trade) = event else {
    panic!("expected user trade")
  };
  assert_eq!(trade.is_maker(), Some(true));
}
