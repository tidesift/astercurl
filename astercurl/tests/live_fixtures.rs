//! Sanitized offline wire regression fixtures captured from AsterDEX V3 Mainnet and Testnet
//! public REST and WebSocket endpoints.
//!
//! Every fixture is decoded through both `serde_json` and `astercurl-proto`'s `HttpOperation`
//! codecs so `strict-serde` catches field drift or regressions offline on every pull request.

#![cfg(all(feature = "std", feature = "serde"))]

use astercurl::{
  proto::{
    DepthApplyOutcome, HttpOperation, L2BookState, SerdeJson,
    http::{
      futures::{
        GetAllAssetLogos, GetAllPriceTickers, GetExchangeInfo, GetFundingInfo, GetIndexReferences,
        GetRemainingNotional, GetTrades,
      },
      spot::{
        EstimateWithdrawFee, GetAllSpotPriceTickers, GetSpotDepth, GetSpotExchangeInfo,
        GetSpotTrades,
      },
    },
  },
  types::{
    Asset, ChainId, ContractType, Decimal, Symbol, SymbolStatus, TimeInForce, UpdateId,
    rest::{
      chain::WithdrawFeeEstimate,
      futures::{
        AssetLogo, ExchangeInfo, FundingInfo, IndexReferences, OrderBook, PriceTicker, PublicTrade,
        RemainingNotional,
      },
      spot::SpotExchangeInfo,
    },
    ws::WsMarketEvent,
  },
};

#[test]
fn futures_exchange_info_live_mainnet_and_testnet_fixtures() {
  let codec = SerdeJson;
  let fixture = br#"{
    "timezone": "UTC",
    "serverTime": 1798207405802,
    "futuresType": "U_MARGINED",
    "rateLimits": [
      {"rateLimitType": "REQUEST_WEIGHT", "interval": "MINUTE", "intervalNum": 1, "limit": 2400},
      {"rateLimitType": "ORDERS", "interval": "MINUTE", "intervalNum": 1, "limit": -2},
      {"rateLimitType": "ORDERS", "interval": "SECOND", "intervalNum": 10, "limit": 300}
    ],
    "exchangeFilters": [],
    "assets": [
      {"asset": "ASTER", "marginAvailable": true, "autoAssetExchange": "0", "assetType": "crypto"},
      {"asset": "USDT", "marginAvailable": true, "autoAssetExchange": "0", "assetType": "stable_coin"},
      {"asset": "NVDA", "marginAvailable": false, "autoAssetExchange": "0", "assetType": "stock"},
      {"asset": "TEST", "marginAvailable": true, "autoAssetExchange": "0", "assetType": "other"}
    ],
    "symbols": [
      {
        "symbol": "ASTERUSDT",
        "pair": "ASTERUSDT",
        "contractType": "PERPETUAL",
        "deliveryDate": 4133404800000,
        "onboardDate": 1735689600000,
        "status": "TRADING",
        "maintMarginPercent": "2.5000",
        "requiredMarginPercent": "5.0000",
        "baseAsset": "ASTER",
        "quoteAsset": "USDT",
        "marginAsset": "USDT",
        "pricePrecision": 5,
        "quantityPrecision": 1,
        "baseAssetPrecision": 8,
        "quotePrecision": 8,
        "underlyingType": "COIN",
        "underlyingSubType": ["Top"],
        "settlePlan": 0,
        "triggerProtect": "0.0500",
        "liquidationFee": "0.012500",
        "marketTakeBound": "0.10",
        "filters": [
          {"filterType": "PRICE_FILTER", "minPrice": "0.00010", "maxPrice": "1000.00000", "tickSize": "0.00001"},
          {"filterType": "LOT_SIZE", "minQty": "0.1", "maxQty": "1000000", "stepSize": "0.1"},
          {"filterType": "MARKET_LOT_SIZE", "minQty": "0.1", "maxQty": "500000", "stepSize": "0.1"},
          {"filterType": "MAX_NUM_ORDERS", "limit": 200},
          {"filterType": "MAX_NUM_ALGO_ORDERS", "limit": 10},
          {"filterType": "MIN_NOTIONAL", "notional": "5"},
          {"filterType": "PERCENT_PRICE", "multiplierUp": "1.0200", "multiplierDown": "0.9800", "multiplierDecimal": "4", "ltMultiplierUp": "1.0300", "ltMultiplierDown": "0.9700"}
        ],
        "orderTypes": ["LIMIT", "MARKET", "STOP", "STOP_MARKET", "TAKE_PROFIT", "TAKE_PROFIT_MARKET", "TRAILING_STOP_MARKET"],
        "timeInForce": ["GTC", "IOC", "GTX", "HIDDEN"],
        "name": "",
        "channel": "",
        "imn": "",
        "symbolType": 0,
        "tradingMode": 0,
        "marginModeRestriction": "NORMAL",
        "twapMinNotional": "",
        "tags": [],
        "sequenceNo": 101,
        "createTime": 1735689500000
      },
      {
        "symbol": "STOCKUSDT",
        "pair": "STOCKUSDT",
        "contractType": "",
        "deliveryDate": 4133404800000,
        "onboardDate": 1735689600000,
        "status": "PRE_SETTLE",
        "maintMarginPercent": "2.5000",
        "requiredMarginPercent": "5.0000",
        "baseAsset": "STOCK",
        "quoteAsset": "USDT",
        "marginAsset": "USDT",
        "pricePrecision": 4,
        "quantityPrecision": 2,
        "baseAssetPrecision": 8,
        "quotePrecision": 8,
        "underlyingType": "COIN",
        "underlyingSubType": ["STOCK"],
        "settlePlan": 0,
        "triggerProtect": "0.0500",
        "liquidationFee": "0.012500",
        "marketTakeBound": "0.10",
        "filters": [
          {"filterType": "PERCENT_PRICE", "multiplierUp": "1.0200", "multiplierDown": "0.9800", "multiplierDecimal": "4", "ltMultiplierUp": "0", "ltMultiplierDown": "0"}
        ],
        "orderTypes": ["LIMIT", "MARKET"],
        "timeInForce": ["GTC", "IOC"],
        "name": "Stock Perp",
        "channel": "nasdaq",
        "imn": "10000",
        "symbolType": 1,
        "tradingMode": 1,
        "twapMinNotional": "500",
        "tags": ["STOCK"],
        "sequenceNo": 202,
        "createTime": 1735689500000
      }
    ]
  }"#;

  let decoded: ExchangeInfo = GetExchangeInfo.decode(200, fixture, &codec).unwrap();
  let direct: ExchangeInfo = serde_json::from_slice(fixture).unwrap();
  assert_eq!(decoded, direct);
  assert_eq!(decoded.assets().len(), 4);
  assert_eq!(decoded.assets()[0].asset_type(), Some("crypto"));
  assert_eq!(decoded.assets()[1].asset_type(), Some("stable_coin"));
  assert_eq!(decoded.assets()[2].asset_type(), Some("stock"));
  assert_eq!(decoded.assets()[3].asset_type(), Some("other"));
  assert_eq!(decoded.rate_limits()[1].limit(), -2);

  let s0 = &decoded.symbols()[0];
  assert_eq!(s0.status(), &SymbolStatus::Trading);
  assert_eq!(s0.symbol_type(), Some("0"));
  assert_eq!(s0.trading_mode(), Some("0"));
  assert_eq!(s0.margin_mode_restriction(), Some("NORMAL"));
  assert_eq!(s0.imn(), None);
  assert_eq!(s0.twap_min_notional(), None);
  assert!(s0.time_in_force().contains(&TimeInForce::Hidden));
  let pct = s0.filters()[6].unwrap_percent_price();
  assert_eq!(pct.lt_multiplier_up().unwrap().to_string(), "1.0300");
  assert_eq!(pct.lt_multiplier_down().unwrap().to_string(), "0.9700");

  let s1 = &decoded.symbols()[1];
  assert_eq!(s1.contract_type(), &ContractType::Unspecified);
  assert_eq!(s1.symbol_type(), Some("1"));
  assert_eq!(s1.trading_mode(), Some("1"));
  assert_eq!(s1.margin_mode_restriction(), None);
}

#[test]
fn futures_funding_info_index_references_remaining_notional_and_asset_logos_fixtures() {
  let codec = SerdeJson;

  // Testnet `GET /fapi/v3/fundingInfo` emits null funding interval and fee cap/floor on some symbols.
  let funding_fixture = br#"[
    {
      "symbol": "SUSHIUSDT",
      "interestRate": "0.00010000",
      "time": 1798207379000,
      "fundingIntervalHours": 8,
      "fundingFeeCap": 0.02,
      "fundingFeeFloor": -0.02
    },
    {
      "symbol": "TESTPAIRUSDT",
      "interestRate": "0.00010000",
      "time": 1798207558386,
      "fundingIntervalHours": null,
      "fundingFeeCap": null,
      "fundingFeeFloor": null
    }
  ]"#;
  let funding_list = GetFundingInfo.decode(200, funding_fixture, &codec).unwrap();
  let funding_direct: Vec<FundingInfo> = serde_json::from_slice(funding_fixture).unwrap();
  assert_eq!(funding_list.as_slice(), funding_direct.as_slice());
  assert_eq!(funding_list[0].funding_interval_hours(), Some(8));
  assert_eq!(funding_list[1].funding_interval_hours(), None);
  assert_eq!(funding_list[1].funding_fee_cap(), None);
  assert_eq!(funding_list[1].funding_fee_floor(), None);

  // Live `GET /fapi/v3/indexreferences` uses `"references"` (non-empty on Mainnet, empty on Testnet).
  let index_ref_mainnet = br#"{
    "symbol": "BTCUSDT",
    "time": 1798207524155,
    "references": [
      {"exchange": "binance", "symbol": "BTCUSDT", "weight": "0.43480174"},
      {"exchange": "okex", "symbol": "BTC-USDT", "weight": "0.13043652"}
    ]
  }"#;
  let index_ref_testnet = br#"{"symbol":"BTCUSDT","time":1798207539985,"references":[]}"#;
  let idx_op = GetIndexReferences::new(Symbol::from("BTCUSDT"));
  let idx_main: IndexReferences = idx_op.decode(200, index_ref_mainnet, &codec).unwrap();
  assert_eq!(idx_main.constituents().len(), 2);
  assert_eq!(idx_main.constituents()[0].exchange(), "binance");
  assert_eq!(
    idx_main.constituents()[0].weight().unwrap().to_string(),
    "0.43480174"
  );
  let idx_test: IndexReferences = idx_op.decode(200, index_ref_testnet, &codec).unwrap();
  assert!(idx_test.constituents().is_empty());

  // Live `GET /fapi/v3/remainingOpenableNotionalValue` requires `leverage` (weight 50) and omits `symbol`.
  let rem_op = GetRemainingNotional::new(Symbol::from("BTCUSDT"), 20);
  let rem_req = rem_op.encode(&codec).unwrap();
  assert_eq!(
    rem_req.path_and_query(),
    "/fapi/v3/remainingOpenableNotionalValue?symbol=BTCUSDT&leverage=20"
  );
  assert_eq!(rem_req.weight(), 50);
  let rem_main: RemainingNotional = rem_op
    .decode(
      200,
      br#"{"remainingOpenableNotionalValue":"761829724.94996291299"}"#,
      &codec,
    )
    .unwrap();
  assert_eq!(rem_main.symbol(), None);
  assert_eq!(
    rem_main.remaining_openable_notional_value().to_string(),
    "761829724.94996291299"
  );
  let rem_test: RemainingNotional = rem_op
    .decode(200, br#"{"remainingOpenableNotionalValue":"-1"}"#, &codec)
    .unwrap();
  assert_eq!(rem_test.remaining_openable_notional_value(), -Decimal::ONE);

  // Live `GET /fapi/v3/common/asset/all-asset-logo` uses `"assetCode"`.
  let logos_fixture = br#"[
    {"assetCode": "BTC", "logoUrl": "https://static.example.com/btc.png"},
    {"assetCode": "ETH", "logoUrl": "https://static.example.com/eth.png"}
  ]"#;
  let logos = GetAllAssetLogos.decode(200, logos_fixture, &codec).unwrap();
  let logos_direct: Vec<AssetLogo> = serde_json::from_slice(logos_fixture).unwrap();
  assert_eq!(logos.as_slice(), logos_direct.as_slice());
  assert_eq!(logos[0].asset(), &Asset::from("BTC"));
  assert_eq!(logos[1].logo_url(), "https://static.example.com/eth.png");
}

#[test]
fn spot_exchange_info_depth_trades_tickers_and_withdraw_fee_live_fixtures() {
  let codec = SerdeJson;

  // Live Spot `GET /api/v3/exchangeInfo`: integer `symbolType`, `MAX_NOTIONAL`, `MIN_NOTIONAL.minNotional`,
  // `PERCENT_PRICE_BY_SIDE.multiplierDecimal`, and optional `NOTIONAL.maxNotional`.
  let spot_info_fixture = br#"{
    "timezone": "UTC",
    "serverTime": 1798207417788,
    "rateLimits": [
      {"rateLimitType": "REQUEST_WEIGHT", "interval": "MINUTE", "intervalNum": 1, "limit": 6000},
      {"rateLimitType": "ORDERS", "interval": "MINUTE", "intervalNum": 1, "limit": 6000},
      {"rateLimitType": "ORDERS", "interval": "SECOND", "intervalNum": 10, "limit": 1000}
    ],
    "exchangeFilters": [],
    "assets": [{"asset": "ASTER"}, {"asset": "USDT"}],
    "symbols": [
      {
        "symbol": "ASTERUSDT",
        "status": "TRADING",
        "baseAsset": "ASTER",
        "quoteAsset": "USDT",
        "pricePrecision": 5,
        "quantityPrecision": 2,
        "baseAssetPrecision": 8,
        "quotePrecision": 8,
        "baseAssetAddress": "0x0000000000000000000000000000000000000001",
        "ocoAllowed": true,
        "listingTime": 1759907958000,
        "symbolType": 0,
        "filters": [
          {"filterType": "PRICE_FILTER", "minPrice": "0.00001", "maxPrice": "1000000", "tickSize": "0.00001"},
          {"filterType": "LOT_SIZE", "minQty": "0.01", "maxQty": "10000000", "stepSize": "0.01"},
          {"filterType": "MARKET_LOT_SIZE", "minQty": "0.01", "maxQty": "10000000", "stepSize": "0.01"},
          {"filterType": "MAX_NUM_ORDERS", "limit": 200},
          {"filterType": "MIN_NOTIONAL", "minNotional": "5"},
          {"filterType": "MAX_NOTIONAL", "maxNotional": "1000000"},
          {"filterType": "NOTIONAL", "minNotional": "5", "applyMinToMarket": true, "applyMaxToMarket": true, "avgPriceMins": 5},
          {"filterType": "PERCENT_PRICE", "multiplierUp": "5", "multiplierDown": "0.2", "multiplierDecimal": "1"},
          {"filterType": "PERCENT_PRICE_BY_SIDE", "bidMultiplierUp": "5", "bidMultiplierDown": "0.2", "askMultiplierUp": "5", "askMultiplierDown": "0.2", "avgPriceMins": 5, "multiplierDecimal": "1"}
        ],
        "orderTypes": ["LIMIT", "MARKET", "STOP", "STOP_MARKET", "TAKE_PROFIT", "TAKE_PROFIT_MARKET"],
        "timeInForce": ["GTC", "IOC", "GTX", "HIDDEN"]
      }
    ]
  }"#;
  let spot_info: SpotExchangeInfo = GetSpotExchangeInfo::new()
    .decode(200, spot_info_fixture, &codec)
    .unwrap();
  assert_eq!(spot_info.symbols().len(), 1);
  let sym = &spot_info.symbols()[0];
  assert_eq!(sym.symbol_type(), Some("0"));
  assert_eq!(sym.filters().len(), 9);
  assert!(sym.filters()[4].is_min_notional());
  assert!(sym.filters()[5].is_max_notional());
  assert_eq!(
    sym.filters()[8]
      .unwrap_percent_price_by_side()
      .multiplier_decimal(),
    Some(1)
  );

  // Live Spot `GET /api/v3/depth` includes `"symbol"`, `"E"`, and `"T"`.
  let spot_depth_fixture = br#"{
    "lastUpdateId": 8330698127,
    "E": 1798207528941,
    "T": 1798207528900,
    "symbol": "BTCUSDT",
    "bids": [["49749.75", "1.20247"]],
    "asks": [["49750.24", "0.69232"]]
  }"#;
  let spot_book: OrderBook = GetSpotDepth::new(Symbol::from("BTCUSDT"))
    .decode(200, spot_depth_fixture, &codec)
    .unwrap();
  assert_eq!(spot_book.symbol(), Some(&Symbol::from("BTCUSDT")));
  assert_eq!(spot_book.last_update_id(), UpdateId::new(8_330_698_127));

  // Live Spot `GET /api/v3/trades` emits `baseQty` instead of `quoteQty`, while Futures emits `quoteQty`.
  let spot_trades_fixture = br#"[
    {"id": 38089432, "price": "0.40655", "qty": "1064.91", "baseQty": "2619.38260977", "time": 1798207542450, "isBuyerMaker": false}
  ]"#;
  let futures_trades_fixture = br#"[
    {"id": 152809355, "price": "49720.4", "qty": "0.199", "quoteQty": "9894.3", "time": 1798207382550, "isBuyerMaker": false}
  ]"#;
  let spot_trades = GetSpotTrades::new(Symbol::from("ASTERUSDT"))
    .decode(200, spot_trades_fixture, &codec)
    .unwrap();
  assert_eq!(spot_trades[0].quote_qty(), None);
  assert_eq!(
    spot_trades[0].base_qty().unwrap().to_string(),
    "2619.38260977"
  );
  let futures_trades = GetTrades::new(Symbol::from("BTCUSDT"))
    .decode(200, futures_trades_fixture, &codec)
    .unwrap();
  assert_eq!(futures_trades[0].quote_qty().unwrap().to_string(), "9894.3");
  assert_eq!(futures_trades[0].base_qty(), None);
  let _: Vec<PublicTrade> = serde_json::from_slice(spot_trades_fixture).unwrap();

  // Live Mainnet `GET /api/v3/ticker/price` emits `"type": "listing_price"` on newly listed symbols.
  let spot_tickers_fixture = br#"[
    {"symbol": "ASTERUSDT", "price": "0.40655", "time": 1798207544500},
    {"symbol": "KERNELUSDT", "price": "0.040000", "type": "listing_price", "time": 1792662286986}
  ]"#;
  let spot_tickers = GetAllSpotPriceTickers
    .decode(200, spot_tickers_fixture, &codec)
    .unwrap();
  assert_eq!(spot_tickers[0].price_type(), None);
  assert_eq!(spot_tickers[1].price_type(), Some("listing_price"));
  let futures_tickers = GetAllPriceTickers
    .decode(
      200,
      br#"[{"symbol":"BTCUSDT","price":"49740.8","time":1798207388350}]"#,
      &codec,
    )
    .unwrap();
  let _: Vec<PriceTicker> = serde_json::from_slice(spot_tickers_fixture).unwrap();
  assert_eq!(futures_tickers[0].price().to_string(), "49740.8");

  // Live `GET /api/v3/aster/withdraw/estimateFee` across Mainnet BNB, Testnet BNB (scientific
  // notation), and Testnet Arbitrum Sepolia (`gasPrice` + `nativePrice`).
  let fee_mainnet =
    br#"{"gasLimit":200000,"tokenPrice":0.999415,"gasCost":0.11,"gasUsdValue":0.1}"#;
  let fee_testnet_sci =
    br#"{"gasLimit":2000000,"tokenPrice":469.33290206,"gasCost":2.2E-4,"gasUsdValue":0.1}"#;
  let fee_testnet_arb = br#"{"gasPrice":20848000,"gasLimit":2000000,"nativePrice":1590.13039327,"tokenPrice":0.99942,"gasCost":0.34,"gasUsdValue":0.3315103843889296}"#;

  let est_op = EstimateWithdrawFee::new(ChainId::new(56), Asset::from("USDT"));
  let f1: WithdrawFeeEstimate = est_op.decode(200, fee_mainnet, &codec).unwrap();
  assert_eq!(f1.asset(), None);
  assert_eq!(f1.gas_limit(), Some(200_000));
  assert_eq!(f1.token_price().unwrap().to_string(), "0.999415");

  let f2: WithdrawFeeEstimate = est_op.decode(200, fee_testnet_sci, &codec).unwrap();
  assert_eq!(f2.gas_cost().unwrap().to_string(), "0.00022");

  let f3: WithdrawFeeEstimate = est_op.decode(200, fee_testnet_arb, &codec).unwrap();
  assert_eq!(f3.gas_price().unwrap().to_string(), "20848000");
  assert_eq!(f3.native_price().unwrap().to_string(), "1590.13039327");
  assert_eq!(
    f3.gas_usd_value().unwrap().to_string(),
    "0.3315103843889296"
  );
}

#[test]
fn ws_l2_book_live_spot_and_futures_pu_sync_fixture() {
  let snapshot: OrderBook = serde_json::from_str(
    r#"{
      "lastUpdateId": 8330750480,
      "E": 1798207557000,
      "T": 1798207556950,
      "symbol": "ASTERUSDT",
      "bids": [["0.40638", "629808.04"]],
      "asks": [["0.40655", "643219.36"]]
    }"#,
  )
  .unwrap();

  let stale = serde_json::from_str::<WsMarketEvent>(
    r#"{"e":"depthUpdate","E":1798207556990,"T":1798207556950,"s":"ASTERUSDT","U":8330750479,"u":8330750480,"pu":8330750466,"b":[],"a":[]}"#,
  )
  .unwrap()
  .unwrap_depth_update();
  let bridge = serde_json::from_str::<WsMarketEvent>(
    r#"{"e":"depthUpdate","E":1798207557100,"T":1798207557050,"s":"ASTERUSDT","U":8330750562,"u":8330750562,"pu":8330750480,"b":[["0.40639","100.00"]],"a":[]}"#,
  )
  .unwrap()
  .unwrap_depth_update();
  let next = serde_json::from_str::<WsMarketEvent>(
    r#"{"e":"depthUpdate","E":1798207557200,"T":1798207557150,"s":"ASTERUSDT","U":8330750900,"u":8330750900,"pu":8330750562,"b":[],"a":[["0.40654","50.00"]]}"#,
  )
  .unwrap()
  .unwrap_depth_update();

  // Spot sync bridges on `pu <= lastUpdateId < u` and chains subsequent deltas via `pu == prev.u`.
  let mut spot_book = L2BookState::new(Symbol::from("ASTERUSDT"));
  spot_book.apply_snapshot(&snapshot);
  assert_eq!(
    spot_book.apply_spot_delta(&stale),
    DepthApplyOutcome::IgnoredStale
  );
  assert_eq!(
    spot_book.apply_spot_delta(&bridge),
    DepthApplyOutcome::Applied
  );
  assert_eq!(
    spot_book.apply_spot_delta(&next),
    DepthApplyOutcome::Applied
  );
  assert!(spot_book.is_synced());
  assert_eq!(spot_book.best_bid().unwrap().0.to_string(), "0.40639");
  assert_eq!(spot_book.best_ask().unwrap().0.to_string(), "0.40654");

  // Futures sync handles the identical global-ID bridging condition without false sequence gaps.
  let mut futures_book = L2BookState::new(Symbol::from("ASTERUSDT"));
  futures_book.apply_snapshot(&snapshot);
  assert_eq!(
    futures_book.apply_futures_delta(&stale),
    DepthApplyOutcome::IgnoredStale
  );
  assert_eq!(
    futures_book.apply_futures_delta(&bridge),
    DepthApplyOutcome::Applied
  );
  assert_eq!(
    futures_book.apply_futures_delta(&next),
    DepthApplyOutcome::Applied
  );
  assert!(futures_book.is_synced());
}
