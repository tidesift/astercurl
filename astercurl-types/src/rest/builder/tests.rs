use std::string::ToString;

use super::{BuilderPage, BuilderUserTrade};
use crate::{OrderSide, TradeId};

#[test]
fn builder_trade_page_keeps_fees_pagination_and_omitted_users() {
  let page: BuilderPage<BuilderUserTrade> = serde_json::from_str(
    r#"{
      "total":42,"currentPage":2,"totalPages":3,"pageSize":37,"hasMore":true,
      "rows":[{
        "tradeId":698759,"insertTime":1751500000000,"symbol":"BTCUSDT",
        "positionSide":"SHORT","price":"7819.01","qty":"0.002",
        "baseAsset":"BTC","baseType":"CRYPTO","quoteAsset":"USDT",
        "side":"SELL","activeBuy":false,"feeAsset":"USDT","totalQuota":"15.63802",
        "fee":"-0.07819010","orderId":25851813,"realizedProfit":"-0.91539999",
        "marginAsset":"USDT","userAddress":"0x1111111111111111111111111111111111111111",
        "builderFee":"0.00050000"
      }],
      "errors":[
        {"address":"0x2222222222222222222222222222222222222222","errorMsg":"privacy enabled"},
        {"address":"0x3333333333333333333333333333333333333333","errorMsg":"not bound"}
      ]
    }"#,
  )
  .unwrap();
  assert_eq!(page.total(), 42);
  assert_eq!(page.current_page(), 2);
  assert_eq!(page.total_pages(), 3);
  assert_eq!(page.page_size(), 37);
  assert!(page.has_more());
  let trade = &page.rows()[0];
  assert_eq!(trade.trade_id(), TradeId::new(698759));
  assert_eq!(trade.side(), OrderSide::Sell);
  assert!(!trade.active_buy());
  assert_eq!(trade.total_quota().to_string(), "15.63802");
  assert_eq!(trade.fee().to_string(), "-0.07819010");
  assert_eq!(trade.builder_fee().unwrap().to_string(), "0.00050000");
  assert_eq!(trade.realized_profit().to_string(), "-0.91539999");
  assert_eq!(trade.base_type(), "CRYPTO");
  let errors = page.errors().unwrap();
  assert_eq!(errors.len(), 2);
  assert_eq!(
    errors[0].address().as_str(),
    "0x2222222222222222222222222222222222222222"
  );
  assert_eq!(errors[0].error_msg(), "privacy enabled");
  assert_eq!(errors[1].error_msg(), "not bound");
}

#[test]
fn absent_and_empty_error_lists_stay_distinct() {
  let absent: BuilderPage<BuilderUserTrade> = serde_json::from_str(
    r#"{"total":0,"currentPage":1,"totalPages":0,"pageSize":50,"hasMore":false}"#,
  )
  .unwrap();
  let empty: BuilderPage<BuilderUserTrade> = serde_json::from_str(
    r#"{"total":0,"currentPage":1,"totalPages":0,"pageSize":50,"hasMore":false,"errors":[]}"#,
  )
  .unwrap();
  assert!(absent.errors().is_none());
  assert_eq!(empty.errors().unwrap().len(), 0);
}
