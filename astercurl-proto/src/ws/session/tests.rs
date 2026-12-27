use astercurl_types::{Decimal, OrderId, ws::WsUserEvent};
use std::string::ToString;

use crate::SerdeJson;

use super::{WsEvent, WsSession, WsSessionConfig};

#[test]
fn spot_user_updates_and_futures_order_updates_dispatch_separately() {
  let mut session = WsSession::new(WsSessionConfig::new());
  session.on_connected(0, &SerdeJson).unwrap();
  assert_eq!(session.poll_event(), Some(WsEvent::Connected));

  let execution = r#"{
    "e":"executionReport","E":1649926447209,"s":"ADA25SLP25","c":"Xzh0gnxT41PStbwqOtXnjD",
    "S":"SELL","o":"LIMIT","f":"GTC","q":"10.001000","p":"19.1000000000",
    "ap":"19.0999999955550656","P":"0","x":"TRADE","X":"PARTIALLY_FILLED","i":27,
    "l":"1","z":"8.999000","L":"19.1000000000","n":"0.00382000","N":"SLP25",
    "T":1649926447190,"t":18,"m":true,"ot":"LIMIT","O":0,"Z":"171.88089996",
    "Y":"19.1000000000000000","Q":"0"
  }"#;
  session.on_text(execution, 1, &SerdeJson).unwrap();
  let Some(WsEvent::UserEvent(event)) = session.poll_event() else {
    panic!("expected user event")
  };
  let WsUserEvent::SpotExecutionReport(order) = *event else {
    panic!("expected Spot order")
  };
  assert_eq!(order.order_id(), OrderId::new(27));
  assert_eq!(order.last_filled_qty(), Decimal::from(1_u32));
  assert_eq!(order.accumulated_filled_qty().to_string(), "8.999000");
  assert_eq!(order.commission().unwrap().to_string(), "0.00382000");
  assert_eq!(order.commission_asset().unwrap().as_str(), "SLP25");
  assert_eq!(order.execution_type().as_str(), "TRADE");

  let rejected = execution.replace("\"x\":\"TRADE\"", "\"x\":\"REJECTED\"");
  session.on_text(&rejected, 1, &SerdeJson).unwrap();
  let Some(WsEvent::UserEvent(event)) = session.poll_event() else {
    panic!("expected user event")
  };
  let WsUserEvent::SpotExecutionReport(order) = *event else {
    panic!("expected Spot order")
  };
  assert_eq!(order.execution_type().as_str(), "REJECTED");

  let balance = r#"{"e":"outboundAccountPosition","E":1649926447205,"T":1649926447190,"m":"WITHDRAW","B":[{"a":"SLP25","f":"10282.42029415","l":"653.00000001"},{"a":"ADA25","f":"9916.96229880","l":"34.00510000"}]}"#;
  session.on_text(balance, 2, &SerdeJson).unwrap();
  let Some(WsEvent::UserEvent(event)) = session.poll_event() else {
    panic!("expected user event")
  };
  let WsUserEvent::SpotAccountPosition(account) = *event else {
    panic!("expected Spot balances")
  };
  assert_eq!(account.balances().len(), 2);
  assert_eq!(account.balances()[0].asset().as_str(), "SLP25");
  assert_eq!(account.balances()[0].free().to_string(), "10282.42029415");
  assert_eq!(account.balances()[0].locked().to_string(), "653.00000001");

  let futures = r#"{"e":"ORDER_TRADE_UPDATE","E":2,"T":1,"o":{"s":"BTCUSDT","c":"cli-01","S":"BUY","o":"LIMIT","f":"GTC","q":"1","p":"100","ap":"100","sp":"0","x":"TRADE","X":"FILLED","i":42,"l":"1","z":"1","L":"100","T":1,"t":77,"m":true,"R":false,"wt":"CONTRACT_PRICE","ot":"LIMIT","ps":"BOTH","rp":"0"}}"#;
  session.on_text(futures, 3, &SerdeJson).unwrap();
  assert!(
    matches!(session.poll_event(), Some(WsEvent::UserEvent(event)) if matches!(*event, WsUserEvent::OrderTradeUpdate(_)))
  );

  session
    .on_text(
      r#"{"id":7,"code":2,"msg":"Invalid request"}"#,
      4,
      &SerdeJson,
    )
    .unwrap();
  assert!(
    matches!(session.poll_event(), Some(WsEvent::ServerError { id: Some(7), error }) if error.code().get() == 2)
  );
  session
    .on_text(
      r#"{"id":8,"error":{"code":-1000,"msg":"rejected"}}"#,
      5,
      &SerdeJson,
    )
    .unwrap();
  assert!(
    matches!(session.poll_event(), Some(WsEvent::ServerError { id: Some(8), error }) if error.code().get() == -1000)
  );
}

#[test]
fn depth_and_tradepro_streams_dispatch_without_changing_legacy_user_events() {
  use astercurl_types::ws::WsMarketEvent;

  let mut session = WsSession::new(WsSessionConfig::new());
  session.on_connected(0, &SerdeJson).unwrap();
  assert_eq!(session.poll_event(), Some(WsEvent::Connected));

  let partial = r#"{"e":"depthUpdate","E":1,"T":1,"s":"BTCUSDT","U":100,"u":120,"pu":99,"bids":[["0.0024","10"]],"asks":[["0.0026","100"]]}"#;
  session.on_text(partial, 1, &SerdeJson).unwrap();
  assert!(
    matches!(session.poll_event(), Some(WsEvent::MarketEvent(event)) if matches!(*event, WsMarketEvent::SpotPartialDepth(_)))
  );

  let incremental = r#"{"e":"depthUpdate","E":1,"T":1,"s":"BTCUSDT","U":100,"u":120,"pu":99,"b":[["5.4","10"]],"a":[["5.6","100"]]}"#;
  session.on_text(incremental, 2, &SerdeJson).unwrap();
  assert!(
    matches!(session.poll_event(), Some(WsEvent::MarketEvent(event)) if matches!(*event, WsMarketEvent::DepthUpdate(_)))
  );

  let combined = r#"{"stream":"btcusdt@tradepro","data":{"e":"tradepro","E":1773751963081,"T":1773751963079,"s":"BTCUSDT","t":128884613,"p":"73685.5","q":"0.297","h":"0X0000000000000000000000000000000000000000000000000000000000000000","m":["taker","maker"]}}"#;
  session.on_text(combined, 3, &SerdeJson).unwrap();
  let Some(WsEvent::CombinedMarketEvent { stream, event }) = session.poll_event() else {
    panic!("expected combined market event")
  };
  assert_eq!(stream.as_str(), "btcusdt@tradepro");
  let WsMarketEvent::TradePro(trade) = *event else {
    panic!("expected public trade")
  };
  assert_eq!(trade.trade_id().get(), 128884613);
  assert_eq!(trade.participants().len(), 2);
  assert_eq!(
    trade.transaction_hash().as_str(),
    "0X0000000000000000000000000000000000000000000000000000000000000000"
  );

  let legacy = r#"{"e":"tradepro","E":1,"s":"BTCUSDT","t":12,"p":"2.5","q":"3.0","m":true}"#;
  session.on_text(legacy, 4, &SerdeJson).unwrap();
  let Some(WsEvent::UserEvent(event)) = session.poll_event() else {
    panic!("expected user trade")
  };
  let WsUserEvent::TradePro(trade) = *event else {
    panic!("expected user trade")
  };
  assert_eq!(trade.is_maker(), Some(true));
}
