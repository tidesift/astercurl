use core::time::Duration;

use astercurl_types::ChainId;

use crate::{
  AsterResponseHeaders, AuthRequirement, ClockOffsetTracker, EndpointConfigError, EndpointHost,
  EndpointUrlField, HttpMethod, MainWalletAction, Network, VERSION,
};

#[test]
fn core_network_headers_and_clock() {
  assert!(!VERSION.is_empty());
  assert_eq!(Network::Mainnet.chain_id(), ChainId::new(1666));
  assert_eq!(Network::Testnet.chain_id(), ChainId::new(714));
  assert_eq!(
    Network::Mainnet.base_url(EndpointHost::FuturesRest),
    "https://fapi.asterdex.com"
  );
  assert_eq!(
    Network::Mainnet.base_url(EndpointHost::SpotRest),
    "https://sapi.asterdex.com"
  );
  assert_eq!(
    Network::Mainnet.base_url(EndpointHost::ChainRest),
    "https://chainapi.asterdex.com"
  );
  assert_eq!(
    Network::Mainnet.base_url(EndpointHost::FuturesWs),
    "wss://fstream.asterdex.com"
  );
  assert_eq!(
    Network::Mainnet.base_url(EndpointHost::SpotWs),
    "wss://sstream.asterdex.com"
  );
  assert_eq!(
    Network::Testnet.base_url(EndpointHost::FuturesRest),
    "https://fapi.asterdex-testnet.com"
  );
  assert_eq!(AuthRequirement::AgentSigned.as_str(), "agent-signed");
  assert_eq!(MainWalletAction::ApproveAgent.as_str(), "ApproveAgent");
  assert!(HttpMethod::Get.is_idempotent());

  let headers = AsterResponseHeaders::parse([
    ("X-MBX-USED-WEIGHT-1M", "125"),
    ("x-mbx-order-count-10s", "4"),
    ("X-Mbx-Order-Count-1m", "18"),
    ("Retry-After", "12"),
  ]);
  assert_eq!(headers.used_weight_1m(), Some(125));
  assert_eq!(headers.order_count_10s(), Some(4));
  assert_eq!(headers.order_count_1m(), Some(18));
  assert_eq!(headers.retry_after(), Some(Duration::from_secs(12)));

  let mut clock = ClockOffsetTracker::new();
  assert_eq!(clock.adjust_from_server_time_ms(1_000, 1_100), 100);
  assert_eq!(clock.offset_ms(), 100);
  assert_eq!(clock.adjusted_timestamp_ms(2_000), 2_100);

  let err = EndpointConfigError::new(
    EndpointUrlField::FuturesRest,
    tidecurl_utils::EndpointUrlError::Empty,
  );
  assert_eq!(err.field(), EndpointUrlField::FuturesRest);
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use core::time::Duration;
  use std::{format, string::String, vec};

  use astercurl_types::{
    ChainId, EvmAddress, ListenKey, NonceUs, NonceWindow, Symbol, Utf8Bytes, ws::WsStreamName,
  };

  use crate::{
    AgentCredentials, AgentSigner, AsterResponseHeaders, AuthRequirement, Eip712Domain,
    EncodedBody, EncodedRequest, EndpointHost, EndpointOptions, EndpointUrlField, Endpoints,
    HttpMethod, L2BookState, Network, NonceTracker, RateLimitBudget, SignatureHex, SigningError,
    V3SignPayload, build_canonical_v3_msg, sign_agent_request,
  };

  struct FixedSigner {
    sig: SignatureHex,
  }

  impl AgentSigner for FixedSigner {
    fn sign_v3(&self, _payload: &V3SignPayload) -> Result<SignatureHex, SigningError> {
      Ok(self.sig.clone())
    }
  }

  fn sample_sig() -> SignatureHex {
    let mut raw = String::from("0x");
    for _ in 0..130 {
      raw.push('a');
    }
    SignatureHex::parse(&raw).unwrap()
  }

  #[test]
  fn endpoints_validation_and_ws_urls() {
    let ep = Endpoints::mainnet();
    assert_eq!(ep.network(), Network::Mainnet);
    assert_eq!(
      ep.resolve_url(EndpointHost::FuturesRest, "/fapi/v3/ping")
        .as_str(),
      "https://fapi.asterdex.com/fapi/v3/ping"
    );

    let sym = Symbol::from("BTCUSDT");
    let stream = WsStreamName::agg_trade(&sym);
    assert_eq!(
      ep.ws_raw_stream_url(EndpointHost::FuturesWs, &stream)
        .as_str(),
      "wss://fstream.asterdex.com/ws/btcusdt@aggTrade"
    );
    assert_eq!(
      ep.ws_combined_stream_url(EndpointHost::FuturesWs, &[])
        .as_str(),
      "wss://fstream.asterdex.com/stream"
    );
    assert_eq!(
      ep.ws_combined_stream_url(
        EndpointHost::FuturesWs,
        &[stream, WsStreamName::book_ticker(&sym)]
      )
      .as_str(),
      "wss://fstream.asterdex.com/stream?streams=btcusdt@aggTrade/btcusdt@bookTicker"
    );

    let lk = ListenKey::from("secret_listen_token_abc");
    assert_eq!(
      ep.ws_user_stream_url(EndpointHost::FuturesWs, &lk).as_str(),
      "wss://fstream.asterdex.com/ws/secret_listen_token_abc"
    );

    let custom = EndpointOptions::official(Network::Testnet)
      .with_futures_rest_url("https://proxy.example.com/aster/")
      .with_futures_ws_url("wss://proxy.example.com/ws/")
      .resolve()
      .unwrap();
    assert_eq!(
      custom.base_url_for(EndpointHost::FuturesRest),
      "https://proxy.example.com/aster"
    );
    assert_eq!(
      custom.base_url_for(EndpointHost::FuturesWs),
      "wss://proxy.example.com/ws"
    );

    let bad = EndpointOptions::official(Network::Mainnet)
      .with_spot_rest_url("ftp://bad.example.com")
      .resolve()
      .unwrap_err();
    assert_eq!(bad.field(), EndpointUrlField::SpotRest);

    let bad_ws = EndpointOptions::official(Network::Mainnet)
      .with_spot_ws_url("https://not-ws.example.com")
      .resolve()
      .unwrap_err();
    assert_eq!(bad_ws.field(), EndpointUrlField::SpotWs);
  }

  #[test]
  fn rate_limit_budget_and_header_sync() {
    let mut budget = RateLimitBudget::futures_default();
    assert_eq!(budget.config().max_weight(), 2_400);
    assert_eq!(budget.try_acquire(1_000, 100), Ok(()));
    assert_eq!(budget.used(1_000), 100);
    assert_eq!(budget.remaining(1_000), 2_300);

    let headers = AsterResponseHeaders::parse([("x-mbx-used-weight-1m", "2350")]);
    budget.sync_from_headers(1_000, &headers);
    assert_eq!(budget.remaining(1_000), 50);
    assert!(!budget.can_acquire(1_000, 60));

    let throttled = AsterResponseHeaders::parse([("retry-after", "5")]);
    budget.sync_from_headers(1_000, &throttled);
    assert_eq!(budget.retry_after(2_000, 1), Some(Duration::from_secs(4)));
    assert!(budget.can_acquire(6_000, 10));

    let spot = RateLimitBudget::spot_default();
    assert_eq!(spot.config().max_weight(), 6_000);
  }

  #[test]
  fn auth_eip712_nonce_and_two_phase_signing() {
    let domain = Eip712Domain::aster_v3(Network::Mainnet);
    assert_eq!(domain.name(), "AsterSignTransaction");
    assert_eq!(domain.version(), "1");
    assert_eq!(domain.chain_id(), ChainId::new(1666));
    assert_eq!(domain.verifying_contract(), &EvmAddress::zero());

    let sig = sample_sig();
    assert_eq!(format!("{sig:?}"), "SignatureHex([REDACTED])");
    assert!(SignatureHex::parse("0x1234").is_err());
    assert!(SignatureHex::parse(&"a".repeat(130)).is_err());

    let creds = AgentCredentials::try_new(
      "0x1111111111111111111111111111111111111111",
      "0x2222222222222222222222222222222222222222",
    )
    .unwrap();
    assert!(creds.user().is_evm());
    assert!(
      AgentCredentials::try_new(
        "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin",
        "0x2222222222222222222222222222222222222222"
      )
      .is_ok()
    );
    assert!(
      AgentCredentials::try_new("bad-wallet", "0x2222222222222222222222222222222222222222")
        .is_err()
    );

    let mut nonces = NonceTracker::new();
    let n1 = nonces.next_nonce(1_700_000_000_000_000);
    let n2 = nonces.next_nonce(1_700_000_000_000_000);
    assert_eq!(n2.get(), n1.get() + 1);
    assert!(nonces.has_seen(n1));
    assert!(nonces.has_seen(n2));
    assert!(NonceTracker::is_within_drift_window(n1, 1_700_000_030_000));
    assert!(!NonceTracker::is_within_drift_window(n1, 1_700_000_065_000));

    // Evicts oldest entry past 100 tracked nonces.
    for i in 0..100_u64 {
      let _ = nonces.next_nonce(1_700_000_000_000_010 + i);
    }
    assert!(!nonces.has_seen(n1));

    let msg = build_canonical_v3_msg(
      &vec![
        (String::from("symbol"), String::from("BTCUSDT")),
        (String::from("side"), String::from("BUY")),
      ],
      &creds,
      NonceUs::new(123_456_789),
      Some(NonceWindow::try_new(5_000).unwrap()),
    );
    assert_eq!(
      msg.as_str(),
      "nonce=123456789&nonceWindow=5000&side=BUY&signer=0x2222222222222222222222222222222222222222&symbol=BTCUSDT&user=0x1111111111111111111111111111111111111111"
    );

    let signer = FixedSigner { sig: sig.clone() };
    let get_req = EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/fapi/v3/order?symbol=BTCUSDT&orderId=42"),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      1,
      true,
    );
    let signed_get = sign_agent_request(
      get_req,
      &creds,
      Network::Mainnet,
      NonceUs::new(99),
      None,
      &signer,
    )
    .unwrap();
    assert!(signed_get.body().is_empty());
    assert!(signed_get.path_and_query().contains("orderId=42"));
    assert!(signed_get.path_and_query().contains("nonce=99"));
    assert!(
      signed_get
        .path_and_query()
        .ends_with(&format!("&signature={}", sig.as_str()))
    );

    let post_req = EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/order"),
      EncodedBody::FormUrlEncoded(b"symbol=BTCUSDT&side=BUY".to_vec()),
      AuthRequirement::AgentSigned,
      1,
      false,
    );
    let signed_post = sign_agent_request(
      post_req,
      &creds,
      Network::Testnet,
      NonceUs::new(100),
      None,
      &signer,
    )
    .unwrap();
    assert_eq!(signed_post.path_and_query(), "/fapi/v3/order");
    let body_str = core::str::from_utf8(signed_post.body().as_bytes()).unwrap();
    assert!(body_str.starts_with("nonce=100&side=BUY&signer=0x2222"));
    assert!(body_str.ends_with(&format!("&signature={}", sig.as_str())));
    assert_eq!(
      signed_post.body().content_type(),
      Some("application/x-www-form-urlencoded")
    );

    let book = L2BookState::new(Symbol::from("BTCUSDT"));
    assert!(!book.is_synced());
    assert_eq!(book.best_bid(), None);
    assert_eq!(book.mid_price(), None);
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_tests {
  use core::str::FromStr;
  use std::vec;

  use astercurl_types::{
    AccountPrivacyStatus, Asset, AsterChainNetwork, ChainId, ChaseQuantityUnit, ClientOrderId,
    ClientTranId, Decimal, Empty, ErrorCode, EvmAddress, KlineInterval, NonceUs, OrderId,
    OrderSide, OrderType, Symbol, ThinVec, TimeInForce, TimestampMs, UpdateId, WalletAddress,
    WalletTransferKind,
    rest::{
      builder::{ApproveAgentRequest, ApproveBuilderRequest},
      chain::{BatchTransferItem, BatchTransferRequest, ModifyAccountPrivacyRequest},
      futures::{
        ChaseOrderRequest, GuardedCancelOrderRequest, MmpConfig, ModifyOrderRequest,
        NewOrderRequest, OrderBook, WalletTransferRequest,
      },
      spot::SpotOrderRequest,
    },
    ws::{WsDepthUpdate, WsStreamName},
  };

  use crate::{
    AuthRequirement, DecodeError, DepthApplyOutcome, EncodeError, EndpointHost, HttpMethod,
    HttpOperation, JsonCodec, L2BookState, SerdeJson, WsEvent, WsOutbound, WsSession,
    WsSessionConfig,
    http::{
      builder::{
        ApproveAgent, ApproveBuilder, GetAgents, GetApprovedBuilderUsers, GetBuilderCommissions,
        GetBuilderUserTrades,
      },
      chain::{
        GetAccountPrivacy, GetBatchTransferHistory, GetMyStaking, ModifyAccountPrivacy,
        SubmitBatchTransfer,
      },
      futures::{
        BatchOrderResult, CancelAllOpenOrders, CancelOrder, CreateListenKey, GetAccountInfo,
        GetAllBookTickers, GetBalance, GetBookTicker, GetCommissionRate, GetDepth, GetExchangeInfo,
        GetFundingInfo, GetFundingRate, GetIncome, GetIncomePage, GetIndexPriceKlines, GetKlines,
        GetLeverageBrackets, GetMmpConfig, GetOpenOrders, GetPositionRisk, GetPremiumIndex,
        GetServerTime, GetTicker24hr, GuardedCancelOrder, KeepaliveListenKey, ModifyOrder, Ping,
        PlaceBatchOrders, PlaceChaseOrder, PlaceOrder, QueryOrder, ResetMmp, SetMmpConfig,
        WalletTransfer,
      },
      spot::{
        CancelSpotOrder, CreateSpotListenKey, EstimateWithdrawFee, GetSpotAccount, GetSpotDepth,
        GetSpotExchangeInfo, GetSpotKlines, PlaceSpotOrder, QuerySpotOrder, SpotPing,
      },
    },
  };

  #[test]
  fn futures_rest_encode_decode_and_validation() {
    let codec = SerdeJson;

    let ping_req = Ping.encode(&codec).unwrap();
    assert_eq!(ping_req.host(), EndpointHost::FuturesRest);
    assert_eq!(ping_req.path_and_query(), "/fapi/v3/ping");
    assert_eq!(ping_req.auth(), AuthRequirement::Public);
    assert_eq!(Ping.decode(200, b"{}", &codec).unwrap(), Empty);
    assert_eq!(Ping.decode(200, b"", &codec).unwrap(), Empty);

    let st_req = GetServerTime.encode(&codec).unwrap();
    assert_eq!(st_req.path_and_query(), "/fapi/v3/time");
    let st = GetServerTime
      .decode(200, br#"{"serverTime":1797007823043}"#, &codec)
      .unwrap();
    assert_eq!(st.server_time(), TimestampMs::new(1_797_007_823_043));

    let depth_req = GetDepth::new(Symbol::from("BTCUSDT"))
      .with_limit(50)
      .encode(&codec)
      .unwrap();
    assert_eq!(
      depth_req.path_and_query(),
      "/fapi/v3/depth?symbol=BTCUSDT&limit=50"
    );
    assert_eq!(depth_req.weight(), 2);

    let depth_heavy = GetDepth::new(Symbol::from("BTCUSDT"))
      .with_limit(1_000)
      .encode(&codec)
      .unwrap();
    assert_eq!(depth_heavy.weight(), 20);

    let klines_req = GetKlines::new(Symbol::from("BTCUSDT"), KlineInterval::M5)
      .with_limit(200)
      .encode(&codec)
      .unwrap();
    assert_eq!(
      klines_req.path_and_query(),
      "/fapi/v3/klines?symbol=BTCUSDT&interval=5m&limit=200"
    );
    assert_eq!(klines_req.weight(), 2);

    let idx_klines = GetIndexPriceKlines::new(Symbol::from("BTCUSDT"), KlineInterval::H1)
      .encode(&codec)
      .unwrap();
    assert_eq!(
      idx_klines.path_and_query(),
      "/fapi/v3/indexPriceKlines?pair=BTCUSDT&interval=1h"
    );

    assert_eq!(
      GetExchangeInfo.encode(&codec).unwrap().path_and_query(),
      "/fapi/v3/exchangeInfo"
    );
    assert_eq!(
      GetPremiumIndex::new(Symbol::from("BTCUSDT"))
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/fapi/v3/premiumIndex?symbol=BTCUSDT"
    );
    assert_eq!(
      GetFundingRate::new()
        .with_symbol(Symbol::from("BTCUSDT"))
        .with_limit(50)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/fapi/v3/fundingRate?symbol=BTCUSDT&limit=50"
    );
    assert_eq!(
      GetFundingInfo.encode(&codec).unwrap().path_and_query(),
      "/fapi/v3/fundingInfo"
    );
    assert_eq!(
      GetTicker24hr::new(Symbol::from("BTCUSDT"))
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/fapi/v3/ticker/24hr?symbol=BTCUSDT"
    );
    assert_eq!(
      GetBookTicker::new(Symbol::from("BTCUSDT"))
        .encode(&codec)
        .unwrap()
        .weight(),
      1
    );
    assert_eq!(GetAllBookTickers.encode(&codec).unwrap().weight(), 2);

    // Order placement + validation.
    let order = NewOrderRequest::new(Symbol::from("BTCUSDT"), OrderSide::Buy, OrderType::Limit)
      .with_time_in_force(TimeInForce::Gtc)
      .with_quantity(Decimal::from_str("0.5").unwrap())
      .with_price(Decimal::from_str("95000.5").unwrap())
      .with_new_client_order_id(ClientOrderId::try_new("aster-01").unwrap());
    let place_req = PlaceOrder::new(order.clone()).encode(&codec).unwrap();
    assert_eq!(place_req.method(), HttpMethod::Post);
    assert_eq!(place_req.auth(), AuthRequirement::AgentSigned);
    assert!(!place_req.idempotent());
    let form = core::str::from_utf8(place_req.body().as_bytes()).unwrap();
    assert!(form.contains("symbol=BTCUSDT"));
    assert!(form.contains("type=LIMIT"));
    assert!(form.contains("newClientOrderId=aster-01"));

    // Invalid clientOrderId rejected locally.
    let bad_order =
      NewOrderRequest::new(Symbol::from("BTCUSDT"), OrderSide::Buy, OrderType::Market)
        .with_new_client_order_id(ClientOrderId::from("bad space id"));
    assert!(matches!(
      PlaceOrder::new(bad_order).encode(&codec),
      Err(EncodeError::InvalidClientOrderId(_))
    ));

    // Invalid builder fee rejected locally.
    let bad_fee = NewOrderRequest::new(Symbol::from("BTCUSDT"), OrderSide::Buy, OrderType::Market)
      .with_fee_rate(Decimal::from_str("0.01").unwrap());
    assert!(matches!(
      PlaceOrder::new(bad_fee).encode(&codec),
      Err(EncodeError::InvalidBuilderFee(_))
    ));

    // Batch orders size validation + mixed accept/reject response decode.
    assert!(matches!(
      PlaceBatchOrders::new(vec![]).encode(&codec),
      Err(EncodeError::InvalidBatchSize { actual: 0, max: 5 })
    ));
    assert!(matches!(
      PlaceBatchOrders::new(vec![
        order.clone(),
        order.clone(),
        order.clone(),
        order.clone(),
        order.clone(),
        order.clone()
      ])
      .encode(&codec),
      Err(EncodeError::InvalidBatchSize { actual: 6, max: 5 })
    ));
    let batch_op = PlaceBatchOrders::new(vec![order]);
    let batch_req = batch_op.encode(&codec).unwrap();
    assert_eq!(batch_req.weight(), 5);
    assert!(
      core::str::from_utf8(batch_req.body().as_bytes())
        .unwrap()
        .starts_with("batchOrders=")
    );
    let batch_resp = batch_op
      .decode(
        200,
        br#"[{"code":-2019,"msg":"Margin is insufficient."}]"#,
        &codec,
      )
      .unwrap();
    assert_eq!(batch_resp.len(), 1);
    assert!(matches!(
      &batch_resp[0],
      BatchOrderResult::Rejected(err) if err.code() == ErrorCode::MARGIN_NOT_SUFFICIENT
    ));

    // Modify / Query / Cancel / GuardedCancel require orderId or origClientOrderId.
    assert!(
      QueryOrder::new(Symbol::from("BTCUSDT"))
        .encode(&codec)
        .is_err()
    );
    assert!(
      CancelOrder::new(Symbol::from("BTCUSDT"))
        .encode(&codec)
        .is_err()
    );
    assert!(
      ModifyOrder::new(ModifyOrderRequest::new(
        Symbol::from("BTCUSDT"),
        OrderSide::Buy,
        Decimal::ONE,
        Decimal::TEN
      ))
      .encode(&codec)
      .is_err()
    );
    let guarded = GuardedCancelOrder::new(
      GuardedCancelOrderRequest::new(Symbol::from("BTCUSDT")).with_order_id(OrderId::new(77)),
    )
    .encode(&codec)
    .unwrap();
    assert_eq!(
      guarded.path_and_query(),
      "/fapi/v3/guardedCancelOrder?symbol=BTCUSDT&orderId=77"
    );

    let cancel_all = CancelAllOpenOrders::new(Symbol::from("BTCUSDT"));
    assert_eq!(
      cancel_all.encode(&codec).unwrap().path_and_query(),
      "/fapi/v3/allOpenOrders?symbol=BTCUSDT"
    );
    let ack = cancel_all
      .decode(200, br#"{"code":200,"msg":"done"}"#, &codec)
      .unwrap();
    assert_eq!(ack.code(), ErrorCode::new(200));
    assert_eq!(ack.msg(), "done");

    // Chase, account, MMP, transfer, listenKey encodings.
    let chase = PlaceChaseOrder::new(ChaseOrderRequest::new(
      Symbol::from("BTCUSDT"),
      OrderSide::Buy,
      Decimal::ONE,
      ChaseQuantityUnit::Base,
    ))
    .encode(&codec)
    .unwrap();
    assert_eq!(chase.path_and_query(), "/fapi/v3/chase");
    assert_eq!(GetOpenOrders::new().encode(&codec).unwrap().weight(), 40);
    assert_eq!(
      GetOpenOrders::new()
        .with_symbol(Symbol::from("BTCUSDT"))
        .encode(&codec)
        .unwrap()
        .weight(),
      1
    );
    assert_eq!(
      GetBalance.encode(&codec).unwrap().path_and_query(),
      "/fapi/v3/balance"
    );
    assert_eq!(
      GetAccountInfo.encode(&codec).unwrap().path_and_query(),
      "/fapi/v3/accountWithJoinMargin"
    );
    assert_eq!(
      GetPositionRisk::new()
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/fapi/v3/positionRisk"
    );
    assert_eq!(
      GetIncome::new().encode(&codec).unwrap().path_and_query(),
      "/fapi/v3/income"
    );
    assert_eq!(
      GetIncomePage::new()
        .with_page(2)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/fapi/v3/incomePage?page=2"
    );
    assert_eq!(
      GetLeverageBrackets::new()
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/fapi/v3/leverageBrackets"
    );
    assert_eq!(
      GetCommissionRate::new(Symbol::from("BTCUSDT"))
        .encode(&codec)
        .unwrap()
        .weight(),
      20
    );
    assert_eq!(
      SetMmpConfig::new(MmpConfig::new(Symbol::from("BTCUSDT"), 5_000, 10_000))
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/fapi/v3/mmp"
    );
    assert_eq!(
      GetMmpConfig::new(Symbol::from("BTCUSDT"))
        .encode(&codec)
        .unwrap()
        .method(),
      HttpMethod::Get
    );
    assert_eq!(
      ResetMmp::new(Symbol::from("BTCUSDT"))
        .encode(&codec)
        .unwrap()
        .method(),
      HttpMethod::Delete
    );
    assert_eq!(
      WalletTransfer::new(WalletTransferRequest::new(
        Decimal::TEN,
        Asset::from("USDT"),
        ClientTranId::try_new_wallet("tx-1").unwrap(),
        WalletTransferKind::FutureSpot
      ))
      .encode(&codec)
      .unwrap()
      .path_and_query(),
      "/fapi/v3/asset/wallet/transfer"
    );
    assert_eq!(
      CreateListenKey.encode(&codec).unwrap().method(),
      HttpMethod::Post
    );
    assert_eq!(
      KeepaliveListenKey.encode(&codec).unwrap().method(),
      HttpMethod::Put
    );

    // Structured non-2xx API error vs unstructured HTTP status error.
    let api_err = GetServerTime
      .decode(429, br#"{"code":-1003,"msg":"Too many requests"}"#, &codec)
      .unwrap_err();
    match api_err {
      DecodeError::Api(resp) => {
        assert_eq!(resp.status(), 429);
        assert_eq!(resp.code(), ErrorCode::TOO_MANY_REQUESTS);
        assert!(resp.is_rate_limit());
        assert!(!resp.is_auth_error());
      }
      other => panic!("expected DecodeError::Api, got {other:?}"),
    }

    let raw_err = GetServerTime
      .decode(503, b"service temporarily unavailable", &codec)
      .unwrap_err();
    assert!(matches!(raw_err, DecodeError::HttpStatus(e) if e.status() == 503));
  }

  #[test]
  fn builder_spot_and_chain_operations() {
    let codec = SerdeJson;
    let user = WalletAddress::try_new("0x1111111111111111111111111111111111111111").unwrap();
    let agent = EvmAddress::try_new("0x2222222222222222222222222222222222222222").unwrap();

    // can_withdraw = true requires non-empty ip_whitelist.
    let bad_approve = ApproveAgentRequest::new(
      AsterChainNetwork::Mainnet,
      user.clone(),
      astercurl_types::Utf8Bytes::from_static("bot"),
      agent.clone(),
      TimestampMs::new(1_900_000_000_000),
      true,
      true,
      true,
      NonceUs::new(1),
      ChainId::new(56),
    );
    assert!(
      ApproveAgent::new(bad_approve.clone())
        .encode(&codec)
        .is_err()
    );

    let ok_approve =
      bad_approve.with_ip_whitelist(astercurl_types::Utf8Bytes::from_static("1.2.3.4"));
    let req = ApproveAgent::new(ok_approve).encode(&codec).unwrap();
    assert_eq!(req.auth(), AuthRequirement::MainWalletSigned);
    assert_eq!(req.path_and_query(), "/fapi/v3/approveAgent");

    let bad_builder = ApproveBuilderRequest::new(
      AsterChainNetwork::Mainnet,
      user.clone(),
      agent.clone(),
      Decimal::from_str("0.002").unwrap(),
      astercurl_types::Utf8Bytes::from_static("builder"),
      NonceUs::new(2),
      ChainId::new(56),
    );
    assert!(matches!(
      ApproveBuilder::new(bad_builder).encode(&codec),
      Err(EncodeError::InvalidBuilderFee(_))
    ));
    assert_eq!(
      GetAgents.encode(&codec).unwrap().path_and_query(),
      "/fapi/v3/agent"
    );
    assert_eq!(
      GetApprovedBuilderUsers::new()
        .with_page(1)
        .with_page_size(50)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/fapi/v3/builder/approvedUserList?page=1&pageSize=50"
    );
    assert_eq!(
      GetBuilderCommissions::new()
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/fapi/v3/builder/userCommissions"
    );
    assert_eq!(
      GetBuilderUserTrades::new()
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/fapi/v3/builder/userTrades"
    );

    // Spot operations hit SpotRest (`/api/v3/*`).
    assert_eq!(
      SpotPing.encode(&codec).unwrap().host(),
      EndpointHost::SpotRest
    );
    assert_eq!(
      GetSpotExchangeInfo::new()
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/api/v3/exchangeInfo"
    );
    assert_eq!(
      GetSpotDepth::new(Symbol::from("ASTERUSDT"))
        .with_limit(50)
        .encode(&codec)
        .unwrap()
        .weight(),
      1
    );
    assert_eq!(
      GetSpotKlines::new(Symbol::from("ASTERUSDT"), KlineInterval::M15)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/api/v3/klines?symbol=ASTERUSDT&interval=15m"
    );
    let spot_order = PlaceSpotOrder::new(
      SpotOrderRequest::new(Symbol::from("ASTERUSDT"), OrderSide::Buy, OrderType::Limit)
        .with_price(Decimal::ONE)
        .with_quantity(Decimal::TEN)
        .with_time_in_force(TimeInForce::Gtc),
    )
    .encode(&codec)
    .unwrap();
    assert_eq!(spot_order.host(), EndpointHost::SpotRest);
    assert_eq!(spot_order.path_and_query(), "/api/v3/order");
    assert!(
      QuerySpotOrder::new(Symbol::from("ASTERUSDT"))
        .with_order_id(OrderId::new(1))
        .encode(&codec)
        .is_ok()
    );
    assert!(
      CancelSpotOrder::new(Symbol::from("ASTERUSDT"))
        .with_order_id(OrderId::new(1))
        .encode(&codec)
        .is_ok()
    );
    assert_eq!(
      GetSpotAccount.encode(&codec).unwrap().path_and_query(),
      "/api/v3/account"
    );
    assert_eq!(
      CreateSpotListenKey.encode(&codec).unwrap().path_and_query(),
      "/api/v3/listenKey"
    );
    assert_eq!(
      EstimateWithdrawFee::new(ChainId::new(56), Asset::from("USDT"))
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/api/v3/aster/withdraw/estimateFee?chainId=56&asset=USDT"
    );

    // Aster Chain operations hit ChainRest (`/aster-chain/v3/*`).
    assert_eq!(
      GetAccountPrivacy.encode(&codec).unwrap().host(),
      EndpointHost::ChainRest
    );
    assert_eq!(
      ModifyAccountPrivacy::new(ModifyAccountPrivacyRequest::new(
        AccountPrivacyStatus::Private
      ))
      .encode(&codec)
      .unwrap()
      .path_and_query(),
      "/aster-chain/v3/account/modify-status"
    );
    assert!(matches!(
      SubmitBatchTransfer::new(BatchTransferRequest::new(
        ClientTranId::try_new_batch("batch_id_0123456789012345").unwrap(),
        ThinVec::new()
      ))
      .encode(&codec),
      Err(EncodeError::InvalidBatchSize { actual: 0, max: 10 })
    ));
    let batch_tx = SubmitBatchTransfer::new(BatchTransferRequest::new(
      ClientTranId::try_new_batch("batch_id_0123456789012345").unwrap(),
      ThinVec::from(vec![BatchTransferItem::new(
        user,
        Asset::from("USDT"),
        Decimal::TEN,
      )]),
    ))
    .encode(&codec)
    .unwrap();
    assert_eq!(batch_tx.host(), EndpointHost::ChainRest);
    assert_eq!(batch_tx.path_and_query(), "/aster-chain/v3/batch-transfer");
    assert_eq!(
      GetBatchTransferHistory::new()
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/aster-chain/v3/batch-transfer/history"
    );
    assert_eq!(
      GetMyStaking.encode(&codec).unwrap().path_and_query(),
      "/aster-chain/v3/staking/myStaking"
    );
  }

  #[test]
  fn l2_book_futures_and_spot_sync() {
    let codec = SerdeJson;
    let snapshot: OrderBook = codec
      .decode_slice(
        br#"{"lastUpdateId":100,"bids":[["95000.0","1.5"],["94999.0","2.0"]],"asks":[["95001.0","3.0"]]}"#,
      )
      .unwrap();

    let mut book = L2BookState::new(Symbol::from("BTCUSDT"));
    let stale: WsDepthUpdate = codec
      .decode_slice(
        br#"{"e":"depthUpdate","E":1,"s":"BTCUSDT","U":98,"u":100,"pu":97,"b":[["95000.0","9.0"]],"a":[]}"#,
      )
      .unwrap();
    assert_eq!(
      book.apply_futures_delta(&stale),
      DepthApplyOutcome::AwaitingSnapshot
    );

    book.apply_snapshot(&snapshot);
    assert!(book.is_synced());
    assert_eq!(
      book.best_bid(),
      Some((
        Decimal::from_str("95000.0").unwrap(),
        Decimal::from_str("1.5").unwrap()
      ))
    );
    assert_eq!(book.spread(), Some(Decimal::from_str("1.0").unwrap()));
    assert_eq!(
      book.mid_price(),
      Some(Decimal::from_str("95000.5").unwrap())
    );

    // Stale delta ignored.
    assert_eq!(
      book.apply_futures_delta(&stale),
      DepthApplyOutcome::IgnoredStale
    );

    // First bridging delta (U <= 101 <= u).
    let d1: WsDepthUpdate = codec
      .decode_slice(
        br#"{"e":"depthUpdate","E":2,"s":"BTCUSDT","U":101,"u":105,"pu":100,"b":[["95000.0","0"],["95000.5","4.0"]],"a":[]}"#,
      )
      .unwrap();
    assert_eq!(book.apply_futures_delta(&d1), DepthApplyOutcome::Applied);
    assert_eq!(book.last_update_id(), Some(UpdateId::new(105)));
    assert_eq!(
      book.best_bid(),
      Some((
        Decimal::from_str("95000.5").unwrap(),
        Decimal::from_str("4.0").unwrap()
      ))
    );

    // Chained delta (pu == 105).
    let d2: WsDepthUpdate = codec
      .decode_slice(
        br#"{"e":"depthUpdate","E":3,"s":"BTCUSDT","U":106,"u":108,"pu":105,"b":[],"a":[["95001.0","1.0"]]}"#,
      )
      .unwrap();
    assert_eq!(book.apply_futures_delta(&d2), DepthApplyOutcome::Applied);
    assert_eq!(book.last_update_id(), Some(UpdateId::new(108)));

    // Broken chain (pu == 107 != 108) resets book.
    let gap: WsDepthUpdate = codec
      .decode_slice(
        br#"{"e":"depthUpdate","E":4,"s":"BTCUSDT","U":109,"u":110,"pu":107,"b":[],"a":[]}"#,
      )
      .unwrap();
    assert_eq!(
      book.apply_futures_delta(&gap),
      DepthApplyOutcome::SequenceGap {
        expected_prev_u: UpdateId::new(108),
        received_pu: Some(UpdateId::new(107))
      }
    );
    assert!(!book.is_synced());
    assert!(book.book().is_empty());

    // Spot chaining (U == prev.u + 1 without `pu`).
    book.apply_snapshot(&snapshot);
    let spot1: WsDepthUpdate = codec
      .decode_slice(
        br#"{"e":"depthUpdate","E":5,"s":"BTCUSDT","U":100,"u":102,"b":[["95000.0","2.5"]],"a":[]}"#,
      )
      .unwrap();
    assert_eq!(book.apply_spot_delta(&spot1), DepthApplyOutcome::Applied);
    let spot_gap: WsDepthUpdate = codec
      .decode_slice(br#"{"e":"depthUpdate","E":6,"s":"BTCUSDT","U":105,"u":106,"b":[],"a":[]}"#)
      .unwrap();
    assert!(matches!(
      book.apply_spot_delta(&spot_gap),
      DepthApplyOutcome::SequenceGap { .. }
    ));
  }

  #[test]
  fn ws_session_replay_dispatch_and_timers() {
    let codec = SerdeJson;
    let sym = Symbol::from("BTCUSDT");
    let stream = WsStreamName::book_ticker(&sym);

    let cfg = WsSessionConfig::new()
      .with_max_connection_lifetime_ms(100_000)
      .with_listen_key_keepalive_ms(30_000);
    let mut session = WsSession::new(cfg).with_listen_key();

    // Register desired stream before connect.
    assert_eq!(session.subscribe([stream.clone()], &codec).unwrap(), None);
    assert_eq!(session.desired_subscriptions(), &[stream.clone()]);
    assert!(session.confirmed_subscriptions().is_empty());

    // Connect triggers replay SUBSCRIBE frame with id = 1.
    session.on_connected(1_000, &codec).unwrap();
    assert_eq!(session.poll_event(), Some(WsEvent::Connected));
    let out = session.poll_outbound().unwrap();
    match out {
      WsOutbound::SendText(txt) => {
        assert!(txt.as_str().contains("\"SUBSCRIBE\""));
        assert!(txt.as_str().contains("btcusdt@bookTicker"));
        assert!(txt.as_str().contains("\"id\":1"));
      }
      other => panic!("expected SendText, got {other:?}"),
    }

    // Server ACK confirms subscription.
    session
      .on_text(r#"{"result":null,"id":1}"#, 1_100, &codec)
      .unwrap();
    assert!(matches!(session.poll_event(), Some(WsEvent::ControlAck(_))));
    assert_eq!(session.confirmed_subscriptions(), &[stream.clone()]);

    // Raw market event.
    session
      .on_text(
        r#"{"e":"bookTicker","u":55,"E":1797007823000,"T":1797007822999,"s":"BTCUSDT","b":"95000.0","B":"1.0","a":"95000.5","A":"2.0"}"#,
        1_200,
        &codec,
      )
      .unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsEvent::MarketEvent(_))
    ));

    // Combined envelope event.
    session
      .on_text(
        r#"{"stream":"btcusdt@bookTicker","data":{"e":"bookTicker","u":56,"s":"BTCUSDT","b":"95000.0","B":"1.0","a":"95000.5","A":"2.0"}}"#,
        1_300,
        &codec,
      )
      .unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsEvent::CombinedMarketEvent { .. })
    ));

    // Array event (`!markPrice@arr`).
    session
      .on_text(
        r#"[{"e":"markPriceUpdate","E":1797007823000,"s":"BTCUSDT","p":"95000.1","i":"94999.9","P":"95000.0","r":"0.0001","T":1797033600000}]"#,
        1_400,
        &codec,
      )
      .unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsEvent::MarketEvents(_))
    ));

    // User stream `listenKeyExpired`.
    session
      .on_text(
        r#"{"e":"listenKeyExpired","E":1797007825000,"listenKey":"expired_key"}"#,
        1_500,
        &codec,
      )
      .unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsEvent::ListenKeyExpired(_))
    ));

    // Server Ping -> Pong.
    session.on_ping(b"hb".to_vec(), 2_000);
    assert_eq!(
      session.poll_outbound(),
      Some(WsOutbound::SendPong(b"hb".to_vec()))
    );

    // Idle heartbeat ping at 2_000 + 20_000 = 22_000.
    session.tick(22_000);
    assert_eq!(session.poll_outbound(), Some(WsOutbound::SendPing));

    // Pong arrives -> clears pong timeout; at 31_000 listenKey keepalive fires.
    session.on_pong(23_000);
    session.tick(31_000);
    assert_eq!(
      session.poll_outbound(),
      Some(WsOutbound::KeepaliveListenKey)
    );

    // Connection max lifetime rollover at 1_000 + 100_000 = 101_000.
    session.tick(101_000);
    assert_eq!(session.poll_outbound(), Some(WsOutbound::Reconnect));

    // Disconnect preserves desired subscriptions while clearing confirmed.
    session.on_disconnected();
    assert_eq!(session.poll_event(), Some(WsEvent::Disconnected));
    assert_eq!(session.desired_subscriptions(), &[stream]);
    assert!(session.confirmed_subscriptions().is_empty());
  }
}
