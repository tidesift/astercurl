use core::{mem::size_of, str::FromStr, time::Duration};
use std::string::ToString;

use crate::{
  ASTER_MAINNET_CHAIN_ID, ASTER_TESTNET_CHAIN_ID, AccountPrivacyStatus, AggTradeId,
  AsterChainNetwork, ChainId, ChaseOffsetType, ChaseQuantityUnit, Decimal, Empty, ErrorCode,
  KlineInterval, MAX_NONCE_WINDOW_MS, MIN_NONCE_WINDOW_MS, MarginType, NewOrderRespType, NonceUs,
  NonceWindow, OrderId, OrderSide, PegPriceType, PositionSide, RateLimitInterval, StpMode,
  StrategyType, ThinVec, TimestampMs, TradeId, UpdateId, Utf8Bytes, WalletTransferKind,
  WorkingType, WsControlMethod, ZERO_EVM_ADDRESS,
  rest::futures::{Kline, ServerTime},
};

#[test]
fn decimal_exact_precision_and_arithmetic() {
  // Live AsterDEX mainnet extremes: 13 digits / scale 8.
  let price = Decimal::from_str_exact("46507.20000000").unwrap();
  assert_eq!(price.to_string(), "46507.20000000");
  assert_eq!(price.normalize().to_string(), "46507.2");
  assert_eq!(price.scale(), 8);

  let small = Decimal::from_str("0.00010000").unwrap();
  assert_eq!(small.scale(), 8);
  assert_eq!(small.to_string(), "0.00010000");
  assert!(small.is_positive());
  assert!(!small.is_negative());
  assert!(!small.is_zero());

  let neg = -Decimal::ONE;
  assert!(neg.is_negative());
  assert_eq!(neg.abs(), Decimal::ONE);
  assert!(Decimal::ZERO.is_zero());
  assert!(!Decimal::ZERO.is_negative());
  assert!(!Decimal::ZERO.is_positive());

  let cap = Decimal::from_scaled_u64(1, 3).unwrap();
  assert_eq!(cap.to_string(), "0.001");
  assert_eq!(
    Decimal::from_scaled_i64(-250, 2).unwrap().to_string(),
    "-2.50"
  );
  assert!(Decimal::from_scaled_u64(1, 29).is_none());

  assert_eq!(
    Decimal::from(2_u32).checked_add(Decimal::from(3_u32)),
    Some(Decimal::from(5_u32))
  );
  assert_eq!(
    Decimal::TEN.checked_sub(Decimal::ONE),
    Some(Decimal::from(9_u32))
  );
  assert_eq!(
    Decimal::TEN.checked_mul(Decimal::TEN),
    Some(Decimal::from(100_u32))
  );
  assert_eq!(Decimal::TEN.checked_div(Decimal::ZERO), None);
  assert!(Decimal::from_str_exact("not-a-decimal").is_err());
}

#[test]
fn core_ids_nonces_timestamps_and_error_codes() {
  assert_eq!(OrderId::new(1001).get(), 1001);
  assert_eq!(OrderId::from_str("1001").unwrap(), OrderId::new(1001));
  assert_eq!(TradeId::new(2002).get(), 2002);
  assert_eq!(AggTradeId::new(3003).get(), 3003);
  assert_eq!(UpdateId::new(705_075_280_127).get(), 705_075_280_127);
  assert_eq!(
    NonceUs::new(1_797_007_823_043_123).to_string(),
    "1797007823043123"
  );
  assert_eq!(ASTER_MAINNET_CHAIN_ID, ChainId::new(1666));
  assert_eq!(ASTER_TESTNET_CHAIN_ID, ChainId::new(714));
  assert_eq!(ZERO_EVM_ADDRESS.len(), 42);

  assert!(NonceWindow::try_new(0).is_err());
  assert_eq!(
    NonceWindow::try_new(MIN_NONCE_WINDOW_MS)
      .unwrap()
      .as_millis(),
    1
  );
  assert_eq!(
    NonceWindow::try_new(MAX_NONCE_WINDOW_MS)
      .unwrap()
      .as_millis(),
    60_000
  );
  assert!(NonceWindow::try_new(60_001).is_err());

  let ts = TimestampMs::new(1_797_007_823_043);
  assert!(!ts.is_zero());
  assert_eq!(ts.as_millis(), 1_797_007_823_043);
  assert!(TimestampMs::ZERO.is_zero());

  assert!(ErrorCode::TOO_MANY_REQUESTS.is_rate_limit());
  assert!(ErrorCode::TOO_MANY_ORDERS.is_rate_limit());
  assert!(!ErrorCode::BAD_SYMBOL.is_rate_limit());
  assert!(ErrorCode::INVALID_SIGNATURE.is_auth_error());
  assert!(ErrorCode::DEPOSIT_REQUIRED.is_deposit_required());
  assert!(ErrorCode::NONCE_WINDOW_EXPIRED.is_nonce_window_expired());
  assert!(ErrorCode::TIMEOUT.is_execution_unknown());
  assert_eq!(ErrorCode::DEPOSIT_REQUIRED.get(), -5050);
  assert_eq!(ErrorCode::NONCE_WINDOW_EXPIRED.get(), -4227);
  assert_eq!(ErrorCode::MARK_PRICE_UNAVAILABLE.get(), -4125);
  assert_eq!(ErrorCode::STRATEGY_SANITY_CHECK_FAILED.get(), -4142);

  assert_eq!(size_of::<ThinVec<u8>>(), size_of::<usize>());
  assert_eq!(size_of::<Option<ThinVec<u8>>>(), size_of::<usize>());
  assert_eq!(Utf8Bytes::from_static("BTCUSDT").as_str(), "BTCUSDT");
  assert_eq!(Utf8Bytes::copy_from_str("ASTER").as_str(), "ASTER");
  assert_eq!(
    Decimal::try_from(Utf8Bytes::from_static("46507.20000000")).unwrap(),
    Decimal::from_str_exact("46507.20000000").unwrap()
  );
  assert_eq!(
    OrderSide::try_from(Utf8Bytes::from_static("BUY")).unwrap(),
    OrderSide::Buy
  );
  fn default_of<T: Default>() -> T {
    T::default()
  }
  assert_eq!(Empty, default_of::<Empty>());
  assert_eq!(ServerTime::new(ts).server_time(), ts);

  let bar = Kline::new(
    ts,
    Decimal::TEN,
    Decimal::TEN,
    Decimal::ONE,
    Decimal::TEN,
    Decimal::ONE,
    TimestampMs::new(ts.as_millis() + 59_999),
    Decimal::TEN,
    12,
    Decimal::ONE,
    Decimal::TEN,
  );
  assert_eq!(bar.open_time(), ts);
  assert_eq!(bar.number_of_trades(), 12);
}

#[test]
fn closed_enums_round_trip() {
  assert_eq!(OrderSide::Buy.opposite(), OrderSide::Sell);
  assert_eq!(OrderSide::Sell.opposite(), OrderSide::Buy);
  assert_eq!(PositionSide::Long.opposite(), PositionSide::Short);
  assert_eq!(PositionSide::Short.opposite(), PositionSide::Long);
  assert_eq!(PositionSide::Both.opposite(), PositionSide::Both);

  assert_eq!(
    WorkingType::from_str("MARK_PRICE").unwrap(),
    WorkingType::MarkPrice
  );
  assert_eq!(
    WorkingType::from_str("CONTRACT_PRICE").unwrap(),
    WorkingType::ContractPrice
  );
  assert_eq!(
    PegPriceType::from_str("COUNTERPARTY_1").unwrap(),
    PegPriceType::Counterparty1
  );
  assert_eq!(
    PegPriceType::from_str("QUEUE_1").unwrap(),
    PegPriceType::Queue1
  );
  assert_eq!(
    StpMode::from_str("EXPIRE_TAKER").unwrap(),
    StpMode::ExpireTaker
  );
  assert_eq!(
    StpMode::from_str("EXPIRE_MAKER").unwrap(),
    StpMode::ExpireMaker
  );
  assert_eq!(
    StpMode::from_str("EXPIRE_BOTH").unwrap(),
    StpMode::ExpireBoth
  );
  assert_eq!(
    ChaseQuantityUnit::from_str("QUOTE").unwrap(),
    ChaseQuantityUnit::Quote
  );
  assert_eq!(
    ChaseOffsetType::from_str("PERCENTAGE").unwrap(),
    ChaseOffsetType::Percentage
  );
  assert_eq!(
    StrategyType::from_str("OTOCO").unwrap(),
    StrategyType::Otoco
  );
  assert_eq!(
    RateLimitInterval::Minute.as_duration(),
    Duration::from_secs(60)
  );
  assert_eq!(
    AccountPrivacyStatus::from_str("PRIVATE").unwrap(),
    AccountPrivacyStatus::Private
  );
  assert_eq!(MarginType::from_str("cross").unwrap(), MarginType::Crossed);
  assert_eq!(
    MarginType::from_str("isolated").unwrap(),
    MarginType::Isolated
  );
  assert_eq!(
    WalletTransferKind::from_str("FUTURE_SPOT").unwrap(),
    WalletTransferKind::FutureSpot
  );
  assert_eq!(
    AsterChainNetwork::from_str("Mainnet").unwrap(),
    AsterChainNetwork::Mainnet
  );
  assert_eq!(
    NewOrderRespType::from_str("FULL").unwrap(),
    NewOrderRespType::Full
  );
  assert_eq!(
    WsControlMethod::from_str("SET_PROPERTY").unwrap(),
    WsControlMethod::SetProperty
  );

  assert_eq!(
    KlineInterval::from_str("15m").unwrap().as_duration(),
    Some(Duration::from_secs(900))
  );
  assert_eq!(KlineInterval::from_str("1M").unwrap().as_duration(), None);
  assert!(KlineInterval::from_str("2m").is_err());
}

#[cfg(feature = "serde")]
#[test]
fn core_serde_kline_tuple_empty_and_decimal() {
  let kline_json = r#"[
    1797007800000,
    "95000.10000000",
    "95250.50000000",
    "94900.00000000",
    "95120.75000000",
    "124.500",
    1797007859999,
    "11842533.37500000",
    412,
    "65.250",
    "6206628.93750000",
    "0"
  ]"#;
  let kline: Kline = serde_json::from_str(kline_json).unwrap();
  assert_eq!(kline.open_time(), TimestampMs::new(1_797_007_800_000));
  assert_eq!(kline.open().to_string(), "95000.10000000");
  assert_eq!(kline.close().to_string(), "95120.75000000");
  assert_eq!(kline.close_time(), TimestampMs::new(1_797_007_859_999));
  assert_eq!(kline.number_of_trades(), 412);

  let encoded = serde_json::to_string(&kline).unwrap();
  let roundtrip: Kline = serde_json::from_str(&encoded).unwrap();
  assert_eq!(roundtrip, kline);

  // Reject wrong tuple arity (11 elements or 13 elements).
  let short_json = r#"[1,"1","2","1","2","3",2,"4",5,"6","7"]"#;
  assert!(serde_json::from_str::<Kline>(short_json).is_err());
  let long_json = r#"[1,"1","2","1","2","3",2,"4",5,"6","7","0","extra"]"#;
  assert!(serde_json::from_str::<Kline>(long_json).is_err());

  // Empty placeholder accepts {} and null, and enforces strict-serde on extra keys.
  assert_eq!(serde_json::from_str::<Empty>("{}").unwrap(), Empty);
  assert_eq!(serde_json::from_str::<Empty>("null").unwrap(), Empty);
  assert_eq!(serde_json::to_string(&Empty).unwrap(), "{}");

  let extra_empty = serde_json::from_str::<Empty>(r#"{"unexpected": 1}"#);
  #[cfg(feature = "strict-serde")]
  assert!(extra_empty.is_err());
  #[cfg(not(feature = "strict-serde"))]
  assert_eq!(extra_empty.unwrap(), Empty);

  // ServerTime strict-serde check.
  let st: ServerTime = serde_json::from_str(r#"{"serverTime": 1797007823043}"#).unwrap();
  assert_eq!(st.server_time(), TimestampMs::new(1_797_007_823_043));
  let st_extra = serde_json::from_str::<ServerTime>(r#"{"serverTime": 1, "extra": true}"#);
  #[cfg(feature = "strict-serde")]
  assert!(st_extra.is_err());
  #[cfg(not(feature = "strict-serde"))]
  assert!(st_extra.is_ok());
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use std::{format, string::ToString, vec};

  use super::*;
  use crate::{
    Asset, BatchTransferStatus, ClientOrderId, ClientTranId, ContractType, EvmAddress, IncomeType,
    ListenKey, OrderStatus, OrderType, Symbol, TimeInForce, WalletAddress,
    rest::{
      builder::{BuilderFeeParams, MAX_FUTURES_BUILDER_FEE_RATE, MAX_SPOT_BUILDER_FEE_RATE},
      chain::{BatchTransferItem, BatchTransferRequest},
      futures::NewOrderRequest,
    },
    ws::{WsControlRequest, WsDepthLevels, WsDepthSpeed, WsStreamName},
  };

  #[test]
  fn string_ids_validation_and_redaction() {
    let dynamic_id = std::string::String::from("aster-order_01.a:b/c");
    assert!(ClientOrderId::try_new(dynamic_id.as_str()).is_ok());
    assert_eq!(ClientOrderId::from_static("cli-01").as_str(), "cli-01");
    assert!(ClientOrderId::try_new("").is_err());
    assert!(ClientOrderId::try_new("a".repeat(37)).is_err());
    assert!(ClientOrderId::try_new("bad space").is_err());

    assert!(ClientTranId::try_new_batch("batch_tran_0123456789").is_ok());
    assert!(ClientTranId::try_new_batch("too_short").is_err());
    assert!(ClientTranId::try_new_wallet("tx-1").is_ok());
    assert!(ClientTranId::try_new_wallet("a".repeat(64)).is_err());

    let evm = EvmAddress::try_new("0x1234567890abcdef1234567890abcdef12345678").unwrap();
    assert!(evm.is_valid());
    assert!(EvmAddress::try_new("0x1234").is_err());
    assert!(EvmAddress::zero().is_valid());

    let wallet_evm = WalletAddress::from(evm.clone());
    assert!(wallet_evm.is_evm());
    assert!(!wallet_evm.is_solana());

    let wallet_sol =
      WalletAddress::try_new("9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin").unwrap();
    assert!(wallet_sol.is_solana());
    assert!(!wallet_sol.is_evm());
    assert!(WalletAddress::try_new("invalid!wallet").is_err());

    let lk = ListenKey::from("secret_listen_key_token_12345");
    assert_eq!(lk.to_string(), "secret_listen_key_token_12345");
    assert_eq!(format!("{lk:?}"), "ListenKey([REDACTED])");
  }

  #[test]
  fn open_enums_builder_caps_and_ws_streams() {
    assert_eq!(ContractType::from(""), ContractType::Unspecified);
    assert!(ContractType::Unspecified.is_unspecified());
    assert_eq!(ContractType::Unspecified.as_str(), "");
    assert_eq!(TimeInForce::from("HIDDEN"), TimeInForce::Hidden);
    assert!(TimeInForce::Hidden.is_hidden());
    assert_eq!(
      OrderStatus::from("OFFSET_CANCELLED"),
      OrderStatus::OffsetCancelled
    );
    assert!(OrderStatus::OffsetCancelled.is_terminal());
    assert!(!OrderStatus::New.is_terminal());
    assert_eq!(IncomeType::from("BUILDER_FEE"), IncomeType::BuilderFee);
    assert_eq!(
      BatchTransferStatus::from("PARTIAL_SUCCESS"),
      BatchTransferStatus::PartialSuccess
    );

    let builder = EvmAddress::try_new("0xabcdefabcdefabcdefabcdefabcdefabcdefabcd").unwrap();
    let params = BuilderFeeParams::try_new(builder.clone(), MAX_FUTURES_BUILDER_FEE_RATE).unwrap();
    assert_eq!(params.fee_rate(), MAX_FUTURES_BUILDER_FEE_RATE);
    assert!(
      BuilderFeeParams::try_new(builder.clone(), Decimal::from_str("0.0011").unwrap()).is_err()
    );
    assert!(BuilderFeeParams::try_new(builder.clone(), -Decimal::ONE).is_err());
    assert!(BuilderFeeParams::try_new_spot(builder.clone(), MAX_SPOT_BUILDER_FEE_RATE).is_ok());

    let order = NewOrderRequest::new(Symbol::from("BTCUSDT"), OrderSide::Buy, OrderType::Limit)
      .with_time_in_force(TimeInForce::Hidden)
      .with_peg_price_type(PegPriceType::Queue1)
      .with_stp_mode(StpMode::ExpireTaker)
      .with_builder_fee(&params);
    assert_eq!(order.builder(), Some(&builder));
    assert_eq!(order.fee_rate(), Some(MAX_FUTURES_BUILDER_FEE_RATE));

    let batch = BatchTransferRequest::new(
      ClientTranId::try_new_batch("batch_id_0123456789012345").unwrap(),
      ThinVec::from(vec![BatchTransferItem::new(
        WalletAddress::from(builder),
        Asset::from("USDT"),
        Decimal::TEN,
      )]),
    );
    assert!(batch.is_valid());

    let sym = Symbol::from("BTCUSDT");
    assert_eq!(WsStreamName::agg_trade(&sym), "btcusdt@aggTrade");
    assert_eq!(WsStreamName::mark_price_1s(&sym), "btcusdt@markPrice@1s");
    assert_eq!(WsStreamName::all_mark_prices_1s(), "!markPrice@arr@1s");
    assert_eq!(
      WsStreamName::kline(&sym, KlineInterval::M5),
      "btcusdt@kline_5m"
    );
    assert_eq!(WsStreamName::book_ticker(&sym), "btcusdt@bookTicker");
    assert_eq!(WsStreamName::all_book_tickers(), "!bookTicker");
    assert_eq!(
      WsStreamName::partial_depth(&sym, WsDepthLevels::Top5, Some(WsDepthSpeed::Ms100)),
      "btcusdt@depth5@100ms"
    );
    assert_eq!(
      WsStreamName::diff_depth(&sym, Some(WsDepthSpeed::Ms500)),
      "btcusdt@depth@500ms"
    );

    let sub = WsControlRequest::subscribe(1, vec![WsStreamName::agg_trade(&sym)]);
    assert_eq!(sub.method(), WsControlMethod::Subscribe);
    assert_eq!(
      WsControlRequest::list_subscriptions(2).method(),
      WsControlMethod::ListSubscriptions
    );
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_tests {
  use std::string::ToString;

  use super::*;
  use crate::{
    ApiError, ContractType, IncomeType, OrderStatus, OrderType, Symbol, TimeInForce,
    rest::{
      builder::{
        AgentInfo, ApproveAgentRequest, ApproveBuilderRequest, ApprovedBuilderUser,
        BuilderCommissionRow, BuilderPage, BuilderUserTrade,
      },
      chain::{
        AccountPrivacy, BatchTransferHistory, ChainTransferRequest, StakingPosition,
        WithdrawFeeEstimate,
      },
      futures::{
        AccountBalance, AccountInfo, AccountTrade, AggTrade, AssetLogo, BookTicker,
        ChaseOrderRequest, CommissionRate, ExchangeInfo, FundingInfo, FundingRateRecord,
        GuardedCancelOrderRequest, IncomePage, IndexReferences, LeverageBracket, ListenKeyResponse,
        MmpConfig, ModifyOrderRequest, OrderBook, OrderResponse, PositionRisk, PremiumIndex,
        PriceTicker, PublicTrade, RemainingNotional, StrategyOrderRequest, Ticker24hr,
        UpdateChaseRequest, WalletTransferRequest, WalletTransferResponse,
      },
      spot::{
        SpotAccountInfo, SpotAccountTrade, SpotExchangeInfo, SpotOrderRequest, SpotOrderResponse,
      },
    },
    ws::{
      WsCombinedEnvelope, WsControlRequest, WsControlResponse, WsControlResult, WsMarketEvent,
      WsUserEvent,
    },
  };

  #[test]
  fn api_error_and_futures_exchange_info_live_quirks() {
    let dep_err: ApiError = serde_json::from_str(
      r#"{"code": -5050, "msg": "This function can only be used after deposit"}"#,
    )
    .unwrap();
    assert!(dep_err.code().is_deposit_required());
    assert_eq!(
      dep_err.msg(),
      "This function can only be used after deposit"
    );

    // Covers all 33 FuturesSymbol fields, empty contractType "", HIDDEN TIF, negative testnet limit -2,
    // and string multiplierDecimal "4".
    let exchange_info_json = r#"{
      "timezone": "UTC",
      "serverTime": 1797007823043,
      "futuresType": "U_MARGINED",
      "rateLimits": [
        {"rateLimitType": "REQUEST_WEIGHT", "interval": "MINUTE", "intervalNum": 1, "limit": 2400},
        {"rateLimitType": "ORDERS", "interval": "SECOND", "intervalNum": 10, "limit": -2}
      ],
      "exchangeFilters": [],
      "assets": [
        {"asset": "USDT", "marginAvailable": true, "autoAssetExchange": "-10000"}
      ],
      "symbols": [
        {
          "symbol": "MBLUSDT",
          "pair": "MBLUSDT",
          "contractType": "",
          "deliveryDate": 4133404800000,
          "onboardDate": 1735689600000,
          "status": "TRADING",
          "maintMarginPercent": "2.5000",
          "requiredMarginPercent": "5.0000",
          "baseAsset": "MBL",
          "quoteAsset": "USDT",
          "marginAsset": "USDT",
          "pricePrecision": 6,
          "quantityPrecision": 0,
          "baseAssetPrecision": 8,
          "quotePrecision": 8,
          "underlyingType": "COIN",
          "underlyingSubType": ["DeFi"],
          "settlePlan": 0,
          "triggerProtect": "0.0500",
          "liquidationFee": "0.012500",
          "marketTakeBound": "0.10",
          "filters": [
            {"filterType": "PRICE_FILTER", "minPrice": "0.000100", "maxPrice": "100.000000", "tickSize": "0.000001"},
            {"filterType": "LOT_SIZE", "minQty": "1", "maxQty": "1000000", "stepSize": "1"},
            {"filterType": "MARKET_LOT_SIZE", "minQty": "1", "maxQty": "500000", "stepSize": "1"},
            {"filterType": "MAX_NUM_ORDERS", "limit": 200},
            {"filterType": "MAX_NUM_ALGO_ORDERS", "limit": 10},
            {"filterType": "MIN_NOTIONAL", "notional": "5"},
            {"filterType": "PERCENT_PRICE", "multiplierUp": "1.1500", "multiplierDown": "0.8500", "multiplierDecimal": "4"}
          ],
          "orderTypes": ["LIMIT", "MARKET", "STOP", "STOP_MARKET", "TAKE_PROFIT", "TAKE_PROFIT_MARKET", "TRAILING_STOP_MARKET"],
          "timeInForce": ["GTC", "IOC", "FOK", "GTX", "HIDDEN"],
          "name": "MBLUSDT Perpetual",
          "channel": "ASTER",
          "imn": "10000",
          "symbolType": "PERP",
          "tradingMode": "CLOB",
          "twapMinNotional": "1000",
          "tags": ["NEW", "HOT"],
          "sequenceNo": 42,
          "createTime": 1735689500000
        }
      ]
    }"#;
    let info: ExchangeInfo = serde_json::from_str(exchange_info_json).unwrap();
    assert_eq!(info.rate_limits()[1].limit(), -2);
    assert_eq!(info.symbols().len(), 1);
    let sym = &info.symbols()[0];
    assert_eq!(sym.contract_type(), &ContractType::Unspecified);
    assert!(sym.time_in_force().contains(&TimeInForce::Hidden));
    assert_eq!(sym.channel(), Some("ASTER"));
    assert_eq!(sym.trading_mode(), Some("CLOB"));
    assert_eq!(sym.tags(), &["NEW", "HOT"]);
    assert_eq!(sym.sequence_no(), Some(42));
    assert_eq!(sym.filters().len(), 7);
    assert!(sym.filters()[6].is_percent_price());
    assert_eq!(
      sym.filters()[6].unwrap_percent_price().multiplier_decimal(),
      4
    );
  }

  #[test]
  fn futures_market_data_and_funding_info_float_quirk() {
    let funding_json = r#"{
      "symbol": "BTCUSDT",
      "interestRate": "0.00010000",
      "time": 1797007823043,
      "fundingIntervalHours": 8,
      "fundingFeeCap": 0.02,
      "fundingFeeFloor": -0.02
    }"#;
    let fi: FundingInfo = serde_json::from_str(funding_json).unwrap();
    assert_eq!(fi.symbol(), &Symbol::from("BTCUSDT"));
    assert_eq!(fi.interest_rate().to_string(), "0.00010000");
    assert_eq!(fi.funding_fee_cap().to_bits(), 0.02_f64.to_bits());
    assert_eq!(fi.funding_fee_floor().to_bits(), (-0.02_f64).to_bits());

    let book: OrderBook = serde_json::from_str(
      r#"{"lastUpdateId":705075280127,"E":1797007823100,"T":1797007823095,"bids":[["95000.1","1.5"]],"asks":[["95000.2","2.0"]]}"#,
    )
    .unwrap();
    assert_eq!(book.last_update_id(), UpdateId::new(705_075_280_127));
    assert_eq!(book.bids().len(), 1);

    let trade: PublicTrade = serde_json::from_str(
      r#"{"id":10,"price":"95000.1","qty":"0.5","quoteQty":"47500.05","time":1797007823000,"isBuyerMaker":true}"#,
    )
    .unwrap();
    assert_eq!(trade.id(), TradeId::new(10));

    let agg: AggTrade = serde_json::from_str(
      r#"{"a":99,"p":"95000.1","q":"0.5","f":10,"l":12,"T":1797007823000,"m":false}"#,
    )
    .unwrap();
    assert_eq!(agg.agg_trade_id(), AggTradeId::new(99));

    let prem: PremiumIndex = serde_json::from_str(
      r#"{"symbol":"BTCUSDT","markPrice":"95000.1","indexPrice":"94999.9","estimatedSettlePrice":"95000.0","lastFundingRate":"0.0001","interestRate":"0.0001","nextFundingTime":1797033600000,"time":1797007823000}"#,
    )
    .unwrap();
    assert_eq!(prem.mark_price().to_string(), "95000.1");

    let fr: FundingRateRecord = serde_json::from_str(
      r#"{"symbol":"BTCUSDT","fundingTime":1797004800000,"fundingRate":"0.0001","markPrice":""}"#,
    )
    .unwrap();
    assert_eq!(fr.mark_price(), None);

    let t24: Ticker24hr = serde_json::from_str(
      r#"{"symbol":"BTCUSDT","priceChange":"100.0","priceChangePercent":"0.11","weightedAvgPrice":"94950.0","lastPrice":"95000.0","lastQty":"0.2","openPrice":"94900.0","highPrice":"95500.0","lowPrice":"94500.0","volume":"1000.0","quoteVolume":"95000000.0","openTime":1796921423000,"closeTime":1797007823000,"firstId":1,"lastId":500,"count":500}"#,
    )
    .unwrap();
    assert_eq!(t24.count(), 500);

    let pt: PriceTicker =
      serde_json::from_str(r#"{"symbol":"BTCUSDT","price":"95000.0","time":1797007823000}"#)
        .unwrap();
    assert_eq!(pt.price().to_string(), "95000.0");

    let bt: BookTicker = serde_json::from_str(
      r#"{"symbol":"BTCUSDT","bidPrice":"95000.0","bidQty":"1.0","askPrice":"95000.1","askQty":"2.0","lastUpdateId":12345,"time":1797007823000}"#,
    )
    .unwrap();
    assert_eq!(bt.last_update_id(), Some(UpdateId::new(12345)));

    let idx: IndexReferences = serde_json::from_str(
      r#"{"symbol":"BTCUSDT","time":1797007823000,"constituents":[{"exchange":"BINANCE","symbol":"BTCUSDT","weight":0.5}]}"#,
    )
    .unwrap();
    assert_eq!(idx.constituents().len(), 1);

    let rem: RemainingNotional =
      serde_json::from_str(r#"{"symbol":"BTCUSDT","remainingOpenableNotionalValue":"-1"}"#)
        .unwrap();
    assert_eq!(rem.remaining_openable_notional_value(), -Decimal::ONE);

    let logo: AssetLogo =
      serde_json::from_str(r#"{"asset":"ASTER","logoUrl":"https://cdn.asterdex.com/aster.png"}"#)
        .unwrap();
    assert_eq!(logo.logo_url(), "https://cdn.asterdex.com/aster.png");
  }

  #[test]
  fn futures_orders_chase_strategy_account_and_empty_str_quirks() {
    // Live quirk #7: pegPriceType "" and stpMode "" normalize to None.
    let order_json = r#"{
      "orderId": 424242,
      "symbol": "BTCUSDT",
      "status": "NEW",
      "clientOrderId": "cli-01",
      "price": "95000.0",
      "avgPrice": "0",
      "origQty": "0.1",
      "executedQty": "0",
      "cumQuote": "0",
      "timeInForce": "HIDDEN",
      "type": "LIMIT",
      "reduceOnly": false,
      "closePosition": false,
      "side": "BUY",
      "positionSide": "BOTH",
      "stopPrice": "0",
      "workingType": "CONTRACT_PRICE",
      "priceProtect": false,
      "origType": "LIMIT",
      "pegPriceType": "",
      "stpMode": "",
      "updateTime": 1797007823100
    }"#;
    let resp: OrderResponse = serde_json::from_str(order_json).unwrap();
    assert_eq!(resp.peg_price_type(), None);
    assert_eq!(resp.stp_mode(), None);
    assert_eq!(resp.time_in_force(), &TimeInForce::Hidden);

    // Non-empty pegPriceType, stpMode, and HTTP 200 strategy sanity failureCode.
    let strategy_resp: OrderResponse = serde_json::from_str(
      r#"{
        "orderId": 424243,
        "symbol": "BTCUSDT",
        "status": "REJECTED",
        "clientOrderId": "cli-02",
        "price": "95000.0",
        "avgPrice": "0",
        "origQty": "0.1",
        "executedQty": "0",
        "cumQuote": "0",
        "timeInForce": "GTX",
        "type": "LIMIT",
        "reduceOnly": false,
        "closePosition": false,
        "side": "BUY",
        "positionSide": "BOTH",
        "stopPrice": "0",
        "workingType": "MARK_PRICE",
        "priceProtect": true,
        "origType": "LIMIT",
        "pegPriceType": "QUEUE_1",
        "stpMode": "EXPIRE_BOTH",
        "updateTime": 1797007823200,
        "updateStatus": "FAIL",
        "failureCode": -4142,
        "failureReason": "exit leg would trigger immediately"
      }"#,
    )
    .unwrap();
    assert_eq!(strategy_resp.peg_price_type(), Some(PegPriceType::Queue1));
    assert_eq!(strategy_resp.stp_mode(), Some(StpMode::ExpireBoth));
    assert_eq!(
      strategy_resp.failure_code(),
      Some(ErrorCode::STRATEGY_SANITY_CHECK_FAILED)
    );

    let mod_req: ModifyOrderRequest = serde_json::from_str(
      r#"{"symbol":"BTCUSDT","side":"BUY","quantity":"0.2","price":"94500.0","orderId":424242,"nonceWindow":5000}"#,
    )
    .unwrap();
    assert_eq!(
      mod_req.nonce_window(),
      Some(NonceWindow::try_new(5000).unwrap())
    );

    let gc_req: GuardedCancelOrderRequest =
      serde_json::from_str(r#"{"symbol":"BTCUSDT","origClientOrderId":"cli-01"}"#).unwrap();
    assert_eq!(gc_req.symbol(), &Symbol::from("BTCUSDT"));

    let chase_req: ChaseOrderRequest = serde_json::from_str(
      r#"{"symbol":"BTCUSDT","side":"BUY","quantity":"100","quantityUnit":"QUOTE","chaseOffset":"0.5","maxChaseOffset":"0.01","maxChaseOffsetType":"PERCENTAGE"}"#,
    )
    .unwrap();
    assert_eq!(chase_req.quantity_unit(), ChaseQuantityUnit::Quote);

    let upd_chase: UpdateChaseRequest = serde_json::from_str(
      r#"{"symbol":"BTCUSDT","orderId":424242,"chaseOffset":"1.0","maxChaseOffsetType":"ABSOLUTE"}"#,
    )
    .unwrap();
    assert_eq!(
      upd_chase.max_chase_offset_type(),
      Some(ChaseOffsetType::Absolute)
    );

    let strat_req: StrategyOrderRequest = serde_json::from_str(
      r#"{"symbol":"BTCUSDT","strategyType":"OTOCO","orders":[{"symbol":"BTCUSDT","side":"BUY","type":"LIMIT","quantity":"0.1","price":"95000"}]}"#,
    )
    .unwrap();
    assert_eq!(strat_req.strategy_type(), StrategyType::Otoco);
    assert_eq!(strat_req.orders().len(), 1);

    let bal: AccountBalance = serde_json::from_str(
      r#"{"accountAlias":"main","asset":"USDT","balance":"1000.0","crossWalletBalance":"1000.0","crossUnPnl":"12.5","availableBalance":"950.0","maxWithdrawAmount":"950.0","marginAvailable":true,"updateTime":1797007823000}"#,
    )
    .unwrap();
    assert_eq!(bal.account_alias(), "main");

    let acct: AccountInfo = serde_json::from_str(
      r#"{
        "feeTier": 0,
        "canTrade": true,
        "canDeposit": true,
        "canWithdraw": true,
        "updateTime": 1797007823000,
        "multiAssetsMargin": true,
        "totalInitialMargin": "50.0",
        "totalMaintMargin": "25.0",
        "totalWalletBalance": "1000.0",
        "totalUnrealizedProfit": "12.5",
        "totalMarginBalance": "1012.5",
        "totalPositionInitialMargin": "50.0",
        "totalOpenOrderInitialMargin": "0.0",
        "totalCrossWalletBalance": "1000.0",
        "totalCrossUnPnl": "12.5",
        "availableBalance": "962.5",
        "maxWithdrawAmount": "950.0",
        "assets": [],
        "positions": [
          {
            "symbol": "BTCUSDT",
            "initialMargin": "50.0",
            "maintMargin": "25.0",
            "unrealizedProfit": "12.5",
            "positionInitialMargin": "50.0",
            "openOrderInitialMargin": "0.0",
            "leverage": "20",
            "isolated": false,
            "entryPrice": "94000.0",
            "maxNotional": "1000000",
            "positionSide": "BOTH",
            "positionAmt": "0.01",
            "updateTime": 1797007823000
          }
        ]
      }"#,
    )
    .unwrap();
    assert_eq!(acct.positions()[0].leverage(), 20);

    let risk: PositionRisk = serde_json::from_str(
      r#"{
        "symbol": "BTCUSDT",
        "positionAmt": "0.01",
        "entryPrice": "94000.0",
        "markPrice": "95000.0",
        "unRealizedProfit": "10.0",
        "liquidationPrice": "80000.0",
        "leverage": "20",
        "maxNotionalValue": "1000000",
        "marginType": "cross",
        "isolatedMargin": "0",
        "isAutoAddMargin": "false",
        "positionSide": "BOTH",
        "notional": "950.0",
        "isolatedWallet": "0",
        "updateTime": 1797007823000
      }"#,
    )
    .unwrap();
    assert_eq!(risk.margin_type(), MarginType::Crossed);
    assert!(!risk.is_auto_add_margin());

    let fill: AccountTrade = serde_json::from_str(
      r#"{"symbol":"BTCUSDT","id":55,"orderId":424242,"side":"BUY","price":"95000.0","qty":"0.01","realizedPnl":"0","marginAsset":"USDT","quoteQty":"950.0","commission":"0.19","commissionAsset":"USDT","time":1797007823000,"positionSide":"BOTH","buyer":true,"maker":false,"builderFee":"0.05"}"#,
    )
    .unwrap();
    assert_eq!(fill.builder_fee().unwrap().to_string(), "0.05");

    let inc_page: IncomePage = serde_json::from_str(
      r#"{
        "total": 1,
        "page": 1,
        "limit": 50,
        "hasMore": false,
        "rows": [
          {"symbol":"BTCUSDT","incomeType":"BUILDER_FEE","income":"-0.05","asset":"USDT","info":"builder","time":1797007823000,"tranId":9689322392,"tradeId":""}
        ]
      }"#,
    )
    .unwrap();
    assert_eq!(inc_page.rows()[0].income_type(), &IncomeType::BuilderFee);
    assert_eq!(inc_page.rows()[0].tran_id(), "9689322392");
    assert_eq!(inc_page.rows()[0].trade_id(), None);

    let brackets: LeverageBracket = serde_json::from_str(
      r#"{"symbol":"BTCUSDT","notionalCoef":1.0,"brackets":[{"bracket":1,"initialLeverage":125,"notionalCap":50000,"notionalFloor":0,"maintMarginRatio":0.004,"cum":0}]}"#,
    )
    .unwrap();
    assert_eq!(
      brackets.brackets()[0].maint_margin_ratio().to_string(),
      "0.004"
    );

    let comm: CommissionRate = serde_json::from_str(
      r#"{"symbol":"BTCUSDT","makerCommissionRate":"0.0001","takerCommissionRate":"0.00035"}"#,
    )
    .unwrap();
    assert_eq!(comm.maker_commission_rate().to_string(), "0.0001");

    let mmp: MmpConfig = serde_json::from_str(
      r#"{"symbol":"BTCUSDT","windowTimeInMilliseconds":5000,"frozenTimeInMilliseconds":10000,"qtyLimit":100,"deltaLimit":"50"}"#,
    )
    .unwrap();
    assert_eq!(mmp.window_time_in_milliseconds(), 5000);
    assert_eq!(mmp.qty_limit().unwrap(), Decimal::from(100_u32));

    let lk: ListenKeyResponse = serde_json::from_str(r#"{"listenKey":"abc123listen"}"#).unwrap();
    assert_eq!(lk.listen_key().as_str(), "abc123listen");

    let wt_req: WalletTransferRequest = serde_json::from_str(
      r#"{"amount":"100","asset":"USDT","clientTranId":"tran-1","kindType":"SPOT_FUTURE"}"#,
    )
    .unwrap();
    assert_eq!(wt_req.kind_type(), WalletTransferKind::SpotFuture);

    let wt_resp: WalletTransferResponse =
      serde_json::from_str(r#"{"tranId":999,"status":"SUCCESS"}"#).unwrap();
    assert_eq!(wt_resp.tran_id(), "999");
  }

  #[test]
  fn builder_spot_and_aster_chain_models() {
    let approve_agent: ApproveAgentRequest = serde_json::from_str(
      r#"{
        "asterChain": "Mainnet",
        "user": "0x1234567890abcdef1234567890abcdef12345678",
        "agentName": "bot-1",
        "agentAddress": "0xabcdefabcdefabcdefabcdefabcdefabcdefabcd",
        "expired": 1800000000000,
        "canSpotTrade": true,
        "canPerpTrade": true,
        "canWithdraw": false,
        "nonce": 1797007823043123,
        "signatureChainId": 56
      }"#,
    )
    .unwrap();
    assert_eq!(approve_agent.signature_chain_id(), ChainId::new(56));

    let agent_info: AgentInfo = serde_json::from_str(
      r#"{"agentName":"bot-1","agentAddress":"0xabcdefabcdefabcdefabcdefabcdefabcdefabcd","expired":1800000000000,"canSpotTrade":true,"canPerpTrade":true,"canWithdraw":false,"ipWhitelist":""}"#,
    )
    .unwrap();
    assert_eq!(agent_info.ip_whitelist(), None);

    let approve_builder: ApproveBuilderRequest = serde_json::from_str(
      r#"{
        "asterChain": "Mainnet",
        "user": "0x1234567890abcdef1234567890abcdef12345678",
        "builder": "0xabcdefabcdefabcdefabcdefabcdefabcdefabcd",
        "maxFeeRate": "0.001",
        "builderName": "MyBuilder",
        "nonce": 1797007823043124,
        "signatureChainId": 56
      }"#,
    )
    .unwrap();
    assert_eq!(approve_builder.builder_name(), "MyBuilder");

    // BuilderPage<ApprovedBuilderUser> with numeric maxFeeRate 0.0001 AND missing rows default (no T: Default!).
    let page: BuilderPage<ApprovedBuilderUser> = serde_json::from_str(
      r#"{
        "rows": [{
          "userAddress": "0x1234567890abcdef1234567890abcdef12345678",
          "builderAddress": "0xabcdefabcdefabcdefabcdefabcdefabcdefabcd",
          "maxFeeRate": 0.0001,
          "builderName": "MyBuilder",
          "approveTime": 1768903037082
        }],
        "total": 1,
        "currentPage": 1,
        "totalPages": 1,
        "pageSize": 100,
        "hasMore": false
      }"#,
    )
    .unwrap();
    assert_eq!(page.rows()[0].max_fee_rate().to_string(), "0.0001");

    let empty_page: BuilderPage<ApprovedBuilderUser> = serde_json::from_str(
      r#"{"total":0,"currentPage":1,"totalPages":0,"pageSize":50,"hasMore":false}"#,
    )
    .unwrap();
    assert!(empty_page.rows().is_empty());

    let comm_row: BuilderCommissionRow = serde_json::from_str(
      r#"{
        "tradeId": 77,
        "insertTime": 1797007823000,
        "orderId": 424242,
        "symbol": "BTCUSDT",
        "feeAsset": "USDT",
        "marginAsset": "USDT",
        "builderFee": "0.045",
        "userAddress": "0x1234567890abcdef1234567890abcdef12345678"
      }"#,
    )
    .unwrap();
    assert_eq!(comm_row.builder_fee().to_string(), "0.045");

    let btrade: BuilderUserTrade = serde_json::from_str(
      r#"{"userAddress":"0x1234567890abcdef1234567890abcdef12345678","symbol":"BTCUSDT","id":77,"orderId":424242,"side":"BUY","price":"95000.0","qty":"0.01","quoteQty":"950.0","realizedPnl":"0","marginAsset":"USDT","commission":"0.19","commissionAsset":"USDT","builderFee":"0.045","time":1797007823000,"positionSide":"BOTH","buyer":true,"maker":false}"#,
    )
    .unwrap();
    assert_eq!(btrade.id(), TradeId::new(77));

    // Spot V3: nullable baseAssetAddress + NOTIONAL + PERCENT_PRICE_BY_SIDE filters.
    let spot_info: SpotExchangeInfo = serde_json::from_str(
      r#"{
        "timezone": "UTC",
        "serverTime": 1797007823043,
        "rateLimits": [{"rateLimitType":"REQUEST_WEIGHT","interval":"MINUTE","intervalNum":1,"limit":6000}],
        "exchangeFilters": [],
        "symbols": [
          {
            "symbol": "ASTERUSDT",
            "status": "TRADING",
            "baseAsset": "ASTER",
            "quoteAsset": "USDT",
            "pricePrecision": 4,
            "quantityPrecision": 2,
            "baseAssetPrecision": 8,
            "quotePrecision": 8,
            "baseAssetAddress": null,
            "filters": [
              {"filterType":"NOTIONAL","minNotional":"10.0","applyMinToMarket":true,"maxNotional":"900000.0","applyMaxToMarket":false,"avgPriceMins":5},
              {"filterType":"PERCENT_PRICE_BY_SIDE","bidMultiplierUp":"1.2","bidMultiplierDown":"0.8","askMultiplierUp":"1.2","askMultiplierDown":"0.8","avgPriceMins":5}
            ],
            "orderTypes": ["LIMIT", "MARKET", "LIMIT_MAKER"],
            "timeInForce": ["GTC", "IOC", "FOK"]
          }
        ]
      }"#,
    )
    .unwrap();
    assert_eq!(spot_info.symbols()[0].base_asset_address(), None);
    assert!(spot_info.symbols()[0].filters()[0].is_notional());
    assert!(spot_info.symbols()[0].filters()[1].is_percent_price_by_side());

    let spot_req: SpotOrderRequest = serde_json::from_str(
      r#"{"symbol":"ASTERUSDT","side":"BUY","type":"MARKET","quoteOrderQty":"100.0","newOrderRespType":"FULL"}"#,
    )
    .unwrap();
    assert_eq!(spot_req.order_type(), &OrderType::Market);

    let spot_resp: SpotOrderResponse = serde_json::from_str(
      r#"{
        "symbol": "ASTERUSDT",
        "orderId": 888,
        "clientOrderId": "spot-01",
        "transactTime": 1797007823000,
        "price": "0.0000",
        "origQty": "50.00",
        "executedQty": "50.00",
        "cummulativeQuoteQty": "100.00",
        "status": "FILLED",
        "timeInForce": "IOC",
        "type": "MARKET",
        "side": "BUY",
        "stpMode": "",
        "fills": [{"price":"2.0000","qty":"50.00","commission":"0.05","commissionAsset":"ASTER","tradeId":901}]
      }"#,
    )
    .unwrap();
    assert_eq!(spot_resp.cum_quote().unwrap().to_string(), "100.00");
    assert_eq!(spot_resp.stp_mode(), None);
    assert_eq!(spot_resp.fills().len(), 1);

    let spot_acct: SpotAccountInfo = serde_json::from_str(
      r#"{"canTrade":true,"canWithdraw":true,"canDeposit":true,"updateTime":1797007823000,"balances":[{"asset":"ASTER","free":"500.0","locked":"10.0"}]}"#,
    )
    .unwrap();
    assert_eq!(spot_acct.balances().len(), 1);

    let spot_trade: SpotAccountTrade = serde_json::from_str(
      r#"{"symbol":"ASTERUSDT","id":901,"orderId":888,"price":"2.0000","qty":"50.00","quoteQty":"100.00","commission":"0.05","commissionAsset":"ASTER","time":1797007823000,"isBuyer":true,"isMaker":false,"isBestMatch":true}"#,
    )
    .unwrap();
    assert_eq!(spot_trade.id(), TradeId::new(901));

    // Aster Chain models.
    let priv_status: AccountPrivacy =
      serde_json::from_str(r#"{"status":"PRIVATE","updateTime":1797007823000}"#).unwrap();
    assert_eq!(priv_status.status(), AccountPrivacyStatus::Private);

    let xfer: ChainTransferRequest = serde_json::from_str(
      r#"{"toAddress":"0x1234567890abcdef1234567890abcdef12345678","asset":"USDT","amount":"250.0"}"#,
    )
    .unwrap();
    assert_eq!(xfer.amount().to_string(), "250.0");

    let bhist: BatchTransferHistory = serde_json::from_str(
      r#"{
        "clientTranId": "batch_id_0123456789012345",
        "status": "SUCCESS",
        "createTime": 1797007823000,
        "items": [{"toAddress":"0x1234567890abcdef1234567890abcdef12345678","asset":"USDT","amount":"25.0","status":"SUCCESS","txHash":"0xdeadbeef"}]
      }"#,
    )
    .unwrap();
    assert_eq!(bhist.items()[0].tx_hash(), Some("0xdeadbeef"));

    let stake: StakingPosition = serde_json::from_str(
      r#"{"poolId":"aster-pool-1","asset":"ASTER","stakedAmount":"100.0","claimableRewards":"2.5","status":"ACTIVE"}"#,
    )
    .unwrap();
    assert_eq!(stake.staked_amount().to_string(), "100.0");

    let fee_est: WithdrawFeeEstimate = serde_json::from_str(
      r#"{"chainId":56,"asset":"USDT","gasCost":0.0012,"gasUsdValue":"0.75","fee":"0.5"}"#,
    )
    .unwrap();
    assert_eq!(fee_est.chain_id(), Some(ChainId::new(56)));
  }

  #[test]
  fn ws_control_out_of_order_keys_and_from_value() {
    // Fast path (method first).
    let canonical =
      r#"{"method":"SUBSCRIBE","params":["btcusdt@aggTrade","btcusdt@depth5@100ms"],"id":1}"#;
    let req_fast: WsControlRequest = serde_json::from_str(canonical).unwrap();
    assert_eq!(req_fast.id(), 1);
    assert_eq!(req_fast.method(), WsControlMethod::Subscribe);

    // Out-of-order path (params before method -> BufferedValue + BufferedDeserializer).
    let reversed =
      r#"{"params":["btcusdt@aggTrade","btcusdt@depth5@100ms"],"id":1,"method":"SUBSCRIBE"}"#;
    let req_rev: WsControlRequest = serde_json::from_str(reversed).unwrap();
    assert_eq!(req_rev, req_fast);

    // Out-of-order SET_PROPERTY tuple ["combined", true].
    let set_prop_rev = r#"{"params":["combined",true],"id":4,"method":"SET_PROPERTY"}"#;
    let set_prop: WsControlRequest = serde_json::from_str(set_prop_rev).unwrap();
    assert_eq!(set_prop, WsControlRequest::set_combined(4, true));
    let set_prop_val = serde_json::to_value(&set_prop).unwrap();
    let set_prop_from_val: WsControlRequest = serde_json::from_value(set_prop_val).unwrap();
    assert_eq!(set_prop_from_val, set_prop);

    // Out-of-order GET_PROPERTY tuple ["combined"].
    let get_prop_rev = r#"{"params":["combined"],"id":5,"method":"GET_PROPERTY"}"#;
    let get_prop: WsControlRequest = serde_json::from_str(get_prop_rev).unwrap();
    assert_eq!(get_prop, WsControlRequest::get_combined(5));

    // LIST_SUBSCRIPTIONS without params and with explicit null params before method.
    let list_no_params: WsControlRequest =
      serde_json::from_str(r#"{"id":3,"method":"LIST_SUBSCRIPTIONS"}"#).unwrap();
    assert_eq!(list_no_params, WsControlRequest::list_subscriptions(3));
    let list_null_rev: WsControlRequest =
      serde_json::from_str(r#"{"params":null,"id":3,"method":"LIST_SUBSCRIPTIONS"}"#).unwrap();
    assert_eq!(list_null_rev, list_no_params);

    // Duplicate params rejected across both paths.
    let dup_params = r#"{"params":["btcusdt@aggTrade"],"method":"SUBSCRIBE","params":["ethusdt@aggTrade"],"id":1}"#;
    assert!(serde_json::from_str::<WsControlRequest>(dup_params).is_err());

    // Unknown field on buffered out-of-order WsControlRequest: rejected under strict-serde.
    let unknown_rev = r#"{"params":["btcusdt@aggTrade"],"extra":1,"id":1,"method":"SUBSCRIBE"}"#;
    let unknown_res = serde_json::from_str::<WsControlRequest>(unknown_rev);
    #[cfg(feature = "strict-serde")]
    assert!(unknown_res.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert!(unknown_res.is_ok());

    // WsControlResponse distinguishes explicit "result": null from omitted result on error frames.
    let ack: WsControlResponse = serde_json::from_str(r#"{"id":1,"result":null}"#).unwrap();
    assert_eq!(ack.id(), Some(1));
    assert_eq!(ack.result(), Some(&WsControlResult::Null));
    let ack_encoded = serde_json::to_string(&ack).unwrap();
    assert!(ack_encoded.contains(r#""result":null"#));

    let list_ack: WsControlResponse =
      serde_json::from_str(r#"{"id":3,"result":["btcusdt@aggTrade"]}"#).unwrap();
    assert!(list_ack.result().unwrap().is_streams());

    let prop_ack: WsControlResponse = serde_json::from_str(r#"{"id":5,"result":true}"#).unwrap();
    assert_eq!(prop_ack.result(), Some(&WsControlResult::Bool(true)));

    let err_ack: WsControlResponse =
      serde_json::from_str(r#"{"id":6,"error":{"code":-1000,"msg":"Invalid request"}}"#).unwrap();
    assert_eq!(err_ack.result(), None);
    assert_eq!(err_ack.error().unwrap().code(), ErrorCode::UNKNOWN);
  }

  #[test]
  fn ws_market_and_user_events_out_of_order_and_from_value() {
    // Combined envelope with out-of-order depthUpdate ("b"/"a"/"s" before "e") and pu == prev.u sync.
    let depth_1_json = r#"{
      "stream": "btcusdt@depth5@100ms",
      "data": {
        "b": [["95000.1","1.2"]],
        "a": [["95000.2","0.8"]],
        "s": "BTCUSDT",
        "U": 705075280100,
        "u": 705075280127,
        "pu": 705075280099,
        "E": 1797007823100,
        "T": 1797007823095,
        "e": "depthUpdate"
      }
    }"#;
    let env1: WsCombinedEnvelope<WsMarketEvent> = serde_json::from_str(depth_1_json).unwrap();
    assert_eq!(env1.stream(), "btcusdt@depth5@100ms");
    let depth1 = env1.data().clone().unwrap_depth_update();
    assert!(depth1.chains_after(UpdateId::new(705_075_280_099)));
    assert!(!depth1.chains_after(UpdateId::new(705_075_280_098)));

    // Verify serde_json::from_value (alphabetical BTreeMap key order places E, T, U, a, b before e).
    let val1 = serde_json::from_str::<serde_json::Value>(depth_1_json).unwrap();
    let env1_val: WsCombinedEnvelope<WsMarketEvent> = serde_json::from_value(val1).unwrap();
    assert_eq!(env1_val, env1);

    // Unified Spot + Futures bookTicker (Quirk #6: Spot also sends e, E, T).
    let bt_json = r#"{"s":"BTCUSDT","u":12345,"b":"95000.0","B":"1.0","a":"95000.1","A":"2.0","T":1797007823095,"E":1797007823100,"e":"bookTicker"}"#;
    let bt_ev: WsMarketEvent = serde_json::from_str(bt_json).unwrap();
    assert!(bt_ev.is_book_ticker());

    // Array stream (!markPrice@arr) inside combined envelope.
    let arr_json = r#"{
      "stream": "!markPrice@arr@1s",
      "data": [
        {"e":"markPriceUpdate","E":1797007823100,"s":"BTCUSDT","p":"95000.1","i":"94999.9","P":"95000.0","r":"0.0001","T":1797033600000}
      ]
    }"#;
    let arr_env: WsCombinedEnvelope<ThinVec<WsMarketEvent>> =
      serde_json::from_str(arr_json).unwrap();
    assert_eq!(arr_env.data().len(), 1);
    assert!(arr_env.data()[0].is_mark_price());

    // Remaining market events: aggTrade, kline, 24hrMiniTicker, 24hrTicker, forceOrder.
    let agg_ev: WsMarketEvent = serde_json::from_str(
      r#"{"e":"aggTrade","E":1797007823100,"s":"BTCUSDT","a":99,"p":"95000.1","q":"0.5","f":10,"l":12,"T":1797007823095,"m":true}"#,
    )
    .unwrap();
    assert!(agg_ev.is_agg_trade());

    let kline_ev: WsMarketEvent = serde_json::from_str(
      r#"{"e":"kline","E":1797007823100,"s":"BTCUSDT","k":{"t":1797007800000,"T":1797007859999,"s":"BTCUSDT","i":"1m","f":1,"L":10,"o":"95000","c":"95100","h":"95200","l":"94900","v":"10","n":10,"x":false,"q":"950500","V":"6","Q":"570300","B":"0"}}"#,
    )
    .unwrap();
    assert!(kline_ev.is_kline());

    let mini_ev: WsMarketEvent = serde_json::from_str(
      r#"{"e":"24hrMiniTicker","E":1797007823100,"s":"BTCUSDT","c":"95000","o":"94000","h":"96000","l":"93500","v":"1000","q":"95000000"}"#,
    )
    .unwrap();
    assert!(mini_ev.is_mini_ticker());

    let ticker_ev: WsMarketEvent = serde_json::from_str(
      r#"{"e":"24hrTicker","E":1797007823100,"s":"BTCUSDT","p":"1000","P":"1.06","w":"94800","c":"95000","Q":"0.2","o":"94000","h":"96000","l":"93500","v":"1000","q":"95000000","O":1796921423100,"C":1797007823100,"F":1,"L":500,"n":500}"#,
    )
    .unwrap();
    assert!(ticker_ev.is_ticker());

    let force_ev: WsMarketEvent = serde_json::from_str(
      r#"{"e":"forceOrder","E":1797007823100,"o":{"s":"BTCUSDT","S":"SELL","o":"LIMIT","f":"IOC","q":"0.5","p":"94500","ap":"94550","X":"FILLED","l":"0.5","z":"0.5","T":1797007823095}}"#,
    )
    .unwrap();
    assert!(force_ev.is_force_order());

    // Private User Data Stream events (with out-of-order keys and from_value).
    let expired: WsUserEvent =
      serde_json::from_str(r#"{"E":1797007823100,"e":"listenKeyExpired"}"#).unwrap();
    assert!(expired.is_listen_key_expired());

    let mcall: WsUserEvent = serde_json::from_str(
      r#"{"e":"MARGIN_CALL","E":1797007823100,"cw":"100.0","p":[{"s":"BTCUSDT","ps":"LONG","pa":"0.1","mt":"cross","iw":"0","mp":"94000","up":"-50.0","mm":"47.0"}]}"#,
    )
    .unwrap();
    assert!(mcall.is_margin_call());

    let acct_upd: WsUserEvent = serde_json::from_str(
      r#"{"a":{"m":"ORDER","B":[{"a":"USDT","wb":"1000.0","cw":"1000.0","bc":"0"}],"P":[{"s":"BTCUSDT","pa":"0.1","ep":"95000","bep":"95010","cr":"0","up":"5.0","mt":"cross","iw":"0","ps":"BOTH"}]},"T":1797007823095,"E":1797007823100,"e":"ACCOUNT_UPDATE"}"#,
    )
    .unwrap();
    assert!(acct_upd.is_account_update());

    let order_upd_json = r#"{
      "o": {
        "s": "BTCUSDT",
        "c": "cli-01",
        "S": "BUY",
        "o": "LIMIT",
        "f": "HIDDEN",
        "q": "0.1",
        "p": "95000.0",
        "ap": "95000.0",
        "sp": "0",
        "x": "TRADE",
        "X": "FILLED",
        "i": 424242,
        "l": "0.1",
        "z": "0.1",
        "L": "95000.0",
        "N": "USDT",
        "n": "0.95",
        "T": 1797007823095,
        "t": 77,
        "b": "0xabcdefabcdefabcdefabcdefabcdefabcdefabcd",
        "a": "0",
        "m": true,
        "R": false,
        "wt": "CONTRACT_PRICE",
        "ot": "LIMIT",
        "ps": "BOTH",
        "cp": false,
        "pP": false,
        "rp": "0",
        "V": "",
        "pm": "QUEUE_1",
        "bf": "0.045"
      },
      "T": 1797007823095,
      "E": 1797007823100,
      "e": "ORDER_TRADE_UPDATE"
    }"#;
    let order_upd: WsUserEvent = serde_json::from_str(order_upd_json).unwrap();
    let order_val = serde_json::from_str::<serde_json::Value>(order_upd_json).unwrap();
    let order_upd_val: WsUserEvent = serde_json::from_value(order_val).unwrap();
    assert_eq!(order_upd_val, order_upd);
    let inner = order_upd.unwrap_order_trade_update();
    assert_eq!(inner.order().stp_mode(), None);
    assert_eq!(inner.order().price_match(), Some(PegPriceType::Queue1));
    assert_eq!(inner.order().builder_fee().unwrap().to_string(), "0.045");

    let cfg_upd: WsUserEvent = serde_json::from_str(
      r#"{"e":"ACCOUNT_CONFIG_UPDATE","E":1797007823100,"T":1797007823095,"ac":{"s":"BTCUSDT","l":25}}"#,
    )
    .unwrap();
    assert!(cfg_upd.is_account_config_update());

    let trade_pro: WsUserEvent = serde_json::from_str(
      r#"{"e":"tradepro","E":1797007823100,"s":"BTCUSDT","t":88,"p":"95000.5","q":"0.25","S":"BUY","m":false}"#,
    )
    .unwrap();
    assert!(trade_pro.is_trade_pro());

    let pub_ann: WsUserEvent = serde_json::from_str(
      r#"{"e":"PUBLIC_ANNOUNCEMENT","E":1797007823100,"id":101,"title":"Maintenance","content":"Scheduled upgrade"}"#,
    )
    .unwrap();
    assert!(pub_ann.is_public_announcement());

    let dir_ann: WsUserEvent = serde_json::from_str(
      r#"{"e":"DIRECT_ANNOUNCEMENT","E":1797007823100,"id":"dir-1","title":"Notice","msg":"VIP tier updated"}"#,
    )
    .unwrap();
    assert!(dir_ann.is_direct_announcement());
  }

  #[test]
  fn strict_serde_policy_for_open_enums_and_unknown_fields() {
    let unknown_contract = serde_json::from_str::<ContractType>(r#""FUTURE_NEW_TYPE""#);
    let unknown_tif = serde_json::from_str::<TimeInForce>(r#""FUTURE_TIF""#);
    let unknown_status = serde_json::from_str::<OrderStatus>(r#""FUTURE_STATUS""#);
    let unknown_ws_field = serde_json::from_str::<WsMarketEvent>(
      r#"{"e":"bookTicker","u":1,"s":"BTCUSDT","b":"1","B":"1","a":"2","A":"1","unexpected":true}"#,
    );

    #[cfg(feature = "strict-serde")]
    {
      assert!(unknown_contract.is_err());
      assert!(unknown_tif.is_err());
      assert!(unknown_status.is_err());
      assert!(unknown_ws_field.is_err());
    }

    #[cfg(not(feature = "strict-serde"))]
    {
      assert!(unknown_contract.unwrap().is_other());
      assert!(unknown_tif.unwrap().is_other());
      assert!(unknown_status.unwrap().is_other());
      assert!(unknown_ws_field.unwrap().is_book_ticker());
    }
  }
}
