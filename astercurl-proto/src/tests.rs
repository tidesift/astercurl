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

#[test]
fn core_display_and_unrelated_headers() {
  use std::string::ToString;

  assert_eq!(Network::Mainnet.to_string(), "mainnet");
  assert_eq!(Network::Testnet.to_string(), "testnet");
  assert_eq!(
    Network::Testnet.base_url(EndpointHost::SpotRest),
    "https://sapi.asterdex-testnet.com"
  );
  assert_eq!(
    Network::Testnet.base_url(EndpointHost::ChainRest),
    "https://chainapi.asterdex-testnet.com"
  );
  assert_eq!(
    Network::Testnet.base_url(EndpointHost::FuturesWs),
    "wss://fstream.asterdex-testnet.com"
  );
  assert_eq!(
    Network::Testnet.base_url(EndpointHost::SpotWs),
    "wss://sstream.asterdex-testnet.com"
  );

  assert_eq!(EndpointHost::FuturesRest.to_string(), "futures-rest");
  assert_eq!(EndpointHost::SpotRest.to_string(), "spot-rest");
  assert_eq!(EndpointHost::ChainRest.to_string(), "chain-rest");
  assert_eq!(EndpointHost::FuturesWs.to_string(), "futures-ws");
  assert_eq!(EndpointHost::SpotWs.to_string(), "spot-ws");

  assert_eq!(
    EndpointUrlField::FuturesRest.to_string(),
    "futures_rest_url"
  );
  assert_eq!(EndpointUrlField::SpotRest.to_string(), "spot_rest_url");
  assert_eq!(EndpointUrlField::ChainRest.to_string(), "chain_rest_url");
  assert_eq!(EndpointUrlField::FuturesWs.to_string(), "futures_ws_url");
  assert_eq!(EndpointUrlField::SpotWs.to_string(), "spot_ws_url");

  let ignored = AsterResponseHeaders::parse([("X-Unrelated-Header", "999")]);
  assert_eq!(ignored.used_weight_1m(), None);
  assert_eq!(ignored.order_count_10s(), None);
  assert_eq!(ignored.order_count_1m(), None);
  assert_eq!(ignored.retry_after(), None);
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use core::time::Duration;
  use std::{format, string::String};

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
    let n1 = nonces.next_nonce(1_700_000_000_000_000).unwrap();
    let n2 = nonces.next_nonce(1_700_000_000_000_000).unwrap();
    assert_eq!(n2.get(), n1.get() + 1);
    assert!(nonces.has_seen(n1));
    assert!(nonces.has_seen(n2));
    assert!(NonceTracker::is_within_drift_window(n1, 1_700_000_030_000));
    assert!(!NonceTracker::is_within_drift_window(n1, 1_700_000_065_000));

    // Evicts oldest entry past 100 tracked nonces.
    for i in 0..100_u64 {
      let _ = nonces.next_nonce(1_700_000_000_000_010 + i).unwrap();
    }
    assert!(!nonces.has_seen(n1));

    let msg = build_canonical_v3_msg(
      &[
        (String::from("symbol"), String::from("BTCUSDT")),
        (String::from("side"), String::from("BUY")),
      ],
      &creds,
      NonceUs::new(123_456_789),
      Some(NonceWindow::try_new(5_000).unwrap()),
    )
    .unwrap();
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

  #[test]
  fn alloc_defaults_errors_auth_and_operation_helpers() {
    use std::string::ToString;

    use astercurl_types::{ApiError, ErrorCode};

    use crate::ApiErrorResponse;

    let tn = Endpoints::testnet();
    assert_eq!(tn.network(), Network::Testnet);
    let def_ep = Endpoints::default();
    assert_eq!(def_ep.network(), Network::Mainnet);

    let def_rl = RateLimitBudget::default();
    assert_eq!(def_rl.config().max_weight(), 2_400);

    let expired_err = ApiErrorResponse::new(
      400,
      ApiError::new(ErrorCode::NONCE_WINDOW_EXPIRED, "nonce window expired"),
    );
    assert_eq!(expired_err.message(), "nonce window expired");
    assert!(expired_err.is_nonce_window_expired());
    assert!(!expired_err.is_execution_unknown());
    assert!(!expired_err.is_auth_error());
    assert!(!expired_err.is_rate_limit());

    let unknown_503 = ApiErrorResponse::new(
      503,
      ApiError::new(ErrorCode::UNKNOWN, "temporarily unavailable"),
    );
    assert!(unknown_503.is_execution_unknown());
    let timeout_err = ApiErrorResponse::new(400, ApiError::new(ErrorCode::TIMEOUT, "timeout"));
    assert!(timeout_err.is_execution_unknown());
    let auth_401 = ApiErrorResponse::new(401, ApiError::new(ErrorCode::UNAUTHORIZED, "denied"));
    assert!(auth_401.is_auth_error());
    let ban_418 = ApiErrorResponse::new(418, ApiError::new(ErrorCode::UNKNOWN, "banned"));
    assert!(ban_418.is_rate_limit());

    let sig = sample_sig();
    assert_eq!(sig.to_string(), sig.as_str());

    let mut nonces = NonceTracker::new();
    assert_eq!(nonces.last(), None);
    let n1 = nonces.next_nonce(1_700_000_000_000_000).unwrap();
    assert_eq!(nonces.last(), Some(n1));

    let creds = AgentCredentials::try_new(
      "0x1111111111111111111111111111111111111111",
      "0x2222222222222222222222222222222222222222",
    )
    .unwrap();
    let signer = FixedSigner { sig };
    let flag_req = EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Get,
      Utf8Bytes::from_static("/fapi/v3/order?flagOnly&symbol=BTCUSDT"),
      EncodedBody::Empty,
      AuthRequirement::AgentSigned,
      1,
      true,
    );
    assert!(flag_req.requires_agent_signature());
    assert!(!flag_req.requires_main_wallet_signature());
    let signed_flag = sign_agent_request(
      flag_req,
      &creds,
      Network::Mainnet,
      NonceUs::new(55),
      None,
      &signer,
    )
    .unwrap();
    assert!(signed_flag.path_and_query().contains("flagOnly=&"));

    let main_wallet_req = EncodedRequest::new(
      EndpointHost::FuturesRest,
      HttpMethod::Post,
      Utf8Bytes::from_static("/fapi/v3/approveAgent"),
      EncodedBody::Empty,
      AuthRequirement::MainWalletSigned,
      1,
      false,
    );
    assert!(!main_wallet_req.requires_agent_signature());
    assert!(main_wallet_req.requires_main_wallet_signature());
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_tests {
  use core::str::FromStr;
  use std::{string::ToString, vec};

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
        SubmitBatchTransfer, TransferAuthorization,
      },
      futures::{
        BatchOrderResult, CancelAllOpenOrders, CancelOrder, CloseListenKey, CreateListenKey,
        GetAccountInfo, GetAllBookTickers, GetBalance, GetBookTicker, GetCommissionRate, GetDepth,
        GetExchangeInfo, GetFundingInfo, GetFundingRate, GetIncome, GetIncomePage,
        GetIndexPriceKlines, GetKlines, GetLeverageBrackets, GetMmpConfig, GetOpenOrders,
        GetPositionRisk, GetPremiumIndex, GetServerTime, GetTicker24hr, GuardedCancelOrder,
        KeepaliveListenKey, ModifyOrder, Ping, PlaceBatchOrders, PlaceChaseOrder, PlaceOrder,
        QueryOrder, ResetMmp, SetMmpConfig, WalletTransfer,
      },
      spot::{
        CancelSpotOrder, CreateSpotListenKey, EstimateWithdrawFee, GetSpotAccount, GetSpotDepth,
        GetSpotExchangeInfo, GetSpotKlines, PlaceSpotOrder, QuerySpotOrder, SpotPing,
      },
    },
  };

  #[test]
  fn reset_mmp_uses_post_and_is_not_retry_safe() {
    let req = ResetMmp::new(Symbol::from("BTCUSDT"))
      .encode(&SerdeJson)
      .unwrap();
    assert_eq!(req.method(), HttpMethod::Post);
    assert_eq!(req.path_and_query(), "/fapi/v3/mmpReset");
    assert_eq!(req.body().as_bytes(), b"symbol=BTCUSDT");
    assert!(!req.idempotent());
  }

  #[test]
  fn set_mmp_accepts_true_and_rejects_false() {
    let op = SetMmpConfig::new(MmpConfig::new(Symbol::from("BTCUSDT"), 5_000, 10_000));
    assert!(!op.encode(&SerdeJson).unwrap().idempotent());
    assert_eq!(op.decode(200, b"true", &SerdeJson).unwrap(), Empty);
    assert!(op.decode(200, b"false", &SerdeJson).is_err());
    assert_eq!(op.decode(200, b"{}", &SerdeJson).unwrap(), Empty);
  }

  #[test]
  fn reset_mmp_accepts_true_and_rejects_false() {
    let op = ResetMmp::new(Symbol::from("BTCUSDT"));
    assert_eq!(op.decode(200, b"true", &SerdeJson).unwrap(), Empty);
    assert!(op.decode(200, b"false", &SerdeJson).is_err());
    assert_eq!(op.decode(200, b"{}", &SerdeJson).unwrap(), Empty);
  }

  #[test]
  fn get_mmp_accepts_single_matching_list_entry() {
    let op = GetMmpConfig::new(Symbol::from("BTCUSDT"));
    let config = op
      .decode(
        200,
        br#"[{"symbol":"BTCUSDT","windowTimeInMilliseconds":5000,"frozenTimeInMilliseconds":10000,"qtyLimit":10,"valueLimit":200000000,"deltaLimit":100000000}]"#,
        &SerdeJson,
      )
      .unwrap();
    assert_eq!(config.symbol(), &Symbol::from("BTCUSDT"));
    assert_eq!(config.window_time_in_milliseconds(), 5_000);
    assert_eq!(config.frozen_time_in_milliseconds(), 10_000);
    assert_eq!(config.qty_limit(), Some(Decimal::TEN));
    assert_eq!(config.value_limit(), Some(Decimal::from(200_000_000_u64)));
    assert_eq!(config.delta_limit(), Some(Decimal::from(100_000_000_u64)));
  }

  #[test]
  fn get_mmp_accepts_legacy_matching_object() {
    let op = GetMmpConfig::new(Symbol::from("BTCUSDT"));
    let config = op
      .decode(
        200,
        br#"{"symbol":"BTCUSDT","windowTimeInMilliseconds":5000,"frozenTimeInMilliseconds":10000}"#,
        &SerdeJson,
      )
      .unwrap();
    assert_eq!(config.symbol(), &Symbol::from("BTCUSDT"));
  }

  #[test]
  fn get_mmp_rejects_another_symbol_in_list() {
    let op = GetMmpConfig::new(Symbol::from("BTCUSDT"));
    assert!(op
      .decode(
        200,
        br#"[{"symbol":"ETHUSDT","windowTimeInMilliseconds":5000,"frozenTimeInMilliseconds":10000}]"#,
        &SerdeJson,
      )
      .is_err());
  }

  #[test]
  fn get_mmp_rejects_another_symbol_in_object() {
    let op = GetMmpConfig::new(Symbol::from("BTCUSDT"));
    assert!(
      op.decode(
        200,
        br#"{"symbol":"ETHUSDT","windowTimeInMilliseconds":5000,"frozenTimeInMilliseconds":10000}"#,
        &SerdeJson,
      )
      .is_err()
    );
  }

  #[test]
  fn builder_pagination_uses_limit_query_parameter() {
    let requests = [
      GetApprovedBuilderUsers::new()
        .with_page(2)
        .with_page_size(37)
        .encode(&SerdeJson)
        .unwrap(),
      GetBuilderCommissions::new()
        .with_page(2)
        .with_page_size(37)
        .encode(&SerdeJson)
        .unwrap(),
      GetBuilderUserTrades::new()
        .with_page(2)
        .with_page_size(37)
        .encode(&SerdeJson)
        .unwrap(),
    ];
    for req in requests {
      assert_eq!(
        req.path_and_query().split_once('?').unwrap().1,
        "page=2&limit=37"
      );
    }
  }

  fn assert_spot_stp_mode(mode: astercurl_types::StpMode, expected: &str) {
    let req = PlaceSpotOrder::new(
      SpotOrderRequest::new(Symbol::from("BTCUSDT"), OrderSide::Buy, OrderType::Limit)
        .with_stp_mode(mode),
    )
    .encode(&SerdeJson)
    .unwrap();
    let body = core::str::from_utf8(req.body().as_bytes()).unwrap();
    assert!(body.split('&').any(|part| part == expected), "{body}");
    assert!(!body.split('&').any(|part| part.starts_with("stpMode=")));
  }

  #[test]
  fn spot_stp_none_uses_numeric_mode() {
    assert_spot_stp_mode(
      astercurl_types::StpMode::None,
      "selfTradingProtectionMode=1",
    );
  }

  #[test]
  fn spot_stp_expire_taker_uses_numeric_mode() {
    assert_spot_stp_mode(
      astercurl_types::StpMode::ExpireTaker,
      "selfTradingProtectionMode=2",
    );
  }

  #[test]
  fn spot_stp_expire_maker_uses_numeric_mode() {
    assert_spot_stp_mode(
      astercurl_types::StpMode::ExpireMaker,
      "selfTradingProtectionMode=4",
    );
  }

  #[test]
  fn spot_stp_expire_both_uses_numeric_mode() {
    assert_spot_stp_mode(
      astercurl_types::StpMode::ExpireBoth,
      "selfTradingProtectionMode=8",
    );
  }

  #[test]
  fn spot_stp_is_omitted_when_absent() {
    let req = PlaceSpotOrder::new(SpotOrderRequest::new(
      Symbol::from("BTCUSDT"),
      OrderSide::Buy,
      OrderType::Limit,
    ))
    .encode(&SerdeJson)
    .unwrap();
    let body = core::str::from_utf8(req.body().as_bytes()).unwrap();
    assert!(!body.contains("selfTradingProtectionMode="));
    assert!(!body.contains("stpMode="));
  }

  #[test]
  fn futures_stp_keeps_text_mode() {
    let req = PlaceOrder::new(
      NewOrderRequest::new(Symbol::from("BTCUSDT"), OrderSide::Buy, OrderType::Limit)
        .with_stp_mode(astercurl_types::StpMode::ExpireTaker),
    )
    .encode(&SerdeJson)
    .unwrap();
    let body = core::str::from_utf8(req.body().as_bytes()).unwrap();
    assert!(body.split('&').any(|part| part == "stpMode=EXPIRE_TAKER"));
    assert!(!body.contains("selfTradingProtectionMode="));
  }

  #[test]
  fn cancel_all_is_not_retry_safe() {
    let req = CancelAllOpenOrders::new(Symbol::from("BTCUSDT"))
      .encode(&SerdeJson)
      .unwrap();
    assert!(!req.idempotent());
  }

  #[test]
  fn futures_cancel_is_not_retry_safe_for_either_identifier() {
    let symbol = Symbol::from("BTCUSDT");
    let by_id = CancelOrder::new(symbol.clone()).with_order_id(OrderId::new(77));
    assert!(!by_id.encode(&SerdeJson).unwrap().idempotent());
    let by_client = CancelOrder::new(symbol.clone())
      .with_orig_client_order_id(ClientOrderId::from_static("client-77"));
    assert!(!by_client.encode(&SerdeJson).unwrap().idempotent());
    let both = CancelOrder::new(symbol)
      .with_order_id(OrderId::new(77))
      .with_orig_client_order_id(ClientOrderId::from_static("client-77"));
    assert!(!both.encode(&SerdeJson).unwrap().idempotent());
  }

  #[test]
  fn spot_cancel_is_not_retry_safe_for_either_identifier() {
    let symbol = Symbol::from("BTCUSDT");
    let by_id = CancelSpotOrder::new(symbol.clone()).with_order_id(OrderId::new(77));
    assert!(!by_id.encode(&SerdeJson).unwrap().idempotent());
    let by_client = CancelSpotOrder::new(symbol.clone())
      .with_orig_client_order_id(ClientOrderId::from_static("client-77"));
    assert!(!by_client.encode(&SerdeJson).unwrap().idempotent());
    let both = CancelSpotOrder::new(symbol)
      .with_order_id(OrderId::new(77))
      .with_orig_client_order_id(ClientOrderId::from_static("client-77"));
    assert!(!both.encode(&SerdeJson).unwrap().idempotent());
  }

  #[test]
  fn futures_wallet_transfer_and_listen_key_mutations_are_not_retry_safe() {
    let transfer = WalletTransfer::new(WalletTransferRequest::new(
      Decimal::TEN,
      Asset::from("USDT"),
      ClientTranId::try_new_wallet("tx-1").unwrap(),
      WalletTransferKind::FutureSpot,
    ))
    .encode(&SerdeJson)
    .unwrap();
    assert_eq!(transfer.weight(), 50);
    assert!(!transfer.idempotent());
    assert!(!CreateListenKey.encode(&SerdeJson).unwrap().idempotent());
    assert!(!KeepaliveListenKey.encode(&SerdeJson).unwrap().idempotent());
    assert!(!CloseListenKey.encode(&SerdeJson).unwrap().idempotent());
  }

  #[test]
  fn futures_trade_margin_asset_remains_optional() {
    use crate::http::futures::GetUserTrades;
    use astercurl_types::TradeId;

    let op = GetUserTrades::new(Symbol::from("BTCUSDT"));
    let result = op.decode(200, br#"[{"buyer":false,"commission":"-0.07819010","commissionAsset":"USDT","id":698759,"maker":false,"orderId":25851813,"price":"7819.01","qty":"0.002","quoteQty":"15.63802","realizedPnl":"-0.91539999","side":"SELL","positionSide":"SHORT","symbol":"BTCUSDT","time":1569514978020}]"#, &SerdeJson).unwrap();
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].id(), TradeId::new(698_759));
    assert!(result[0].margin_asset().is_none());
    assert_eq!(result[0].commission().to_string(), "-0.07819010");

    let present = op.decode(200, br#"[{"buyer":false,"commission":"-0.07819010","commissionAsset":"USDT","id":698759,"maker":false,"orderId":25851813,"price":"7819.01","qty":"0.002","quoteQty":"15.63802","realizedPnl":"-0.91539999","side":"SELL","positionSide":"SHORT","symbol":"BTCUSDT","time":1569514978020,"marginAsset":"USDT"}]"#, &SerdeJson).unwrap();
    assert_eq!(
      present[0]
        .margin_asset()
        .as_ref()
        .map(|asset| asset.as_str()),
      Some("USDT")
    );
  }

  #[test]
  fn leverage_brackets_decode_filtered_object_and_unfiltered_list() {
    let object = br#"{"symbol":"ETHUSDT","brackets":[{"bracket":1,"initialLeverage":75,"notionalCap":10000,"notionalFloor":0,"maintMarginRatio":0.0065,"cum":0}]}"#;
    let list = br#"[{"symbol":"ETHUSDT","brackets":[{"bracket":1,"initialLeverage":75,"notionalCap":10000,"notionalFloor":0,"maintMarginRatio":0.0065,"cum":0}]}]"#;
    let filtered = GetLeverageBrackets::new().with_symbol(Symbol::from("ETHUSDT"));
    let unfiltered = GetLeverageBrackets::new();
    for brackets in [
      filtered.decode(200, object, &SerdeJson).unwrap(),
      unfiltered.decode(200, list, &SerdeJson).unwrap(),
    ] {
      assert_eq!(brackets.len(), 1);
      assert_eq!(brackets[0].symbol(), &Symbol::from("ETHUSDT"));
      assert_eq!(brackets[0].brackets()[0].bracket(), 1);
      assert_eq!(brackets[0].brackets()[0].initial_leverage(), 75);
      assert_eq!(
        brackets[0].brackets()[0].maint_margin_ratio().to_string(),
        "0.0065"
      );
    }
    assert!(unfiltered.decode(200, object, &SerdeJson).is_err());
  }

  fn two_batch_orders() -> PlaceBatchOrders {
    PlaceBatchOrders::new(vec![
      NewOrderRequest::new(Symbol::from("BTCUSDT"), OrderSide::Buy, OrderType::Limit)
        .with_new_client_order_id(ClientOrderId::from_static("batch-a")),
      NewOrderRequest::new(Symbol::from("BTCUSDT"), OrderSide::Sell, OrderType::Limit)
        .with_new_client_order_id(ClientOrderId::from_static("batch-b")),
    ])
  }

  #[test]
  fn batch_orders_decode_accepted_and_rejected_legs_in_order() {
    let op = two_batch_orders();
    let results = op.decode(
      200,
      br#"[{"orderId":424242,"symbol":"BTCUSDT","status":"NEW","clientOrderId":"batch-a","price":"95000.0","avgPrice":"0","origQty":"0.1","executedQty":"0","cumQuote":"0","timeInForce":"GTC","type":"LIMIT","reduceOnly":false,"side":"BUY","positionSide":"BOTH","stopPrice":"0","workingType":"CONTRACT_PRICE","priceProtect":false,"origType":"LIMIT","pegPriceType":"","stpMode":"","updateTime":1797007823100},{"code":-2022,"msg":"ReduceOnly Order is rejected."}]"#,
      &SerdeJson,
    ).unwrap();
    assert_eq!(results.results().len(), 2);
    assert!(
      matches!(&results.results()[0], BatchOrderResult::Accepted(order)
      if order.order_id() == OrderId::new(424_242) && order.client_order_id().as_str() == "batch-a")
    );
    assert!(
      matches!(&results.results()[1], BatchOrderResult::Rejected(error)
      if error.code() == ErrorCode::REDUCE_ONLY_REJECT)
    );
    assert_eq!(
      op.orders()[0].new_client_order_id().unwrap().as_str(),
      "batch-a"
    );
    assert_eq!(
      op.orders()[1].new_client_order_id().unwrap().as_str(),
      "batch-b"
    );
  }

  #[test]
  fn batch_orders_preserve_known_and_missing_results() {
    let body = br#"[{"code":-2022,"msg":"rejected"}]"#;
    let response = two_batch_orders().decode(200, body, &SerdeJson).unwrap();
    assert!(
      matches!(&response.results()[0], BatchOrderResult::Rejected(error) if error.code().get() == -2022)
    );
    assert!(
      matches!(&response.results()[1], BatchOrderResult::Unknown(unknown)
      if unknown.reason().is_missing() && unknown.request_client_order_id().unwrap().as_str() == "batch-b")
    );
    assert_eq!(response.raw_body(), body);
  }

  #[test]
  fn batch_orders_preserve_extra_results() {
    let body = br#"[{"code":-2022,"msg":"a"},{"code":-2022,"msg":"b"},{"code":-2022,"msg":"c"}]"#;
    let response = two_batch_orders().decode(200, body, &SerdeJson).unwrap();
    assert_eq!(response.results().len(), 2);
    assert!(
      matches!(&response.results()[0], BatchOrderResult::Rejected(error) if error.msg() == "a")
    );
    assert!(
      matches!(&response.results()[1], BatchOrderResult::Rejected(error) if error.msg() == "b")
    );
    assert!(
      matches!(&response.extra_results()[0], BatchOrderResult::Rejected(error) if error.msg() == "c")
    );
    assert_eq!(response.raw_body(), body);
  }

  #[test]
  fn futures_cancel_decodes_order_without_avg_price() {
    let op = CancelOrder::new(Symbol::from("BTCUSDT")).with_order_id(OrderId::new(283_194_212));
    let order = op.decode(
      200,
      br#"{"orderId":283194212,"symbol":"BTCUSDT","status":"CANCELED","clientOrderId":"cancel-01","price":"95000.0","origQty":"0.1","executedQty":"0","cumQuote":"0","timeInForce":"GTC","type":"LIMIT","reduceOnly":false,"closePosition":false,"side":"BUY","positionSide":"BOTH","stopPrice":"0","workingType":"CONTRACT_PRICE","priceProtect":false,"origType":"LIMIT","pegPriceType":"","stpMode":"","updateTime":1797007823100}"#,
      &SerdeJson,
    ).unwrap();
    assert_eq!(order.order_id(), OrderId::new(283_194_212));
  }

  #[test]
  fn cancel_all_accepts_string_and_numeric_success_codes() {
    let op = CancelAllOpenOrders::new(Symbol::from("BTCUSDT"));
    for body in [
      br#"{"code":"200","msg":"done"}"#.as_slice(),
      br#"{"code":200,"msg":"done"}"#,
    ] {
      assert_eq!(op.decode(200, body, &SerdeJson).unwrap().code().get(), 200);
    }
  }

  #[test]
  fn cancel_all_preserves_api_error_in_success_http_response() {
    let op = CancelAllOpenOrders::new(Symbol::from("BTCUSDT"));
    let result = op.decode(200, br#"{"code":-2022,"msg":"rejected"}"#, &SerdeJson);
    assert!(matches!(result, Err(DecodeError::Api(error)) if error.code().get() == -2022));
  }

  #[test]
  fn ws_flat_error_without_id_is_reported() {
    let mut session = WsSession::new(WsSessionConfig::new());
    session.on_connected(0, &SerdeJson).unwrap();
    assert_eq!(session.poll_event(), Some(WsEvent::Connected));
    session
      .on_text(r#"{"code":0,"msg":"Unknown property"}"#, 1, &SerdeJson)
      .unwrap();
    assert!(
      matches!(session.poll_event(), Some(WsEvent::ServerError { id: None, error })
      if error.code().get() == 0 && error.msg() == "Unknown property")
    );
  }

  #[test]
  fn ws_flat_error_clears_pending_subscription() {
    let mut session = WsSession::new(WsSessionConfig::new());
    session.on_connected(0, &SerdeJson).unwrap();
    assert_eq!(session.poll_event(), Some(WsEvent::Connected));
    let stream = WsStreamName::book_ticker(&Symbol::from("BTCUSDT"));
    assert_eq!(session.subscribe([stream], &SerdeJson).unwrap(), Some(1));
    session
      .on_text(
        r#"{"id":1,"code":2,"msg":"Invalid request"}"#,
        1,
        &SerdeJson,
      )
      .unwrap();
    assert!(
      matches!(session.poll_event(), Some(WsEvent::ServerError { id: Some(1), error })
      if error.code().get() == 2 && error.msg() == "Invalid request")
    );
    session
      .on_text(r#"{"id":1,"result":null}"#, 2, &SerdeJson)
      .unwrap();
    assert!(matches!(session.poll_event(), Some(WsEvent::ControlAck(_))));
    assert!(session.confirmed_subscriptions().is_empty());
  }

  #[test]
  fn ws_nested_errors_work_and_malformed_errors_are_rejected() {
    let mut session = WsSession::new(WsSessionConfig::new());
    session.on_connected(0, &SerdeJson).unwrap();
    assert_eq!(session.poll_event(), Some(WsEvent::Connected));
    session
      .on_text(
        r#"{"id":7,"error":{"code":-1000,"msg":"rejected"}}"#,
        1,
        &SerdeJson,
      )
      .unwrap();
    assert!(
      matches!(session.poll_event(), Some(WsEvent::ServerError { id: Some(7), error })
      if error.code().get() == -1000)
    );
    for bad in [r#"{"id":1,"code":2}"#, r#"{"code":2,"msg":17}"#, "not-json"] {
      assert!(session.on_text(bad, 2, &SerdeJson).is_err());
    }
  }

  fn cross_symbol_depth_update() -> (L2BookState, WsDepthUpdate) {
    let snapshot: OrderBook = SerdeJson
      .decode_slice(br#"{"lastUpdateId":100,"bids":[["100","2"]],"asks":[]}"#)
      .unwrap();
    let delta: WsDepthUpdate = SerdeJson
      .decode_slice(br#"{"E":1,"s":"ETHUSDT","U":101,"u":101,"pu":100,"b":[["100","0"]],"a":[]}"#)
      .unwrap();
    let mut book = L2BookState::new(Symbol::from("BTCUSDT"));
    book.apply_snapshot(&snapshot);
    (book, delta)
  }

  #[test]
  fn futures_book_rejects_delta_for_another_symbol() {
    let (mut book, delta) = cross_symbol_depth_update();
    let before = book.clone();
    assert_ne!(book.apply_futures_delta(&delta), DepthApplyOutcome::Applied);
    assert_eq!(book, before);
  }

  #[test]
  fn spot_book_rejects_delta_for_another_symbol() {
    let (mut book, delta) = cross_symbol_depth_update();
    let before = book.clone();
    assert_ne!(book.apply_spot_delta(&delta), DepthApplyOutcome::Applied);
    assert_eq!(book, before);
  }

  #[test]
  fn book_rejects_snapshot_for_another_symbol() {
    let (mut book, _) = cross_symbol_depth_update();
    let before = book.clone();
    let snapshot: OrderBook = SerdeJson
      .decode_slice(br#"{"symbol":"ETHUSDT","lastUpdateId":200,"bids":[["150","9"]],"asks":[]}"#)
      .unwrap();
    book.apply_snapshot(&snapshot);
    assert_eq!(book, before);
  }

  #[test]
  fn mmp_empty_responses_reject_errors_and_unexpected_fields() {
    fn check<O: HttpOperation<Response = Empty>>(op: &O) {
      for body in [b"".as_slice(), b"null", b"{}", b"{  }"] {
        assert_eq!(op.decode(200, body, &SerdeJson).unwrap(), Empty);
      }
      let error = op.decode(200, br#"{"code":-2022,"msg":"rejected"}"#, &SerdeJson);
      assert!(matches!(error, Err(DecodeError::Api(response)) if response.code().get() == -2022));
      assert!(op.decode(200, br#"{"oops":true}"#, &SerdeJson).is_err());
      assert!(op.decode(200, b"[]", &SerdeJson).is_err());
    }
    check(&SetMmpConfig::new(MmpConfig::new(
      Symbol::from("BTCUSDT"),
      5_000,
      10_000,
    )));
    check(&ResetMmp::new(Symbol::from("BTCUSDT")));
  }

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
    assert_eq!(batch_resp.results().len(), 1);
    assert!(matches!(
      &batch_resp.results()[0],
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
      GuardedCancelOrderRequest::new(Symbol::from("BTCUSDT"), NonceUs::new(100))
        .with_order_id(OrderId::new(77)),
    )
    .encode(&codec)
    .unwrap();
    assert!(!guarded.idempotent());
    assert_eq!(
      guarded.path_and_query(),
      "/fapi/v3/guardedCancelOrder?symbol=BTCUSDT&nonce=100&orderId=77"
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
      HttpMethod::Post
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

  fn transfer_authorization() -> TransferAuthorization {
    TransferAuthorization::new(
      EvmAddress::from("0xcccccccccccccccccccccccccccccccccccccccc"),
      NonceUs::new(100),
      crate::SignatureHex::parse(&std::format!("0x{}", "a".repeat(130))).unwrap(),
    )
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
      "/fapi/v3/builder/approvedUserList?page=1&limit=50"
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
      SubmitBatchTransfer::new(
        BatchTransferRequest::new(
          ClientTranId::try_new_batch("batch_id_0123456789012345").unwrap(),
          ThinVec::new(),
        ),
        transfer_authorization()
      )
      .encode(&codec),
      Err(EncodeError::InvalidBatchSize { actual: 0, max: 10 })
    ));
    let batch_tx = SubmitBatchTransfer::new(
      BatchTransferRequest::new(
        ClientTranId::try_new_batch("batch_id_0123456789012345").unwrap(),
        ThinVec::from(vec![BatchTransferItem::new(
          user,
          Asset::from("USDT"),
          Decimal::TEN,
        )]),
      ),
      transfer_authorization(),
    )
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
        br#"{"E":1,"s":"BTCUSDT","U":98,"u":100,"pu":97,"b":[["95000.0","9.0"]],"a":[]}"#,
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
        br#"{"E":2,"s":"BTCUSDT","U":101,"u":105,"pu":100,"b":[["95000.0","0"],["95000.5","4.0"]],"a":[]}"#,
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
        br#"{"E":3,"s":"BTCUSDT","U":106,"u":108,"pu":105,"b":[],"a":[["95001.0","1.0"]]}"#,
      )
      .unwrap();
    assert_eq!(book.apply_futures_delta(&d2), DepthApplyOutcome::Applied);
    assert_eq!(book.last_update_id(), Some(UpdateId::new(108)));

    // Broken chain (pu == 107 != 108) resets book.
    let gap: WsDepthUpdate = codec
      .decode_slice(br#"{"E":4,"s":"BTCUSDT","U":109,"u":110,"pu":107,"b":[],"a":[]}"#)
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
      .decode_slice(br#"{"E":5,"s":"BTCUSDT","U":100,"u":102,"b":[["95000.0","2.5"]],"a":[]}"#)
      .unwrap();
    assert_eq!(book.apply_spot_delta(&spot1), DepthApplyOutcome::Applied);
    let spot_gap: WsDepthUpdate = codec
      .decode_slice(br#"{"E":6,"s":"BTCUSDT","U":105,"u":106,"b":[],"a":[]}"#)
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
    assert_eq!(
      session.desired_subscriptions(),
      core::slice::from_ref(&stream)
    );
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
    assert_eq!(
      session.confirmed_subscriptions(),
      core::slice::from_ref(&stream)
    );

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

  #[test]
  fn futures_all_operations_encode_decode_and_validation() {
    use astercurl_types::{
      AggTradeId, ChaseOffsetType, IncomeType, NewOrderRespType, NonceWindow, PegPriceType,
      PositionSide, StpMode, StrategyType, TradeId, Utf8Bytes, WorkingType,
      rest::futures::{
        StrategyId, StrategyOrderRequest, StrategySecurityType, StrategySubOrder,
        UpdateChaseRequest,
      },
    };

    use crate::http::futures::{
      CloseListenKey, GetAggTrades, GetAllAssetLogos, GetAllOrders, GetAllPremiumIndexes,
      GetAllPriceTickers, GetAllTickers24hr, GetMarkPriceKlines, GetPriceTicker,
      GetRemainingNotional, GetTrades, GetUserTrades, PlaceStrategyOrder, UpdateChaseOrder,
    };

    let codec = SerdeJson;
    let sym = Symbol::from("BTCUSDT");
    let builder = EvmAddress::try_new("0x2222222222222222222222222222222222222222").unwrap();
    let ts1 = TimestampMs::new(1_797_007_800_000);
    let ts2 = TimestampMs::new(1_797_007_900_000);
    let win = NonceWindow::try_new(5_000).unwrap();

    let order_json = br#"{"orderId":424242,"symbol":"BTCUSDT","status":"NEW","clientOrderId":"cli-01","price":"95000.0","avgPrice":"0","origQty":"0.1","executedQty":"0","cumQuote":"0","timeInForce":"GTC","type":"LIMIT","reduceOnly":false,"closePosition":false,"side":"BUY","positionSide":"BOTH","stopPrice":"0","workingType":"CONTRACT_PRICE","priceProtect":false,"origType":"LIMIT","pegPriceType":"","stpMode":"","updateTime":1797007823100}"#;

    // Public market data ops: weight tiers, optional params, and decode paths.
    let ex_info = GetExchangeInfo
      .decode(
        200,
        br#"{"timezone":"UTC","serverTime":1,"rateLimits":[],"exchangeFilters":[],"assets":[],"symbols":[]}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(ex_info.timezone(), "UTC");

    assert_eq!(
      GetDepth::new(sym.clone()).encode(&codec).unwrap().weight(),
      10
    );
    assert_eq!(
      GetDepth::new(sym.clone())
        .with_limit(100)
        .encode(&codec)
        .unwrap()
        .weight(),
      5
    );
    let depth_op = GetDepth::new(sym.clone()).with_limit(500);
    assert_eq!(depth_op.encode(&codec).unwrap().weight(), 10);
    assert_eq!(
      depth_op
        .decode(200, br#"{"lastUpdateId":1,"bids":[],"asks":[]}"#, &codec)
        .unwrap()
        .last_update_id(),
      UpdateId::new(1)
    );

    let trades_op = GetTrades::new(sym.clone()).with_limit(50);
    assert_eq!(
      trades_op.encode(&codec).unwrap().path_and_query(),
      "/fapi/v3/trades?symbol=BTCUSDT&limit=50"
    );
    assert!(trades_op.decode(200, b"[]", &codec).unwrap().is_empty());

    let agg_op = GetAggTrades::new(sym.clone())
      .with_from_id(AggTradeId::new(10))
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_limit(100);
    let agg_req = agg_op.encode(&codec).unwrap();
    assert!(agg_req.path_and_query().contains("fromId=10"));
    assert!(agg_req.path_and_query().contains("startTime=1797007800000"));
    assert!(agg_req.path_and_query().contains("endTime=1797007900000"));
    assert!(agg_req.path_and_query().contains("limit=100"));
    assert!(agg_op.decode(200, b"[]", &codec).unwrap().is_empty());

    assert_eq!(
      GetKlines::new(sym.clone(), KlineInterval::M1)
        .with_limit(50)
        .encode(&codec)
        .unwrap()
        .weight(),
      1
    );
    assert_eq!(
      GetKlines::new(sym.clone(), KlineInterval::M1)
        .with_limit(500)
        .encode(&codec)
        .unwrap()
        .weight(),
      5
    );
    let klines_op = GetKlines::new(sym.clone(), KlineInterval::M5)
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_limit(1_500);
    let klines_req = klines_op.encode(&codec).unwrap();
    assert_eq!(klines_req.weight(), 10);
    assert!(klines_req.path_and_query().contains("startTime="));
    assert!(klines_req.path_and_query().contains("endTime="));
    assert!(klines_op.decode(200, b"[]", &codec).unwrap().is_empty());

    let idx_klines = GetIndexPriceKlines::new(sym.clone(), KlineInterval::H1)
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_limit(100);
    assert!(
      idx_klines
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("limit=100")
    );
    assert!(idx_klines.decode(200, b"[]", &codec).unwrap().is_empty());

    let mark_klines = GetMarkPriceKlines::new(sym.clone(), KlineInterval::H4)
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_limit(100);
    assert!(
      mark_klines
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .starts_with("/fapi/v3/markPriceKlines?symbol=BTCUSDT")
    );
    assert!(mark_klines.decode(200, b"[]", &codec).unwrap().is_empty());

    let prem = GetPremiumIndex::new(sym.clone())
      .decode(
        200,
        br#"{"symbol":"BTCUSDT","markPrice":"1","indexPrice":"1","estimatedSettlePrice":"1","lastFundingRate":"0","interestRate":"0","nextFundingTime":1,"time":1}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(prem.symbol(), &sym);
    assert_eq!(
      GetAllPremiumIndexes
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/fapi/v3/premiumIndex"
    );
    assert!(
      GetAllPremiumIndexes
        .decode(200, b"[]", &codec)
        .unwrap()
        .is_empty()
    );

    let fr_op = GetFundingRate::new()
      .with_symbol(sym.clone())
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_limit(50);
    let fr_req = fr_op.encode(&codec).unwrap();
    assert!(fr_req.path_and_query().contains("startTime="));
    assert!(fr_req.path_and_query().contains("endTime="));
    assert!(fr_op.decode(200, b"[]", &codec).unwrap().is_empty());
    assert!(
      GetFundingInfo
        .decode(200, b"[]", &codec)
        .unwrap()
        .is_empty()
    );

    let t24 = GetTicker24hr::new(sym.clone())
      .decode(
        200,
        br#"{"symbol":"BTCUSDT","priceChange":"1","priceChangePercent":"1","weightedAvgPrice":"1","lastPrice":"1","lastQty":"1","openPrice":"1","highPrice":"1","lowPrice":"1","volume":"1","quoteVolume":"1","openTime":1,"closeTime":2,"firstId":1,"lastId":2,"count":2}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(t24.count(), 2);
    assert_eq!(GetAllTickers24hr.encode(&codec).unwrap().weight(), 40);
    assert!(
      GetAllTickers24hr
        .decode(200, b"[]", &codec)
        .unwrap()
        .is_empty()
    );

    let pt_op = GetPriceTicker::new(sym.clone());
    assert_eq!(
      pt_op.encode(&codec).unwrap().path_and_query(),
      "/fapi/v3/ticker/price?symbol=BTCUSDT"
    );
    assert_eq!(
      pt_op
        .decode(200, br#"{"symbol":"BTCUSDT","price":"1","time":1}"#, &codec)
        .unwrap()
        .symbol(),
      &sym
    );
    assert_eq!(GetAllPriceTickers.encode(&codec).unwrap().weight(), 2);
    assert!(
      GetAllPriceTickers
        .decode(200, b"[]", &codec)
        .unwrap()
        .is_empty()
    );

    assert_eq!(
      GetBookTicker::new(sym.clone())
        .decode(
          200,
          br#"{"symbol":"BTCUSDT","bidPrice":"1","bidQty":"1","askPrice":"2","askQty":"1"}"#,
          &codec,
        )
        .unwrap()
        .symbol(),
      &sym
    );
    assert!(
      GetAllBookTickers
        .decode(200, b"[]", &codec)
        .unwrap()
        .is_empty()
    );

    let idx_ref = crate::http::futures::GetIndexReferences::new(sym.clone());
    assert_eq!(
      idx_ref.encode(&codec).unwrap().path_and_query(),
      "/fapi/v3/indexreferences?symbol=BTCUSDT"
    );
    assert_eq!(
      idx_ref
        .decode(
          200,
          br#"{"symbol":"BTCUSDT","time":1,"constituents":[]}"#,
          &codec
        )
        .unwrap()
        .symbol(),
      &sym
    );

    assert!(
      GetRemainingNotional::new(sym.clone(), 0)
        .encode(&codec)
        .is_err()
    );
    let rem_op = GetRemainingNotional::new(sym.clone(), 20);
    let rem_req = rem_op.encode(&codec).unwrap();
    assert_eq!(
      rem_req.path_and_query(),
      "/fapi/v3/remainingOpenableNotionalValue?symbol=BTCUSDT&leverage=20"
    );
    assert_eq!(rem_req.weight(), 50);
    let rem_resp = rem_op
      .decode(200, br#"{"remainingOpenableNotionalValue":"10"}"#, &codec)
      .unwrap();
    assert_eq!(rem_resp.symbol(), None);
    assert_eq!(rem_resp.remaining_openable_notional_value(), Decimal::TEN);

    assert_eq!(
      GetAllAssetLogos.encode(&codec).unwrap().path_and_query(),
      "/fapi/v3/common/asset/all-asset-logo"
    );
    assert!(
      GetAllAssetLogos
        .decode(200, b"[]", &codec)
        .unwrap()
        .is_empty()
    );

    // PlaceOrder with every optional parameter + decode.
    let full_order = NewOrderRequest::new(sym.clone(), OrderSide::Buy, OrderType::Limit)
      .with_position_side(PositionSide::Long)
      .with_time_in_force(TimeInForce::Gtc)
      .with_quantity(Decimal::ONE)
      .with_reduce_only(false)
      .with_price(Decimal::TEN)
      .with_new_client_order_id(ClientOrderId::try_new("full-01").unwrap())
      .with_stop_price(Decimal::from(9_u32))
      .with_close_position(false)
      .with_activation_price(Decimal::from(11_u32))
      .with_callback_rate(Decimal::from_str("0.5").unwrap())
      .with_working_type(WorkingType::MarkPrice)
      .with_price_protect(true)
      .with_new_order_resp_type(NewOrderRespType::Result)
      .with_peg_price_type(PegPriceType::Queue1)
      .with_stp_mode(StpMode::ExpireBoth)
      .with_builder(builder.clone())
      .with_fee_rate(Decimal::from_str("0.0005").unwrap())
      .with_nonce_window(win);
    let place_op = PlaceOrder::new(full_order.clone());
    let place_req = place_op.encode(&codec).unwrap();
    let place_body = core::str::from_utf8(place_req.body().as_bytes()).unwrap();
    for key in [
      "positionSide=LONG",
      "reduceOnly=false",
      "stopPrice=9",
      "closePosition=false",
      "activationPrice=11",
      "callbackRate=0.5",
      "workingType=MARK_PRICE",
      "priceProtect=TRUE",
      "newOrderRespType=RESULT",
      "pegPriceType=QUEUE_1",
      "stpMode=EXPIRE_BOTH",
      "builder=0x2222",
      "feeRate=0.0005",
      "nonceWindow=5000",
    ] {
      assert!(place_body.contains(key), "missing {key} in {place_body}");
    }
    assert_eq!(
      place_op.decode(200, order_json, &codec).unwrap().order_id(),
      OrderId::new(424_242)
    );

    // ModifyOrder / QueryOrder / CancelOrder / GuardedCancelOrder / GetOpenOrders / GetAllOrders.
    let mod_op = ModifyOrder::new(
      ModifyOrderRequest::new(sym.clone(), OrderSide::Buy, Decimal::ONE, Decimal::TEN)
        .with_order_id(OrderId::new(1))
        .with_orig_client_order_id(ClientOrderId::from_static("cli-01"))
        .with_nonce_window(win),
    );
    let mod_req = mod_op.encode(&codec).unwrap();
    assert_eq!(mod_req.method(), HttpMethod::Put);
    assert!(
      core::str::from_utf8(mod_req.body().as_bytes())
        .unwrap()
        .contains("nonceWindow=5000")
    );
    assert_eq!(
      mod_op.decode(200, order_json, &codec).unwrap().order_id(),
      OrderId::new(424_242)
    );

    let query_op = QueryOrder::new(sym.clone())
      .with_order_id(OrderId::new(1))
      .with_orig_client_order_id(ClientOrderId::from_static("cli-01"));
    assert!(
      query_op
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("origClientOrderId=cli-01")
    );
    assert_eq!(
      query_op.decode(200, order_json, &codec).unwrap().order_id(),
      OrderId::new(424_242)
    );

    let cancel_op = CancelOrder::new(sym.clone())
      .with_order_id(OrderId::new(1))
      .with_orig_client_order_id(ClientOrderId::from_static("cli-01"));
    assert!(
      cancel_op
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("origClientOrderId=cli-01")
    );
    assert_eq!(
      cancel_op
        .decode(200, order_json, &codec)
        .unwrap()
        .order_id(),
      OrderId::new(424_242)
    );

    assert!(
      GuardedCancelOrder::new(GuardedCancelOrderRequest::new(
        sym.clone(),
        NonceUs::new(100)
      ))
      .encode(&codec)
      .is_err()
    );
    let gc_op = GuardedCancelOrder::new(
      GuardedCancelOrderRequest::new(sym.clone(), NonceUs::new(100))
        .with_order_id(OrderId::new(1))
        .with_orig_client_order_id(ClientOrderId::from_static("cli-01"))
        .with_nonce_window(win),
    );
    let gc_req = gc_op.encode(&codec).unwrap();
    assert!(gc_req.path_and_query().contains("nonce=100"));
    assert!(gc_req.path_and_query().contains("origClientOrderId=cli-01"));
    assert!(gc_req.path_and_query().contains("nonceWindow=5000"));
    assert_eq!(
      gc_op.decode(200, order_json, &codec).unwrap().order_id(),
      OrderId::new(424_242)
    );

    assert!(
      GetOpenOrders::new()
        .decode(200, b"[]", &codec)
        .unwrap()
        .is_empty()
    );

    let all_orders = GetAllOrders::new(sym.clone())
      .with_order_id(OrderId::new(1))
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_limit(50);
    assert!(
      all_orders
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("limit=50")
    );
    assert!(all_orders.decode(200, b"[]", &codec).unwrap().is_empty());

    // PlaceChaseOrder / UpdateChaseOrder / PlaceStrategyOrder.
    let bad_chase_cid = ChaseOrderRequest::new(
      sym.clone(),
      OrderSide::Buy,
      Decimal::ONE,
      ChaseQuantityUnit::Base,
    )
    .with_client_strategy_id(Utf8Bytes::from_static("bad space"));
    assert!(matches!(
      PlaceChaseOrder::new(bad_chase_cid).encode(&codec),
      Err(EncodeError::InvalidParameter(_))
    ));
    let bad_chase_fee = ChaseOrderRequest::new(
      sym.clone(),
      OrderSide::Buy,
      Decimal::ONE,
      ChaseQuantityUnit::Base,
    )
    .with_fee_rate(Decimal::from_str("0.01").unwrap());
    assert!(matches!(
      PlaceChaseOrder::new(bad_chase_fee).encode(&codec),
      Err(EncodeError::InvalidBuilderFee(_))
    ));
    let chase_request = ChaseOrderRequest::new(
      sym.clone(),
      OrderSide::Buy,
      Decimal::ONE,
      ChaseQuantityUnit::Quote,
    )
    .with_position_side(PositionSide::Long)
    .with_reduce_only(true)
    .with_chase_offset(Decimal::from_str("0.5").unwrap())
    .with_max_chase_offset(Decimal::from_str("0.02").unwrap())
    .with_max_chase_offset_type(ChaseOffsetType::Percentage)
    .with_client_strategy_id(Utf8Bytes::from_static("chase-1"))
    .with_nonce_window(win);
    assert!(
      PlaceChaseOrder::new(chase_request.clone().with_stp_mode(StpMode::ExpireMaker))
        .encode(&codec)
        .is_err()
    );
    assert!(
      PlaceChaseOrder::new(
        chase_request
          .clone()
          .with_builder(builder.clone())
          .with_fee_rate(Decimal::from_str("0.0005").unwrap())
      )
      .encode(&codec)
      .is_err()
    );
    let chase_op = PlaceChaseOrder::new(chase_request);
    let chase_req = chase_op.encode(&codec).unwrap();
    assert!(
      core::str::from_utf8(chase_req.body().as_bytes())
        .unwrap()
        .contains("maxChaseOffsetType=PERCENTAGE")
    );
    assert_eq!(
      chase_op.decode(200, br#"{"strategyId":12345,"clientStrategyId":"chase-1","symbol":"BTCUSDT","side":"BUY","positionSide":"LONG","quantity":"1","quantityUnit":"QUOTE","reduceOnly":true,"chaseOffset":"0.5","chaseOffsetType":"ABSOLUTE","maxChaseOffset":"0.02","maxChaseOffsetType":"PERCENTAGE","timeInForce":"GTX","strategyStatus":"NEW","bookTime":1747728000000,"updateTime":1747728000000}"#, &codec).unwrap().strategy_id(),
      StrategyId::new(12_345)
    );

    assert!(
      UpdateChaseOrder::new(UpdateChaseRequest::new(sym.clone()))
        .encode(&codec)
        .is_err()
    );
    let upd_chase_request = UpdateChaseRequest::new(sym.clone())
      .with_strategy_id(StrategyId::new(12_345))
      .with_client_strategy_id(Utf8Bytes::from_static("chase-1"))
      .with_quantity(Decimal::TEN)
      .with_quantity_unit(ChaseQuantityUnit::Quote)
      .with_chase_offset(Decimal::ONE)
      .with_max_chase_offset(Decimal::from(5_u32))
      .with_nonce_window(win);
    assert!(
      UpdateChaseOrder::new(
        upd_chase_request
          .clone()
          .with_max_chase_offset_type(ChaseOffsetType::Absolute)
      )
      .encode(&codec)
      .is_err()
    );
    let upd_chase_op = UpdateChaseOrder::new(upd_chase_request);
    let upd_chase_req = upd_chase_op.encode(&codec).unwrap();
    assert_eq!(upd_chase_req.path_and_query(), "/fapi/v3/updateChase");
    assert_eq!(
      upd_chase_op
        .decode(200, br#"{"strategyId":12345,"clientStrategyId":"chase-1","strategyType":"CHASE","strategyStatus":"WORKING","updateStatus":"SUCCESS","updateTime":1747728060000,"failureCode":0,"quantity":"10","executedQty":"0.050"}"#, &codec)
        .unwrap()
        .strategy_id(),
      StrategyId::new(12_345)
    );

    assert!(
      PlaceStrategyOrder::new(StrategyOrderRequest::new(StrategyType::Oto, ThinVec::new(),))
        .encode(&codec)
        .is_err()
    );
    let leg = |id: &'static str| {
      StrategySubOrder::new(
        Utf8Bytes::from_static(id),
        StrategySecurityType::UsdtFutures,
        sym.clone(),
        OrderSide::Buy,
        OrderType::Market,
      )
      .with_quantity(Decimal::ONE)
    };
    assert!(matches!(
      PlaceStrategyOrder::new(StrategyOrderRequest::new(
        StrategyType::Oto,
        ThinVec::from(vec![
          leg("1").with_client_order_id(ClientOrderId::from("bad space")),
          leg("2"),
        ]),
      ))
      .encode(&codec),
      Err(EncodeError::InvalidClientOrderId(_))
    ));
    assert!(matches!(
      PlaceStrategyOrder::new(
        StrategyOrderRequest::new(StrategyType::Oto, ThinVec::from(vec![leg("1"), leg("2")]),)
          .with_fee_rate(Decimal::from_str("0.01").unwrap()),
      )
      .encode(&codec),
      Err(EncodeError::InvalidBuilderFee(_))
    ));
    let strat_op = PlaceStrategyOrder::new(
      StrategyOrderRequest::new(
        StrategyType::Otoco,
        ThinVec::from(vec![leg("1"), leg("2"), leg("3")]),
      )
      .with_builder(builder)
      .with_fee_rate(Decimal::from_str("0.0005").unwrap())
      .with_nonce_window(win),
    );
    assert_eq!(
      strat_op.encode(&codec).unwrap().path_and_query(),
      "/fapi/v3/placeStrategyOrder"
    );
    assert_eq!(
      strat_op.decode(200, br#"{"strategyId":123456789,"clientStrategyId":"myStrategy1","strategyType":"OTOCO","strategyStatus":"WORKING","updateTime":1699900000000,"failureCode":0,"failureReason":""}"#, &codec).unwrap().strategy_id(),
      StrategyId::new(123_456_789)
    );

    // Account / trades / income / brackets / commission / MMP / transfer / listenKey.
    assert!(GetBalance.decode(200, b"[]", &codec).unwrap().is_empty());
    let acct_json = br#"{"feeTier":0,"canTrade":true,"canDeposit":true,"canWithdraw":true,"updateTime":1,"multiAssetsMargin":true,"totalInitialMargin":"0","totalMaintMargin":"0","totalWalletBalance":"0","totalUnrealizedProfit":"0","totalMarginBalance":"0","totalPositionInitialMargin":"0","totalOpenOrderInitialMargin":"0","totalCrossWalletBalance":"0","totalCrossUnPnl":"0","availableBalance":"0","maxWithdrawAmount":"0","assets":[],"positions":[]}"#;
    assert!(
      GetAccountInfo
        .decode(200, acct_json, &codec)
        .unwrap()
        .can_trade()
    );

    let pr_op = GetPositionRisk::new().with_symbol(sym.clone());
    assert!(
      pr_op
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("symbol=BTCUSDT")
    );
    assert!(pr_op.decode(200, b"[]", &codec).unwrap().is_empty());

    let ut_op = GetUserTrades::new(sym.clone())
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_from_id(TradeId::new(5))
      .with_limit(50);
    assert!(
      ut_op
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("fromId=5")
    );
    assert!(ut_op.decode(200, b"[]", &codec).unwrap().is_empty());

    let inc_op = GetIncome::new()
      .with_symbol(sym.clone())
      .with_income_type(IncomeType::FundingFee)
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_limit(20);
    assert!(
      inc_op
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("incomeType=FUNDING_FEE")
    );
    assert!(inc_op.decode(200, b"[]", &codec).unwrap().is_empty());

    let inc_page_op = GetIncomePage::new()
      .with_symbol(sym.clone())
      .with_income_type(IncomeType::BuilderFee)
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_page(1)
      .with_limit(20);
    assert!(
      inc_page_op
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("incomeType=BUILDER_FEE")
    );
    assert_eq!(
      inc_page_op
        .decode(
          200,
          br#"{"total":0,"page":1,"limit":20,"hasMore":false,"rows":[]}"#,
          &codec,
        )
        .unwrap()
        .total(),
      0
    );

    let lb_op = GetLeverageBrackets::new().with_symbol(sym.clone());
    assert!(
      lb_op
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("symbol=BTCUSDT")
    );
    assert!(lb_op.decode(200, b"[]", &codec).unwrap().is_empty());

    assert_eq!(
      GetCommissionRate::new(sym.clone())
        .decode(
          200,
          br#"{"symbol":"BTCUSDT","makerCommissionRate":"0.0001","takerCommissionRate":"0.00035"}"#,
          &codec,
        )
        .unwrap()
        .symbol(),
      &sym
    );

    let set_mmp = SetMmpConfig::new(
      MmpConfig::new(sym.clone(), 5_000, 10_000)
        .with_qty_limit(Decimal::TEN)
        .with_value_limit(Decimal::from(100_u32))
        .with_delta_limit(Decimal::ONE),
    );
    let set_mmp_req = set_mmp.encode(&codec).unwrap();
    let mmp_body = core::str::from_utf8(set_mmp_req.body().as_bytes()).unwrap();
    assert!(mmp_body.contains("qtyLimit=10"));
    assert!(mmp_body.contains("valueLimit=100"));
    assert!(mmp_body.contains("deltaLimit=1"));
    assert_eq!(set_mmp.decode(200, b"{}", &codec).unwrap(), Empty);
    assert_eq!(
      GetMmpConfig::new(sym.clone())
        .decode(
          200,
          br#"{"symbol":"BTCUSDT","windowTimeInMilliseconds":5000,"frozenTimeInMilliseconds":10000}"#,
          &codec,
        )
        .unwrap()
        .window_time_in_milliseconds(),
      5_000
    );
    assert_eq!(
      ResetMmp::new(sym).decode(200, b"{}", &codec).unwrap(),
      Empty
    );

    assert!(matches!(
      WalletTransfer::new(WalletTransferRequest::new(
        Decimal::TEN,
        Asset::from("USDT"),
        ClientTranId::from(""),
        WalletTransferKind::FutureSpot,
      ))
      .encode(&codec),
      Err(EncodeError::InvalidClientTranId(_))
    ));
    let wt_op = WalletTransfer::new(WalletTransferRequest::new(
      Decimal::TEN,
      Asset::from("USDT"),
      ClientTranId::try_new_wallet("tx-2").unwrap(),
      WalletTransferKind::SpotFuture,
    ));
    assert_eq!(
      wt_op
        .decode(200, br#"{"tranId":999,"status":"SUCCESS"}"#, &codec)
        .unwrap()
        .tran_id(),
      "999"
    );

    assert_eq!(
      CreateListenKey
        .decode(200, br#"{"listenKey":"lk_1"}"#, &codec)
        .unwrap()
        .listen_key()
        .as_str(),
      "lk_1"
    );
    assert_eq!(
      KeepaliveListenKey.decode(200, b"{}", &codec).unwrap(),
      Empty
    );
    assert_eq!(
      CloseListenKey.encode(&codec).unwrap().method(),
      HttpMethod::Delete
    );
    assert_eq!(CloseListenKey.decode(200, b"{}", &codec).unwrap(), Empty);
  }

  #[test]
  fn builder_spot_and_chain_all_operations_encode_and_decode() {
    use astercurl_types::{
      AggTradeId, NewOrderRespType, NonceWindow, StpMode, TradeId, Utf8Bytes,
      rest::chain::ChainTransferRequest,
    };

    use crate::http::{
      builder::{RegisterAndApproveAgent, UpdateBuilder},
      chain::{GetClaimableRewards, SubmitChainTransfer},
      spot::{
        CloseSpotListenKey, GetAllSpotBookTickers, GetAllSpotPriceTickers, GetSpotAggTrades,
        GetSpotBookTicker, GetSpotOpenOrders, GetSpotPriceTicker, GetSpotServerTime, GetSpotTrades,
        GetSpotUserTrades, KeepaliveSpotListenKey,
      },
    };

    let codec = SerdeJson;
    let user = WalletAddress::try_new("0x1111111111111111111111111111111111111111").unwrap();
    let agent = EvmAddress::try_new("0x2222222222222222222222222222222222222222").unwrap();
    let sym = Symbol::from("ASTERUSDT");
    let ts1 = TimestampMs::new(1_797_007_800_000);
    let ts2 = TimestampMs::new(1_797_007_900_000);
    let win = NonceWindow::try_new(5_000).unwrap();

    // Builder ops.
    let approve_agent_req = ApproveAgentRequest::new(
      AsterChainNetwork::Mainnet,
      user.clone(),
      Utf8Bytes::from_static("bot"),
      agent.clone(),
      TimestampMs::new(1_900_000_000_000),
      true,
      true,
      true,
      NonceUs::new(1),
      ChainId::new(56),
    )
    .with_ip_whitelist(Utf8Bytes::from_static("1.2.3.4"))
    .with_signature(Utf8Bytes::from_static("0xsig"));
    let approve_op = ApproveAgent::new(approve_agent_req.clone());
    assert!(
      core::str::from_utf8(approve_op.encode(&codec).unwrap().body().as_bytes())
        .unwrap()
        .contains("signature=0xsig")
    );
    assert_eq!(approve_op.decode(200, b"{}", &codec).unwrap(), Empty);

    let reg_op = RegisterAndApproveAgent::new(approve_agent_req);
    assert_eq!(
      reg_op.encode(&codec).unwrap().path_and_query(),
      "/fapi/v3/registerAndApproveAgent"
    );
    assert_eq!(reg_op.decode(200, b"{}", &codec).unwrap(), Empty);
    assert!(GetAgents.decode(200, b"[]", &codec).unwrap().is_empty());

    let ok_builder = ApproveBuilderRequest::new(
      AsterChainNetwork::Mainnet,
      user.clone(),
      agent.clone(),
      Decimal::from_str("0.001").unwrap(),
      Utf8Bytes::from_static("builder"),
      NonceUs::new(2),
      ChainId::new(56),
    )
    .with_signature(Utf8Bytes::from_static("0xbsig"));
    let ab_op = ApproveBuilder::new(ok_builder.clone());
    assert!(
      core::str::from_utf8(ab_op.encode(&codec).unwrap().body().as_bytes())
        .unwrap()
        .contains("signature=0xbsig")
    );
    assert_eq!(ab_op.decode(200, b"{}", &codec).unwrap(), Empty);

    let ub_op = UpdateBuilder::new(ok_builder);
    assert_eq!(
      ub_op.encode(&codec).unwrap().path_and_query(),
      "/fapi/v3/updateBuilder"
    );
    assert_eq!(ub_op.decode(200, b"{}", &codec).unwrap(), Empty);

    let empty_page = br#"{"total":0,"currentPage":1,"totalPages":0,"pageSize":50,"hasMore":false}"#;
    assert_eq!(
      GetApprovedBuilderUsers::new()
        .decode(200, empty_page, &codec)
        .unwrap()
        .total(),
      0
    );
    let bcomm = GetBuilderCommissions::new()
      .with_symbol(sym.clone())
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_page(1)
      .with_page_size(50);
    assert!(
      bcomm
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("limit=50")
    );
    assert_eq!(bcomm.decode(200, empty_page, &codec).unwrap().total(), 0);

    let btrades = GetBuilderUserTrades::new()
      .with_symbol(sym.clone())
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_page(1)
      .with_page_size(50);
    assert!(
      btrades
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("limit=50")
    );
    assert_eq!(btrades.decode(200, empty_page, &codec).unwrap().total(), 0);

    // Spot ops.
    assert_eq!(SpotPing.decode(200, b"{}", &codec).unwrap(), Empty);
    assert_eq!(
      GetSpotServerTime.encode(&codec).unwrap().path_and_query(),
      "/api/v3/time"
    );
    assert_eq!(
      GetSpotServerTime
        .decode(200, br#"{"serverTime":1}"#, &codec)
        .unwrap()
        .server_time(),
      TimestampMs::new(1)
    );
    let spot_ex = GetSpotExchangeInfo::new().with_symbol(sym.clone());
    assert!(
      spot_ex
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("symbol=ASTERUSDT")
    );
    assert_eq!(
      spot_ex
        .decode(
          200,
          br#"{"timezone":"UTC","serverTime":1,"rateLimits":[],"exchangeFilters":[],"symbols":[]}"#,
          &codec,
        )
        .unwrap()
        .timezone(),
      "UTC"
    );

    assert_eq!(
      GetSpotDepth::new(sym.clone())
        .with_limit(200)
        .encode(&codec)
        .unwrap()
        .weight(),
      5
    );
    assert_eq!(
      GetSpotDepth::new(sym.clone())
        .with_limit(1_000)
        .encode(&codec)
        .unwrap()
        .weight(),
      10
    );
    assert_eq!(
      GetSpotDepth::new(sym.clone())
        .with_limit(5_000)
        .encode(&codec)
        .unwrap()
        .weight(),
      50
    );

    let spot_trades = GetSpotTrades::new(sym.clone()).with_limit(25);
    assert!(
      spot_trades
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("limit=25")
    );
    assert!(spot_trades.decode(200, b"[]", &codec).unwrap().is_empty());

    let spot_agg = GetSpotAggTrades::new(sym.clone())
      .with_from_id(AggTradeId::new(1))
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_limit(25);
    assert!(
      spot_agg
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("fromId=1")
    );
    assert!(spot_agg.decode(200, b"[]", &codec).unwrap().is_empty());

    let spot_klines = GetSpotKlines::new(sym.clone(), KlineInterval::M15)
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_limit(25);
    assert!(
      spot_klines
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("limit=25")
    );
    assert!(spot_klines.decode(200, b"[]", &codec).unwrap().is_empty());

    let spot_pt = GetSpotPriceTicker::new(sym.clone());
    assert_eq!(
      spot_pt.encode(&codec).unwrap().path_and_query(),
      "/api/v3/ticker/price?symbol=ASTERUSDT"
    );
    assert_eq!(
      spot_pt
        .decode(200, br#"{"symbol":"ASTERUSDT","price":"2.0"}"#, &codec)
        .unwrap()
        .symbol(),
      &sym
    );
    assert_eq!(GetAllSpotPriceTickers.encode(&codec).unwrap().weight(), 2);
    assert!(
      GetAllSpotPriceTickers
        .decode(200, b"[]", &codec)
        .unwrap()
        .is_empty()
    );

    let spot_bt = GetSpotBookTicker::new(sym.clone());
    assert_eq!(
      spot_bt.encode(&codec).unwrap().path_and_query(),
      "/api/v3/ticker/bookTicker?symbol=ASTERUSDT"
    );
    assert_eq!(
      spot_bt
        .decode(
          200,
          br#"{"symbol":"ASTERUSDT","bidPrice":"1","bidQty":"1","askPrice":"2","askQty":"1"}"#,
          &codec,
        )
        .unwrap()
        .symbol(),
      &sym
    );
    assert_eq!(GetAllSpotBookTickers.encode(&codec).unwrap().weight(), 2);
    assert!(
      GetAllSpotBookTickers
        .decode(200, b"[]", &codec)
        .unwrap()
        .is_empty()
    );

    let spot_order_json = br#"{"symbol":"ASTERUSDT","orderId":888,"clientOrderId":"spot-01","price":"2.0","origQty":"5.0","executedQty":"0","status":"NEW","timeInForce":"GTC","type":"LIMIT","side":"BUY"}"#;
    assert!(matches!(
      PlaceSpotOrder::new(
        SpotOrderRequest::new(sym.clone(), OrderSide::Buy, OrderType::Limit)
          .with_new_client_order_id(ClientOrderId::from("bad space")),
      )
      .encode(&codec),
      Err(EncodeError::InvalidClientOrderId(_))
    ));
    assert!(matches!(
      PlaceSpotOrder::new(
        SpotOrderRequest::new(sym.clone(), OrderSide::Buy, OrderType::Limit)
          .with_fee_rate(Decimal::from_str("0.02").unwrap()),
      )
      .encode(&codec),
      Err(EncodeError::InvalidBuilderFee(_))
    ));
    let full_spot_order = PlaceSpotOrder::new(
      SpotOrderRequest::new(sym.clone(), OrderSide::Buy, OrderType::Limit)
        .with_time_in_force(TimeInForce::Gtc)
        .with_quantity(Decimal::TEN)
        .with_quote_order_qty(Decimal::from(20_u32))
        .with_price(Decimal::from(2_u32))
        .with_new_client_order_id(ClientOrderId::from_static("spot-01"))
        .with_stop_price(Decimal::ONE)
        .with_iceberg_qty(Decimal::from(5_u32))
        .with_new_order_resp_type(NewOrderRespType::Full)
        .with_stp_mode(StpMode::ExpireTaker)
        .with_builder(agent)
        .with_fee_rate(Decimal::from_str("0.005").unwrap())
        .with_nonce_window(win),
    );
    let spot_body_bytes = full_spot_order.encode(&codec).unwrap();
    let spot_body = core::str::from_utf8(spot_body_bytes.body().as_bytes()).unwrap();
    for key in [
      "quoteOrderQty=20",
      "stopPrice=1",
      "icebergQty=5",
      "newOrderRespType=FULL",
      "selfTradingProtectionMode=2",
      "feeRate=0.005",
      "nonceWindow=5000",
    ] {
      assert!(spot_body.contains(key), "missing {key} in {spot_body}");
    }
    assert_eq!(
      full_spot_order
        .decode(200, spot_order_json, &codec)
        .unwrap()
        .order_id(),
      OrderId::new(888)
    );

    assert!(QuerySpotOrder::new(sym.clone()).encode(&codec).is_err());
    let qs_op = QuerySpotOrder::new(sym.clone())
      .with_order_id(OrderId::new(888))
      .with_orig_client_order_id(ClientOrderId::from_static("spot-01"));
    assert!(
      qs_op
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("origClientOrderId=spot-01")
    );
    assert_eq!(
      qs_op
        .decode(200, spot_order_json, &codec)
        .unwrap()
        .order_id(),
      OrderId::new(888)
    );

    assert!(CancelSpotOrder::new(sym.clone()).encode(&codec).is_err());
    let cs_op = CancelSpotOrder::new(sym.clone())
      .with_order_id(OrderId::new(888))
      .with_orig_client_order_id(ClientOrderId::from_static("spot-01"));
    assert!(
      cs_op
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("origClientOrderId=spot-01")
    );
    assert_eq!(
      cs_op
        .decode(200, spot_order_json, &codec)
        .unwrap()
        .order_id(),
      OrderId::new(888)
    );

    assert_eq!(
      GetSpotOpenOrders::new().encode(&codec).unwrap().weight(),
      40
    );
    let spot_open = GetSpotOpenOrders::new().with_symbol(sym.clone());
    assert_eq!(spot_open.encode(&codec).unwrap().weight(), 3);
    assert!(spot_open.decode(200, b"[]", &codec).unwrap().is_empty());

    assert!(
      GetSpotAccount
        .decode(
          200,
          br#"{"canTrade":true,"canWithdraw":true,"canDeposit":true,"updateTime":1,"balances":[]}"#,
          &codec,
        )
        .unwrap()
        .can_trade()
    );

    let spot_ut = GetSpotUserTrades::new(sym)
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_from_id(TradeId::new(10))
      .with_limit(20);
    assert!(
      spot_ut
        .encode(&codec)
        .unwrap()
        .path_and_query()
        .contains("fromId=10")
    );
    assert!(spot_ut.decode(200, b"[]", &codec).unwrap().is_empty());

    assert_eq!(
      CreateSpotListenKey
        .decode(200, br#"{"listenKey":"spot_lk"}"#, &codec)
        .unwrap()
        .listen_key()
        .as_str(),
      "spot_lk"
    );
    assert_eq!(
      KeepaliveSpotListenKey.encode(&codec).unwrap().method(),
      HttpMethod::Put
    );
    assert_eq!(
      KeepaliveSpotListenKey.decode(200, b"{}", &codec).unwrap(),
      Empty
    );
    assert_eq!(
      CloseSpotListenKey.encode(&codec).unwrap().method(),
      HttpMethod::Delete
    );
    assert_eq!(
      CloseSpotListenKey.decode(200, b"{}", &codec).unwrap(),
      Empty
    );
    let fee_resp = EstimateWithdrawFee::new(ChainId::new(56), Asset::from("USDT"))
      .decode(
        200,
        br#"{"gasLimit":200000,"tokenPrice":0.999415,"gasCost":0.11,"gasUsdValue":0.1}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(fee_resp.asset(), None);
    assert_eq!(fee_resp.gas_limit(), Some(200_000));
    assert_eq!(
      EstimateWithdrawFee::new(ChainId::new(56), Asset::from("USDT"))
        .decode(200, br#"{"asset":"USDT"}"#, &codec)
        .unwrap()
        .asset(),
      Some(&Asset::from("USDT"))
    );

    // Chain ops.
    assert_eq!(
      ModifyAccountPrivacy::new(ModifyAccountPrivacyRequest::new(
        AccountPrivacyStatus::Public,
      ))
      .decode(200, br#"{"status":"PUBLIC"}"#, &codec)
      .unwrap()
      .status(),
      AccountPrivacyStatus::Public
    );

    assert!(matches!(
      SubmitChainTransfer::new(
        ChainTransferRequest::new(user.clone(), Asset::from("USDT"), Decimal::TEN)
          .with_client_tran_id(ClientTranId::from("")),
        transfer_authorization(),
      )
      .encode(&codec),
      Err(EncodeError::InvalidClientTranId(_))
    ));
    let non_idemp = SubmitChainTransfer::new(
      ChainTransferRequest::new(user.clone(), Asset::from("USDT"), Decimal::TEN),
      transfer_authorization(),
    );
    assert!(!non_idemp.encode(&codec).unwrap().idempotent());
    let transfer = SubmitChainTransfer::new(
      ChainTransferRequest::new(user.clone(), Asset::from("USDT"), Decimal::TEN)
        .with_client_tran_id(ClientTranId::try_new_wallet("tx-chain-1").unwrap()),
      transfer_authorization(),
    );
    let transfer_req = transfer.encode(&codec).unwrap();
    assert!(!transfer_req.idempotent());
    assert!(
      core::str::from_utf8(transfer_req.body().as_bytes())
        .unwrap()
        .contains("clientTranId=tx-chain-1")
    );
    assert_eq!(
      transfer
        .decode(200, br#"{"transferId":"7","status":"SUCCESS"}"#, &codec)
        .unwrap()
        .transfer_id(),
      "7"
    );

    let item = BatchTransferItem::new(user, Asset::from("USDT"), Decimal::TEN);
    assert!(matches!(
      SubmitBatchTransfer::new(
        BatchTransferRequest::new(
          ClientTranId::from("short"),
          ThinVec::from(vec![item.clone()]),
        ),
        transfer_authorization()
      )
      .encode(&codec),
      Err(EncodeError::InvalidClientTranId(_))
    ));
    let batch_op = SubmitBatchTransfer::new(
      BatchTransferRequest::new(
        ClientTranId::try_new_batch("batch_id_0123456789012345").unwrap(),
        ThinVec::from(vec![item]),
      ),
      transfer_authorization(),
    );
    assert!(!batch_op.encode(&codec).unwrap().idempotent());
    assert_eq!(
      batch_op
        .decode(
          200,
          br#"{"clientTranId":"batch_id_0123456789012345","status":"I","totalCount":1,"items":[]}"#,
          &codec,
        )
        .unwrap()
        .receipt()
        .client_tran_id
        .as_ref()
        .unwrap()
        .as_str(),
      "batch_id_0123456789012345"
    );

    let bhist_op = GetBatchTransferHistory::new()
      .with_client_tran_id(ClientTranId::try_new_batch("batch_id_0123456789012345").unwrap())
      .with_start_time(ts1)
      .with_end_time(ts2)
      .with_limit(10);
    let bhist_req = bhist_op.encode(&codec).unwrap();
    assert!(
      bhist_req
        .path_and_query()
        .contains("clientTranId=batch_id_0123456789012345")
    );
    assert!(bhist_req.path_and_query().contains("limit=10"));
    assert!(
      bhist_op
        .decode(200, br#"{"total":0,"rows":[]}"#, &codec)
        .unwrap()
        .rows
        .unwrap()
        .is_empty()
    );

    assert_eq!(
      GetMyStaking
        .decode(200, br#"{"stakeAmount":"1000.00"}"#, &codec)
        .unwrap()
        .stake_amount
        .unwrap()
        .to_string(),
      "1000.00"
    );
    assert_eq!(
      GetClaimableRewards.encode(&codec).unwrap().path_and_query(),
      "/aster-chain/v3/staking/claimableRewards"
    );
    assert!(
      GetClaimableRewards
        .decode(200, br#"{"claimableAmount":"12.50"}"#, &codec)
        .unwrap()
        .claimable_amount
        .is_some()
    );
  }

  #[test]
  fn l2_book_and_ws_session_edge_cases() {
    use crate::ws::HeartbeatConfig;

    let codec = SerdeJson;
    let sym = Symbol::from("BTCUSDT");
    let snapshot: OrderBook = codec
      .decode_slice(
        br#"{"lastUpdateId":100,"bids":[["95000.0","1.5"],["94999.0","2.0"]],"asks":[["95001.0","3.0"],["95002.0","4.0"]]}"#,
      )
      .unwrap();

    // L2BookState edge cases: symbol(), spot AwaitingSnapshot/IgnoredStale/contiguous, futures first-delta gap, top_bids/top_asks.
    let mut book = L2BookState::new(sym.clone());
    assert_eq!(book.symbol(), &sym);
    let spot_stale: WsDepthUpdate = codec
      .decode_slice(br#"{"E":1,"s":"BTCUSDT","U":98,"u":100,"b":[],"a":[]}"#)
      .unwrap();
    assert_eq!(
      book.apply_spot_delta(&spot_stale),
      DepthApplyOutcome::AwaitingSnapshot
    );

    book.apply_snapshot(&snapshot);
    assert_eq!(book.top_bids(2).len(), 2);
    assert_eq!(book.top_asks(2).len(), 2);

    let futures_first_gap: WsDepthUpdate = codec
      .decode_slice(br#"{"E":2,"s":"BTCUSDT","U":105,"u":108,"pu":104,"b":[],"a":[]}"#)
      .unwrap();
    assert_eq!(
      book.apply_futures_delta(&futures_first_gap),
      DepthApplyOutcome::SequenceGap {
        expected_prev_u: UpdateId::new(100),
        received_pu: Some(UpdateId::new(104)),
      }
    );
    assert!(!book.is_synced());

    book.apply_snapshot(&snapshot);
    assert_eq!(
      book.apply_spot_delta(&spot_stale),
      DepthApplyOutcome::IgnoredStale
    );
    let spot_d1: WsDepthUpdate = codec
      .decode_slice(br#"{"E":3,"s":"BTCUSDT","U":101,"u":103,"b":[],"a":[]}"#)
      .unwrap();
    assert_eq!(book.apply_spot_delta(&spot_d1), DepthApplyOutcome::Applied);
    let spot_d2: WsDepthUpdate = codec
      .decode_slice(br#"{"E":4,"s":"BTCUSDT","U":104,"u":105,"b":[],"a":[]}"#)
      .unwrap();
    assert_eq!(book.apply_spot_delta(&spot_d2), DepthApplyOutcome::Applied);

    // Live AsterDEX Spot depth streams emit `pu` and advance update IDs globally across symbols.
    book.apply_snapshot(&snapshot);
    let spot_pu_bridge: WsDepthUpdate = codec
      .decode_slice(br#"{"E":5,"T":5,"s":"BTCUSDT","U":120,"u":120,"pu":100,"b":[],"a":[]}"#)
      .unwrap();
    assert_eq!(
      book.apply_spot_delta(&spot_pu_bridge),
      DepthApplyOutcome::Applied
    );
    let spot_pu_next: WsDepthUpdate = codec
      .decode_slice(br#"{"E":6,"T":6,"s":"BTCUSDT","U":145,"u":146,"pu":120,"b":[],"a":[]}"#)
      .unwrap();
    assert_eq!(
      book.apply_spot_delta(&spot_pu_next),
      DepthApplyOutcome::Applied
    );
    let spot_pu_gap: WsDepthUpdate = codec
      .decode_slice(br#"{"E":7,"T":7,"s":"BTCUSDT","U":160,"u":161,"pu":140,"b":[],"a":[]}"#)
      .unwrap();
    assert_eq!(
      book.apply_spot_delta(&spot_pu_gap),
      DepthApplyOutcome::SequenceGap {
        expected_prev_u: UpdateId::new(146),
        received_pu: Some(UpdateId::new(140)),
      }
    );

    // Futures first delta also bridges cleanly when `pu == lastUpdateId` and `U > lastUpdateId + 1`.
    book.apply_snapshot(&snapshot);
    assert_eq!(
      book.apply_futures_delta(&spot_pu_bridge),
      DepthApplyOutcome::Applied
    );

    // WsSession edge cases: default config, disconnected tick, set_has_listen_key, connected subscribe/unsubscribe,
    // stale subscribe ACK after unsubscribe, server error ACK, whitespace/UserEvent/CombinedMarketEvents/decode errors,
    // and heartbeat pong-timeout reconnect.
    let def_cfg = WsSessionConfig::default();
    assert!(!def_cfg.combined());

    let hb_cfg = WsSessionConfig::new()
      .with_heartbeat(
        HeartbeatConfig::new()
          .with_ping_interval_ms(1_000)
          .with_pong_timeout_ms(500),
      )
      .with_max_connection_lifetime_ms(0)
      .with_listen_key_keepalive_ms(0);
    let mut session = WsSession::new(hb_cfg);
    session.tick(500);
    assert_eq!(session.poll_outbound(), None);
    session.set_has_listen_key(true, 100);
    session.set_has_listen_key(false, 200);

    session.on_connected(0, &codec).unwrap();
    assert_eq!(session.poll_event(), Some(WsEvent::Connected));

    let s1 = WsStreamName::agg_trade(&sym);
    let s2 = WsStreamName::book_ticker(&sym);
    let id1 = session.subscribe([s1.clone()], &codec).unwrap().unwrap();
    assert_eq!(id1, 1);
    assert!(matches!(
      session.poll_outbound(),
      Some(WsOutbound::SendText(_))
    ));
    // Duplicate subscribe returns None.
    assert_eq!(session.subscribe([s1.clone()], &codec).unwrap(), None);

    // Unsubscribe s1 before its SUBSCRIBE ACK arrives -> ACK skips mark_confirmed.
    let id2 = session.unsubscribe([s1], &codec).unwrap().unwrap();
    assert_eq!(id2, 2);
    assert!(matches!(
      session.poll_outbound(),
      Some(WsOutbound::SendText(_))
    ));
    session
      .on_text(r#"{"result":null,"id":1}"#, 10, &codec)
      .unwrap();
    assert!(matches!(session.poll_event(), Some(WsEvent::ControlAck(_))));
    assert!(session.confirmed_subscriptions().is_empty());
    session
      .on_text(r#"{"result":null,"id":2}"#, 20, &codec)
      .unwrap();
    assert!(matches!(session.poll_event(), Some(WsEvent::ControlAck(_))));

    // Server error response removes pending subscribe and emits ServerError.
    let id3 = session.subscribe([s2], &codec).unwrap().unwrap();
    assert_eq!(id3, 3);
    assert!(matches!(
      session.poll_outbound(),
      Some(WsOutbound::SendText(_))
    ));
    session
      .on_text(
        r#"{"id":3,"error":{"code":-1000,"msg":"rejected"}}"#,
        30,
        &codec,
      )
      .unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsEvent::ServerError { id: Some(3), .. })
    ));

    // Whitespace frame is ignored.
    session.on_text("   \r\n  ", 40, &codec).unwrap();
    assert_eq!(session.poll_event(), None);

    // Regular WsUserEvent (non-ListenKeyExpired).
    session
      .on_text(
        r#"{"e":"ACCOUNT_CONFIG_UPDATE","E":50,"T":50,"ac":{"s":"BTCUSDT","l":20}}"#,
        50,
        &codec,
      )
      .unwrap();
    assert!(matches!(session.poll_event(), Some(WsEvent::UserEvent(_))));

    // CombinedMarketEvents (!arr envelope).
    session
      .on_text(
        r#"{"stream":"!markPrice@arr@1s","data":[{"e":"markPriceUpdate","E":60,"s":"BTCUSDT","p":"95000","i":"95000","P":"95000","r":"0.0001","T":70}]}"#,
        60,
        &codec,
      )
      .unwrap();
    assert!(matches!(
      session.poll_event(),
      Some(WsEvent::CombinedMarketEvents { .. })
    ));

    // Unrecognized JSON object & invalid JSON errors.
    assert!(session.on_text(r#"{"id":99}"#, 70, &codec).is_err());
    assert!(session.on_text("not-json", 80, &codec).is_err());

    // Heartbeat SendPing followed by pong-timeout Reconnect.
    session.tick(1_080);
    assert_eq!(session.poll_outbound(), Some(WsOutbound::SendPing));
    session.tick(1_600);
    assert_eq!(session.poll_outbound(), Some(WsOutbound::Reconnect));
  }
}
