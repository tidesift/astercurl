//! Live AsterDEX V3 wire-contract integration tests (`strict-serde` + real REST & WebSocket).
//!
//! All tests in this file are `#[ignore]` so offline CI stays fast and deterministic.
//! Tier 0 (`tier0_*`) requires zero secrets and runs via `.github/workflows/live-public.yml`
//! against both AsterDEX Mainnet and Testnet across Futures V3 (`fapi` / `fstream`) and Spot V3
//! (`sapi` / `sstream`).

#![cfg(all(
  feature = "std",
  feature = "ureq",
  feature = "tungstenite",
  feature = "serde"
))]

use std::{
  collections::{BTreeMap, BTreeSet},
  fmt::Write as _,
  thread,
  time::{Duration, Instant},
};

#[cfg(feature = "reqwest")]
use astercurl::ReqwestHttpClient;
#[cfg(feature = "tokio-tungstenite")]
use astercurl::TokioTungsteniteWsClient;
use astercurl::{
  HttpClientError, TungsteniteWsClient, UreqHttpClient, WsClientEvent, WsClientOptions,
  http::parse_response_headers,
  proto::{
    DepthApplyOutcome, EndpointOptions, L2BookState, Network, WsEvent,
    http::{
      futures::{
        GetAggTrades, GetAllAssetLogos, GetAllBookTickers, GetAllPremiumIndexes,
        GetAllPriceTickers, GetAllTickers24hr, GetBookTicker, GetDepth, GetExchangeInfo,
        GetFundingInfo, GetFundingRate, GetIndexPriceKlines, GetIndexReferences, GetKlines,
        GetMarkPriceKlines, GetPremiumIndex, GetPriceTicker, GetRemainingNotional, GetServerTime,
        GetTicker24hr, GetTrades, Ping,
      },
      spot::{
        EstimateWithdrawFee, GetAllSpotBookTickers, GetAllSpotPriceTickers, GetSpotAggTrades,
        GetSpotBookTicker, GetSpotDepth, GetSpotExchangeInfo, GetSpotKlines, GetSpotPriceTicker,
        GetSpotServerTime, GetSpotTrades, SpotPing,
      },
    },
  },
  transport::{HttpClientOptions, http_types::HeaderMap},
  types::{
    Asset, ChainId, Decimal, Empty, KlineInterval, Symbol,
    rest::{
      futures::{BookTicker, ExchangeInfo, PriceTicker, Ticker24hr},
      spot::SpotExchangeInfo,
    },
    ws::{WsDepthSpeed, WsDepthUpdate, WsMarketEvent, WsStreamName},
  },
};

/// Published AsterDEX Futures V3 rate limit (`GET /fapi/v3/exchangeInfo` `rateLimits` and official
/// V3 API docs): 2,400 request weight per 60 seconds (40 weight/s = 25 ms/weight).
/// Pacing at 55 ms/weight (~45% of published limit, strictly <= 50%) with a 150 ms floor keeps
/// all 22 Futures reads well inside half of the published budget.
const FUTURES_PACE_MS_PER_WEIGHT: u64 = 55;
const FUTURES_MIN_PACE_MS: u64 = 150;
const FUTURES_HALF_WEIGHT_LIMIT: u32 = 1_200;

/// Published AsterDEX Spot V3 rate limit (`GET /api/v3/exchangeInfo` `rateLimits` and official
/// V3 API docs): 6,000 request weight per 60 seconds (100 weight/s = 10 ms/weight).
/// Pacing at 25 ms/weight (40% of published limit, strictly <= 50%) with a 100 ms floor keeps
/// all 12 Spot reads well inside half of the published budget.
const SPOT_PACE_MS_PER_WEIGHT: u64 = 25;
const SPOT_MIN_PACE_MS: u64 = 100;
const SPOT_HALF_WEIGHT_LIMIT: u32 = 3_000;

fn target_network() -> Network {
  match std::env::var("ASTERCURL_LIVE_ENV")
    .unwrap_or_else(|_| String::from("testnet"))
    .to_ascii_lowercase()
    .as_str()
  {
    "mainnet" => Network::Mainnet,
    "testnet" => Network::Testnet,
    other => panic!("unsupported ASTERCURL_LIVE_ENV={other:?}; expected `testnet` or `mainnet`"),
  }
}

fn live_http_client(network: Network) -> UreqHttpClient {
  let http_opts = HttpClientOptions::new()
    .with_connect_timeout(Duration::from_secs(10))
    .with_timeout(Duration::from_secs(20));
  UreqHttpClient::from_options(&EndpointOptions::official(network), &http_opts)
    .expect("official AsterDEX endpoint options are valid")
}

fn pace_futures(weight: u32, headers: Option<&HeaderMap>) {
  let base_ms = u64::from(weight)
    .saturating_mul(FUTURES_PACE_MS_PER_WEIGHT)
    .max(FUTURES_MIN_PACE_MS);
  thread::sleep(Duration::from_millis(base_ms));
  if let Some(hdrs) = headers
    && let Some(used) = parse_response_headers(hdrs).used_weight_1m()
    && used >= FUTURES_HALF_WEIGHT_LIMIT
  {
    thread::sleep(Duration::from_secs(2));
  }
}

fn pace_spot(weight: u32, headers: Option<&HeaderMap>) {
  let base_ms = u64::from(weight)
    .saturating_mul(SPOT_PACE_MS_PER_WEIGHT)
    .max(SPOT_MIN_PACE_MS);
  thread::sleep(Duration::from_millis(base_ms));
  if let Some(hdrs) = headers
    && let Some(used) = parse_response_headers(hdrs).used_weight_1m()
    && used >= SPOT_HALF_WEIGHT_LIMIT
  {
    thread::sleep(Duration::from_secs(2));
  }
}

fn record_failure(failures: &mut Vec<String>, label: &str, detail: impl std::fmt::Display) {
  let entry = format!("{label}: {detail}");
  eprintln!("FAIL {entry}");
  failures.push(entry);
}

fn check_cond(failures: &mut Vec<String>, label: &str, cond: bool, detail: &str) {
  if !cond {
    record_failure(failures, label, detail);
  }
}

fn finish_live_failures(suite: &str, failures: &[String]) {
  if !failures.is_empty() {
    let mut msg = format!("{suite} recorded {} failure(s):\n", failures.len());
    for (idx, failure) in failures.iter().enumerate() {
      let _ = writeln!(msg, "  {}. {failure}", idx + 1);
    }
    panic!("{msg}");
  }
}

fn run_call<T, E: std::fmt::Debug>(
  failures: &mut Vec<String>,
  label: &str,
  result: Result<T, HttpClientError<E>>,
) -> Option<T> {
  match result {
    Ok(val) => Some(val),
    Err(err) => {
      record_failure(failures, label, format!("{err:?}"));
      None
    }
  }
}

/// Picks the most liquid active perpetual futures symbol dynamically from `ExchangeInfo` and
/// `Ticker24hr` (highest 24h quote volume among `TRADING` perpetuals).
fn select_active_futures_market(
  info: &ExchangeInfo,
  tickers: Option<&[Ticker24hr]>,
) -> Option<(Symbol, Symbol)> {
  let volume_by_symbol: BTreeMap<&str, Decimal> = tickers
    .unwrap_or(&[])
    .iter()
    .map(|t| (t.symbol().as_str(), t.quote_volume()))
    .collect();

  let mut trading_perps: Vec<_> = info
    .symbols()
    .iter()
    .filter(|s| s.status().is_trading() && s.contract_type().is_perpetual())
    .collect();

  if !volume_by_symbol.is_empty() {
    trading_perps.sort_by(|a, b| {
      let va = volume_by_symbol
        .get(a.symbol().as_str())
        .copied()
        .unwrap_or(Decimal::ZERO);
      let vb = volume_by_symbol
        .get(b.symbol().as_str())
        .copied()
        .unwrap_or(Decimal::ZERO);
      vb.cmp(&va)
    });
  }

  trading_perps
    .into_iter()
    .next()
    .or_else(|| info.symbols().iter().find(|s| s.status().is_trading()))
    .or_else(|| info.symbols().first())
    .map(|s| (s.symbol().clone(), s.pair().clone()))
}

/// Picks an actively traded standard Spot market (`symbolType == "0"`, `TRADING`, non-empty bid
/// and ask on both sides, recently traded, tightest relative bid-ask spread) dynamically from
/// live Spot metadata so WebSocket book/depth streams tick promptly without hardcoding symbols.
fn select_active_spot_market(
  info: &SpotExchangeInfo,
  book_tickers: Option<&[BookTicker]>,
  price_tickers: Option<&[PriceTicker]>,
) -> Option<(Symbol, Asset)> {
  let book_by_symbol: BTreeMap<&str, &BookTicker> = book_tickers
    .unwrap_or(&[])
    .iter()
    .map(|b| (b.symbol().as_str(), b))
    .collect();
  let price_time_by_symbol: BTreeMap<&str, i64> = price_tickers
    .unwrap_or(&[])
    .iter()
    .map(|p| (p.symbol().as_str(), p.time().map_or(0, |t| t.as_millis())))
    .collect();
  let max_trade_time = price_time_by_symbol.values().copied().max().unwrap_or(0);
  let recent_cutoff = max_trade_time.saturating_sub(300_000);

  let mut candidates: Vec<_> = info
    .symbols()
    .iter()
    .filter(|s| s.status().is_trading() && s.symbol_type() == Some("0"))
    .filter(|s| {
      book_by_symbol.get(s.symbol().as_str()).is_some_and(|b| {
        b.bid_price().is_positive()
          && b.ask_price().is_positive()
          && b.ask_price() >= b.bid_price()
          && b.bid_qty().is_positive()
          && b.ask_qty().is_positive()
      })
    })
    .collect();

  let relative_spread = |sym: &str| -> Decimal {
    book_by_symbol
      .get(sym)
      .and_then(|b| {
        b.ask_price()
          .checked_sub(b.bid_price())
          .and_then(|spread| spread.checked_div(b.bid_price()))
      })
      .unwrap_or(Decimal::TEN)
  };

  candidates.sort_by(|a, b| {
    let a_recent = price_time_by_symbol
      .get(a.symbol().as_str())
      .copied()
      .unwrap_or(0)
      >= recent_cutoff;
    let b_recent = price_time_by_symbol
      .get(b.symbol().as_str())
      .copied()
      .unwrap_or(0)
      >= recent_cutoff;
    b_recent
      .cmp(&a_recent)
      .then_with(|| relative_spread(a.symbol().as_str()).cmp(&relative_spread(b.symbol().as_str())))
  });

  candidates
    .into_iter()
    .next()
    .or_else(|| {
      info
        .symbols()
        .iter()
        .find(|s| s.status().is_trading() && s.symbol_type() == Some("0"))
    })
    .or_else(|| info.symbols().iter().find(|s| s.status().is_trading()))
    .or_else(|| info.symbols().first())
    .map(|s| (s.symbol().clone(), s.quote_asset().clone()))
}

fn discover_active_futures_symbol(client: &UreqHttpClient) -> Symbol {
  let info = client
    .execute(&GetExchangeInfo)
    .expect("GET /fapi/v3/exchangeInfo failed")
    .into_body();
  pace_futures(1, None);
  let tickers = client
    .execute(&GetAllTickers24hr)
    .expect("GET /fapi/v3/ticker/24hr failed")
    .into_body();
  pace_futures(40, None);
  select_active_futures_market(&info, Some(&tickers))
    .expect("no active Futures symbol discovered")
    .0
}

fn discover_active_spot_symbol(client: &UreqHttpClient) -> Symbol {
  let info = client
    .execute(&GetSpotExchangeInfo::new())
    .expect("GET /api/v3/exchangeInfo failed")
    .into_body();
  pace_spot(10, None);
  let books = client
    .execute(&GetAllSpotBookTickers)
    .expect("GET /api/v3/ticker/bookTicker failed")
    .into_body();
  pace_spot(2, None);
  let prices = client
    .execute(&GetAllSpotPriceTickers)
    .expect("GET /api/v3/ticker/price failed")
    .into_body();
  pace_spot(2, None);
  select_active_spot_market(&info, Some(&books), Some(&prices))
    .expect("no active Spot symbol discovered")
    .0
}

/// Exercises all 22 public Futures V3 REST read operations under `strict-serde`.
fn tier0_futures_public_reads(
  network: Network,
  client: &UreqHttpClient,
  failures: &mut Vec<String>,
) {
  if let Some(resp) = run_call(failures, "Ping (GET /fapi/v3/ping)", client.execute(&Ping)) {
    let hdrs = resp.headers().clone();
    check_cond(
      failures,
      "Ping (GET /fapi/v3/ping)",
      resp.status().as_u16() == 200 && resp.into_body() == Empty,
      "expected HTTP 200 and Empty body",
    );
    pace_futures(1, Some(&hdrs));
  } else {
    pace_futures(1, None);
  }

  if let Some(resp) = run_call(
    failures,
    "GetServerTime (GET /fapi/v3/time)",
    client.execute(&GetServerTime),
  ) {
    let hdrs = resp.headers().clone();
    check_cond(
      failures,
      "GetServerTime (GET /fapi/v3/time)",
      resp.into_body().server_time().as_millis() > 0,
      "server_time <= 0",
    );
    pace_futures(1, Some(&hdrs));
  } else {
    pace_futures(1, None);
  }

  let exchange_info = run_call(
    failures,
    "GetExchangeInfo (GET /fapi/v3/exchangeInfo)",
    client.execute(&GetExchangeInfo),
  )
  .map(|resp| {
    let hdrs = resp.headers().clone();
    let body = resp.into_body();
    check_cond(
      failures,
      "GetExchangeInfo (GET /fapi/v3/exchangeInfo)",
      !body.symbols().is_empty() && !body.rate_limits().is_empty(),
      "symbols or rate_limits empty",
    );
    pace_futures(1, Some(&hdrs));
    body
  });

  let all_tickers = run_call(
    failures,
    "GetAllTickers24hr (GET /fapi/v3/ticker/24hr)",
    client.execute(&GetAllTickers24hr),
  )
  .map(|resp| {
    let hdrs = resp.headers().clone();
    let body = resp.into_body();
    check_cond(
      failures,
      "GetAllTickers24hr (GET /fapi/v3/ticker/24hr)",
      !body.is_empty(),
      "returned empty list",
    );
    pace_futures(40, Some(&hdrs));
    body
  });

  let discovered = exchange_info
    .as_ref()
    .and_then(|info| select_active_futures_market(info, all_tickers.as_deref()));

  if let Some((sym, pair)) = discovered {
    eprintln!("INFO [{network}] discovered active Futures market: symbol={sym} pair={pair}");

    if let Some(resp) = run_call(
      failures,
      "GetDepth (GET /fapi/v3/depth)",
      client.execute(&GetDepth::new(sym.clone()).with_limit(5)),
    ) {
      let hdrs = resp.headers().clone();
      let book = resp.into_body();
      check_cond(
        failures,
        "GetDepth (GET /fapi/v3/depth)",
        book.last_update_id().get() > 0 && !book.bids().is_empty() && !book.asks().is_empty(),
        "empty book or zero last_update_id",
      );
      pace_futures(2, Some(&hdrs));
    } else {
      pace_futures(2, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetTrades (GET /fapi/v3/trades)",
      client.execute(&GetTrades::new(sym.clone()).with_limit(5)),
    ) {
      let hdrs = resp.headers().clone();
      let trades = resp.into_body();
      check_cond(
        failures,
        "GetTrades (GET /fapi/v3/trades)",
        !trades.is_empty() && trades[0].quote_qty().is_some(),
        "returned empty trades or missing quoteQty",
      );
      pace_futures(1, Some(&hdrs));
    } else {
      pace_futures(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetAggTrades (GET /fapi/v3/aggTrades)",
      client.execute(&GetAggTrades::new(sym.clone()).with_limit(5)),
    ) {
      let hdrs = resp.headers().clone();
      check_cond(
        failures,
        "GetAggTrades (GET /fapi/v3/aggTrades)",
        !resp.into_body().is_empty(),
        "returned empty aggTrades",
      );
      pace_futures(20, Some(&hdrs));
    } else {
      pace_futures(20, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetKlines (GET /fapi/v3/klines)",
      client.execute(&GetKlines::new(sym.clone(), KlineInterval::H1).with_limit(2)),
    ) {
      let hdrs = resp.headers().clone();
      check_cond(
        failures,
        "GetKlines (GET /fapi/v3/klines)",
        !resp.into_body().is_empty(),
        "returned empty klines",
      );
      pace_futures(1, Some(&hdrs));
    } else {
      pace_futures(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetIndexPriceKlines (GET /fapi/v3/indexPriceKlines)",
      client.execute(&GetIndexPriceKlines::new(pair, KlineInterval::H1).with_limit(2)),
    ) {
      let hdrs = resp.headers().clone();
      check_cond(
        failures,
        "GetIndexPriceKlines (GET /fapi/v3/indexPriceKlines)",
        !resp.into_body().is_empty(),
        "returned empty indexPriceKlines",
      );
      pace_futures(1, Some(&hdrs));
    } else {
      pace_futures(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetMarkPriceKlines (GET /fapi/v3/markPriceKlines)",
      client.execute(&GetMarkPriceKlines::new(sym.clone(), KlineInterval::H1).with_limit(2)),
    ) {
      let hdrs = resp.headers().clone();
      check_cond(
        failures,
        "GetMarkPriceKlines (GET /fapi/v3/markPriceKlines)",
        !resp.into_body().is_empty(),
        "returned empty markPriceKlines",
      );
      pace_futures(1, Some(&hdrs));
    } else {
      pace_futures(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetPremiumIndex (GET /fapi/v3/premiumIndex?symbol=...)",
      client.execute(&GetPremiumIndex::new(sym.clone())),
    ) {
      let hdrs = resp.headers().clone();
      let prem = resp.into_body();
      check_cond(
        failures,
        "GetPremiumIndex (GET /fapi/v3/premiumIndex?symbol=...)",
        prem.symbol() == &sym && prem.mark_price().is_positive(),
        "symbol mismatch or non-positive markPrice",
      );
      pace_futures(1, Some(&hdrs));
    } else {
      pace_futures(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetFundingRate (GET /fapi/v3/fundingRate)",
      client.execute(&GetFundingRate::new().with_symbol(sym.clone()).with_limit(5)),
    ) {
      let hdrs = resp.headers().clone();
      check_cond(
        failures,
        "GetFundingRate (GET /fapi/v3/fundingRate)",
        !resp.into_body().is_empty(),
        "returned empty fundingRate history",
      );
      pace_futures(1, Some(&hdrs));
    } else {
      pace_futures(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetTicker24hr (GET /fapi/v3/ticker/24hr?symbol=...)",
      client.execute(&GetTicker24hr::new(sym.clone())),
    ) {
      let hdrs = resp.headers().clone();
      check_cond(
        failures,
        "GetTicker24hr (GET /fapi/v3/ticker/24hr?symbol=...)",
        resp.into_body().symbol() == &sym,
        "symbol mismatch",
      );
      pace_futures(1, Some(&hdrs));
    } else {
      pace_futures(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetPriceTicker (GET /fapi/v3/ticker/price?symbol=...)",
      client.execute(&GetPriceTicker::new(sym.clone())),
    ) {
      let hdrs = resp.headers().clone();
      let pt = resp.into_body();
      check_cond(
        failures,
        "GetPriceTicker (GET /fapi/v3/ticker/price?symbol=...)",
        pt.symbol() == &sym && pt.price().is_positive(),
        "symbol mismatch or non-positive price",
      );
      pace_futures(1, Some(&hdrs));
    } else {
      pace_futures(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetBookTicker (GET /fapi/v3/ticker/bookTicker?symbol=...)",
      client.execute(&GetBookTicker::new(sym.clone())),
    ) {
      let hdrs = resp.headers().clone();
      check_cond(
        failures,
        "GetBookTicker (GET /fapi/v3/ticker/bookTicker?symbol=...)",
        resp.into_body().symbol() == &sym,
        "symbol mismatch",
      );
      pace_futures(1, Some(&hdrs));
    } else {
      pace_futures(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetIndexReferences (GET /fapi/v3/indexreferences)",
      client.execute(&GetIndexReferences::new(sym.clone())),
    ) {
      let hdrs = resp.headers().clone();
      let idx = resp.into_body();
      check_cond(
        failures,
        "GetIndexReferences (GET /fapi/v3/indexreferences)",
        idx.symbol() == &sym && (network == Network::Testnet || !idx.constituents().is_empty()),
        "symbol mismatch or empty Mainnet index references",
      );
      pace_futures(1, Some(&hdrs));
    } else {
      pace_futures(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetRemainingNotional (GET /fapi/v3/remainingOpenableNotionalValue)",
      client.execute(&GetRemainingNotional::new(sym, 1)),
    ) {
      let hdrs = resp.headers().clone();
      let rem = resp.into_body();
      check_cond(
        failures,
        "GetRemainingNotional (GET /fapi/v3/remainingOpenableNotionalValue)",
        rem.remaining_openable_notional_value() >= -Decimal::ONE,
        "remainingOpenableNotionalValue < -1",
      );
      pace_futures(50, Some(&hdrs));
    } else {
      pace_futures(50, None);
    }
  } else {
    for skipped in [
      "GetDepth (GET /fapi/v3/depth)",
      "GetTrades (GET /fapi/v3/trades)",
      "GetAggTrades (GET /fapi/v3/aggTrades)",
      "GetKlines (GET /fapi/v3/klines)",
      "GetIndexPriceKlines (GET /fapi/v3/indexPriceKlines)",
      "GetMarkPriceKlines (GET /fapi/v3/markPriceKlines)",
      "GetPremiumIndex (GET /fapi/v3/premiumIndex?symbol=...)",
      "GetFundingRate (GET /fapi/v3/fundingRate)",
      "GetTicker24hr (GET /fapi/v3/ticker/24hr?symbol=...)",
      "GetPriceTicker (GET /fapi/v3/ticker/price?symbol=...)",
      "GetBookTicker (GET /fapi/v3/ticker/bookTicker?symbol=...)",
      "GetIndexReferences (GET /fapi/v3/indexreferences)",
      "GetRemainingNotional (GET /fapi/v3/remainingOpenableNotionalValue)",
    ] {
      record_failure(
        failures,
        skipped,
        "skipped: active Futures symbol unavailable from GetExchangeInfo",
      );
    }
  }

  if let Some(resp) = run_call(
    failures,
    "GetAllPremiumIndexes (GET /fapi/v3/premiumIndex)",
    client.execute(&GetAllPremiumIndexes),
  ) {
    let hdrs = resp.headers().clone();
    check_cond(
      failures,
      "GetAllPremiumIndexes (GET /fapi/v3/premiumIndex)",
      !resp.into_body().is_empty(),
      "returned empty list",
    );
    pace_futures(10, Some(&hdrs));
  } else {
    pace_futures(10, None);
  }

  if let Some(resp) = run_call(
    failures,
    "GetFundingInfo (GET /fapi/v3/fundingInfo)",
    client.execute(&GetFundingInfo),
  ) {
    let hdrs = resp.headers().clone();
    check_cond(
      failures,
      "GetFundingInfo (GET /fapi/v3/fundingInfo)",
      !resp.into_body().is_empty(),
      "returned empty list",
    );
    pace_futures(10, Some(&hdrs));
  } else {
    pace_futures(10, None);
  }

  if let Some(resp) = run_call(
    failures,
    "GetAllPriceTickers (GET /fapi/v3/ticker/price)",
    client.execute(&GetAllPriceTickers),
  ) {
    let hdrs = resp.headers().clone();
    check_cond(
      failures,
      "GetAllPriceTickers (GET /fapi/v3/ticker/price)",
      !resp.into_body().is_empty(),
      "returned empty list",
    );
    pace_futures(2, Some(&hdrs));
  } else {
    pace_futures(2, None);
  }

  if let Some(resp) = run_call(
    failures,
    "GetAllBookTickers (GET /fapi/v3/ticker/bookTicker)",
    client.execute(&GetAllBookTickers),
  ) {
    let hdrs = resp.headers().clone();
    check_cond(
      failures,
      "GetAllBookTickers (GET /fapi/v3/ticker/bookTicker)",
      !resp.into_body().is_empty(),
      "returned empty list",
    );
    pace_futures(2, Some(&hdrs));
  } else {
    pace_futures(2, None);
  }

  // Mainnet serves ~800 asset logos; Testnet currently serves an empty JSON array (`[]`).
  if let Some(resp) = run_call(
    failures,
    "GetAllAssetLogos (GET /fapi/v3/common/asset/all-asset-logo)",
    client.execute(&GetAllAssetLogos),
  ) {
    let hdrs = resp.headers().clone();
    let logos = resp.into_body();
    if network == Network::Mainnet {
      check_cond(
        failures,
        "GetAllAssetLogos (GET /fapi/v3/common/asset/all-asset-logo)",
        !logos.is_empty() && logos.iter().all(|l| !l.logo_url().is_empty()),
        "returned empty logos or empty logoUrl on Mainnet",
      );
    }
    pace_futures(1, Some(&hdrs));
  } else {
    pace_futures(1, None);
  }
}

/// Exercises all 12 public Spot V3 REST read operations under `strict-serde`.
fn tier0_spot_public_reads(network: Network, client: &UreqHttpClient, failures: &mut Vec<String>) {
  if let Some(resp) = run_call(
    failures,
    "SpotPing (GET /api/v3/ping)",
    client.execute(&SpotPing),
  ) {
    let hdrs = resp.headers().clone();
    check_cond(
      failures,
      "SpotPing (GET /api/v3/ping)",
      resp.status().as_u16() == 200 && resp.into_body() == Empty,
      "expected HTTP 200 and Empty body",
    );
    pace_spot(1, Some(&hdrs));
  } else {
    pace_spot(1, None);
  }

  if let Some(resp) = run_call(
    failures,
    "GetSpotServerTime (GET /api/v3/time)",
    client.execute(&GetSpotServerTime),
  ) {
    let hdrs = resp.headers().clone();
    check_cond(
      failures,
      "GetSpotServerTime (GET /api/v3/time)",
      resp.into_body().server_time().as_millis() > 0,
      "server_time <= 0",
    );
    pace_spot(1, Some(&hdrs));
  } else {
    pace_spot(1, None);
  }

  let spot_info = run_call(
    failures,
    "GetSpotExchangeInfo (GET /api/v3/exchangeInfo)",
    client.execute(&GetSpotExchangeInfo::new()),
  )
  .map(|resp| {
    let hdrs = resp.headers().clone();
    let body = resp.into_body();
    check_cond(
      failures,
      "GetSpotExchangeInfo (GET /api/v3/exchangeInfo)",
      !body.symbols().is_empty(),
      "symbols empty",
    );
    pace_spot(10, Some(&hdrs));
    body
  });

  let all_spot_books = run_call(
    failures,
    "GetAllSpotBookTickers (GET /api/v3/ticker/bookTicker)",
    client.execute(&GetAllSpotBookTickers),
  )
  .map(|resp| {
    let hdrs = resp.headers().clone();
    let body = resp.into_body();
    check_cond(
      failures,
      "GetAllSpotBookTickers (GET /api/v3/ticker/bookTicker)",
      !body.is_empty(),
      "returned empty list",
    );
    pace_spot(2, Some(&hdrs));
    body
  });

  let all_spot_prices = run_call(
    failures,
    "GetAllSpotPriceTickers (GET /api/v3/ticker/price)",
    client.execute(&GetAllSpotPriceTickers),
  )
  .map(|resp| {
    let hdrs = resp.headers().clone();
    let body = resp.into_body();
    check_cond(
      failures,
      "GetAllSpotPriceTickers (GET /api/v3/ticker/price)",
      !body.is_empty(),
      "returned empty list",
    );
    pace_spot(2, Some(&hdrs));
    body
  });

  let discovered_spot = spot_info.as_ref().and_then(|info| {
    select_active_spot_market(info, all_spot_books.as_deref(), all_spot_prices.as_deref())
  });

  if let Some((sym, quote_asset)) = discovered_spot {
    eprintln!(
      "INFO [{network}] discovered active Spot market: symbol={sym} quote_asset={quote_asset}"
    );

    if let Some(resp) = run_call(
      failures,
      "GetSpotExchangeInfo (GET /api/v3/exchangeInfo?symbol=...)",
      client.execute(&GetSpotExchangeInfo::new().with_symbol(sym.clone())),
    ) {
      let hdrs = resp.headers().clone();
      check_cond(
        failures,
        "GetSpotExchangeInfo (GET /api/v3/exchangeInfo?symbol=...)",
        !resp.into_body().symbols().is_empty(),
        "filtered exchangeInfo returned empty symbols",
      );
      pace_spot(10, Some(&hdrs));
    } else {
      pace_spot(10, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetSpotDepth (GET /api/v3/depth)",
      client.execute(&GetSpotDepth::new(sym.clone()).with_limit(5)),
    ) {
      let hdrs = resp.headers().clone();
      let book = resp.into_body();
      check_cond(
        failures,
        "GetSpotDepth (GET /api/v3/depth)",
        book.last_update_id().get() > 0 && !book.bids().is_empty() && !book.asks().is_empty(),
        "empty book or zero last_update_id",
      );
      pace_spot(1, Some(&hdrs));
    } else {
      pace_spot(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetSpotTrades (GET /api/v3/trades)",
      client.execute(&GetSpotTrades::new(sym.clone()).with_limit(5)),
    ) {
      let hdrs = resp.headers().clone();
      let trades = resp.into_body();
      check_cond(
        failures,
        "GetSpotTrades (GET /api/v3/trades)",
        !trades.is_empty(),
        "returned empty spot trades",
      );
      pace_spot(1, Some(&hdrs));
    } else {
      pace_spot(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetSpotAggTrades (GET /api/v3/aggTrades)",
      client.execute(&GetSpotAggTrades::new(sym.clone()).with_limit(5)),
    ) {
      let hdrs = resp.headers().clone();
      check_cond(
        failures,
        "GetSpotAggTrades (GET /api/v3/aggTrades)",
        !resp.into_body().is_empty(),
        "returned empty spot aggTrades",
      );
      pace_spot(1, Some(&hdrs));
    } else {
      pace_spot(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetSpotKlines (GET /api/v3/klines)",
      client.execute(&GetSpotKlines::new(sym.clone(), KlineInterval::H1).with_limit(2)),
    ) {
      let hdrs = resp.headers().clone();
      check_cond(
        failures,
        "GetSpotKlines (GET /api/v3/klines)",
        !resp.into_body().is_empty(),
        "returned empty spot klines",
      );
      pace_spot(1, Some(&hdrs));
    } else {
      pace_spot(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetSpotPriceTicker (GET /api/v3/ticker/price?symbol=...)",
      client.execute(&GetSpotPriceTicker::new(sym.clone())),
    ) {
      let hdrs = resp.headers().clone();
      let pt = resp.into_body();
      check_cond(
        failures,
        "GetSpotPriceTicker (GET /api/v3/ticker/price?symbol=...)",
        pt.symbol() == &sym && pt.price().is_positive(),
        "symbol mismatch or non-positive price",
      );
      pace_spot(1, Some(&hdrs));
    } else {
      pace_spot(1, None);
    }

    if let Some(resp) = run_call(
      failures,
      "GetSpotBookTicker (GET /api/v3/ticker/bookTicker?symbol=...)",
      client.execute(&GetSpotBookTicker::new(sym)),
    ) {
      let hdrs = resp.headers().clone();
      check_cond(
        failures,
        "GetSpotBookTicker (GET /api/v3/ticker/bookTicker?symbol=...)",
        !resp.into_body().symbol().is_empty(),
        "empty symbol",
      );
      pace_spot(1, Some(&hdrs));
    } else {
      pace_spot(1, None);
    }

    // Mainnet supports EVM mainnet bridge chains (56 = BNB Chain); Testnet supports EVM testnet
    // bridge chains (97 = BNB Chain Testnet) and returns `{"code":-1000,"msg":"Unsupport token"}`
    // for mainnet chain IDs.
    let bridge_chain_id = match network {
      Network::Mainnet => ChainId::new(56),
      Network::Testnet => ChainId::new(97),
    };
    if let Some(resp) = run_call(
      failures,
      "EstimateWithdrawFee (GET /api/v3/aster/withdraw/estimateFee)",
      client.execute(&EstimateWithdrawFee::new(bridge_chain_id, quote_asset)),
    ) {
      let hdrs = resp.headers().clone();
      let est = resp.into_body();
      check_cond(
        failures,
        "EstimateWithdrawFee (GET /api/v3/aster/withdraw/estimateFee)",
        est.gas_cost().is_some() || est.gas_limit().is_some(),
        "neither gasCost nor gasLimit returned",
      );
      pace_spot(1, Some(&hdrs));
    } else {
      pace_spot(1, None);
    }
  } else {
    for skipped in [
      "GetSpotDepth (GET /api/v3/depth)",
      "GetSpotTrades (GET /api/v3/trades)",
      "GetSpotAggTrades (GET /api/v3/aggTrades)",
      "GetSpotKlines (GET /api/v3/klines)",
      "GetSpotPriceTicker (GET /api/v3/ticker/price?symbol=...)",
      "GetSpotBookTicker (GET /api/v3/ticker/bookTicker?symbol=...)",
      "EstimateWithdrawFee (GET /api/v3/aster/withdraw/estimateFee)",
    ] {
      record_failure(
        failures,
        skipped,
        "skipped: active Spot symbol unavailable from GetSpotExchangeInfo",
      );
    }
  }
}

#[test]
#[ignore = "hits live AsterDEX V3 Futures and Spot REST APIs; run via live-public.yml"]
fn tier0_public_rest_strict_serde() {
  let network = target_network();
  let client = live_http_client(network);
  let mut failures = Vec::new();

  tier0_futures_public_reads(network, &client, &mut failures);
  tier0_spot_public_reads(network, &client, &mut failures);

  finish_live_failures("tier0_public_rest_strict_serde", &failures);
}

#[cfg(feature = "reqwest")]
#[tokio::test]
#[ignore = "hits live AsterDEX V3 Futures and Spot REST APIs via reqwest; run via live-public.yml"]
async fn tier0_public_rest_strict_serde_async() {
  let network = target_network();
  let http_opts = HttpClientOptions::new()
    .with_connect_timeout(Duration::from_secs(10))
    .with_timeout(Duration::from_secs(20));
  let client = ReqwestHttpClient::from_options(&EndpointOptions::official(network), &http_opts)
    .expect("official AsterDEX endpoint options are valid");

  let mut failures = Vec::new();

  if let Some(resp) = run_call(
    &mut failures,
    "async Ping (GET /fapi/v3/ping)",
    client.execute(&Ping).await,
  ) {
    check_cond(
      &mut failures,
      "async Ping (GET /fapi/v3/ping)",
      resp.status().as_u16() == 200 && resp.into_body() == Empty,
      "expected HTTP 200 and Empty body",
    );
  }
  tokio::time::sleep(Duration::from_millis(FUTURES_MIN_PACE_MS)).await;

  if let Some(resp) = run_call(
    &mut failures,
    "async GetServerTime (GET /fapi/v3/time)",
    client.execute(&GetServerTime).await,
  ) {
    check_cond(
      &mut failures,
      "async GetServerTime (GET /fapi/v3/time)",
      resp.into_body().server_time().as_millis() > 0,
      "server_time <= 0",
    );
  }
  tokio::time::sleep(Duration::from_millis(FUTURES_MIN_PACE_MS)).await;

  if let Some(resp) = run_call(
    &mut failures,
    "async GetAllBookTickers (GET /fapi/v3/ticker/bookTicker)",
    client.execute(&GetAllBookTickers).await,
  ) {
    check_cond(
      &mut failures,
      "async GetAllBookTickers (GET /fapi/v3/ticker/bookTicker)",
      !resp.into_body().is_empty(),
      "returned empty list",
    );
  }
  tokio::time::sleep(Duration::from_millis(SPOT_MIN_PACE_MS)).await;

  if let Some(resp) = run_call(
    &mut failures,
    "async SpotPing (GET /api/v3/ping)",
    client.execute(&SpotPing).await,
  ) {
    check_cond(
      &mut failures,
      "async SpotPing (GET /api/v3/ping)",
      resp.status().as_u16() == 200 && resp.into_body() == Empty,
      "expected HTTP 200 and Empty body",
    );
  }
  tokio::time::sleep(Duration::from_millis(SPOT_MIN_PACE_MS)).await;

  if let Some(resp) = run_call(
    &mut failures,
    "async GetSpotServerTime (GET /api/v3/time)",
    client.execute(&GetSpotServerTime).await,
  ) {
    check_cond(
      &mut failures,
      "async GetSpotServerTime (GET /api/v3/time)",
      resp.into_body().server_time().as_millis() > 0,
      "server_time <= 0",
    );
  }
  tokio::time::sleep(Duration::from_millis(SPOT_MIN_PACE_MS)).await;

  if let Some(resp) = run_call(
    &mut failures,
    "async GetAllSpotBookTickers (GET /api/v3/ticker/bookTicker)",
    client.execute(&GetAllSpotBookTickers).await,
  ) {
    check_cond(
      &mut failures,
      "async GetAllSpotBookTickers (GET /api/v3/ticker/bookTicker)",
      !resp.into_body().is_empty(),
      "returned empty list",
    );
  }

  finish_live_failures("tier0_public_rest_strict_serde_async", &failures);
}

#[test]
#[ignore = "hits live AsterDEX V3 Futures WebSocket API; run via live-public.yml"]
fn tier0_public_ws_futures_strict_serde() {
  let network = target_network();
  let http = live_http_client(network);
  let sym = discover_active_futures_symbol(&http);

  // 1. Combined stream (`/stream`): subscribe, decode live market events, sync L2BookState, unsubscribe.
  let mut ws = TungsteniteWsClient::connect_default(&WsClientOptions::futures(network))
    .expect("Futures combined WS connect failed");

  let connected = ws
    .next_event(Some(Duration::from_secs(10)))
    .expect("read Connected event failed")
    .expect("timed out waiting for Connected");
  assert_eq!(connected, WsClientEvent::Protocol(WsEvent::Connected));

  let streams = vec![
    WsStreamName::book_ticker(&sym),
    WsStreamName::mark_price_1s(&sym),
    WsStreamName::diff_depth(&sym, Some(WsDepthSpeed::Ms100)),
    WsStreamName::kline(&sym, KlineInterval::M1),
    WsStreamName::mini_ticker(&sym),
  ];
  let sub_id = ws
    .subscribe(streams.clone())
    .expect("Futures SUBSCRIBE failed")
    .expect("SUBSCRIBE should allocate correlation id");

  let mut sub_acked = false;
  let mut seen_kinds = BTreeSet::new();
  let mut depth_buffer: Vec<WsDepthUpdate> = Vec::new();
  let mut book = L2BookState::new(sym.clone());
  let mut snapshot_applied = false;
  let mut sync_attempts = 0usize;
  let mut applied_deltas = 0usize;

  let deadline = Instant::now() + Duration::from_secs(25);
  while Instant::now() < deadline
    && (!sub_acked
      || !seen_kinds.contains("bookTicker")
      || !seen_kinds.contains("markPriceUpdate")
      || applied_deltas < 2)
  {
    let Some(ev) = ws
      .next_event(Some(Duration::from_secs(3)))
      .expect("Futures WS strict-serde decode failed")
    else {
      continue;
    };
    let Some(proto_ev) = ev.into_protocol() else {
      continue;
    };
    match proto_ev {
      WsEvent::ControlAck(ack) if ack.id() == Some(sub_id) => {
        sub_acked = true;
      }
      WsEvent::ServerError { id, error } => {
        panic!("unexpected Futures WS ServerError (id={id:?}): {error:?}");
      }
      WsEvent::CombinedMarketEvent { event, .. } => match *event {
        WsMarketEvent::BookTicker(_) => {
          seen_kinds.insert("bookTicker");
        }
        WsMarketEvent::MarkPrice(_) => {
          seen_kinds.insert("markPriceUpdate");
        }
        WsMarketEvent::Kline(_) => {
          seen_kinds.insert("kline");
        }
        WsMarketEvent::MiniTicker(_) => {
          seen_kinds.insert("24hrMiniTicker");
        }
        WsMarketEvent::DepthUpdate(delta) => {
          seen_kinds.insert("depthUpdate");
          if !snapshot_applied {
            depth_buffer.push(delta);
            if depth_buffer.len() >= 2 {
              sync_attempts += 1;
              let snap = http
                .execute(&GetDepth::new(sym.clone()).with_limit(50))
                .expect("GET /fapi/v3/depth snapshot failed")
                .into_body();
              book.apply_snapshot(&snap);
              let mut gap = None;
              for buffered in depth_buffer.drain(..) {
                match book.apply_futures_delta(&buffered) {
                  DepthApplyOutcome::Applied => applied_deltas += 1,
                  DepthApplyOutcome::IgnoredStale => {}
                  other => {
                    gap = Some(other);
                    break;
                  }
                }
              }
              if let Some(other) = gap {
                if sync_attempts >= 3 {
                  panic!(
                    "Futures L2BookState failed to sync after {sync_attempts} attempts: {other:?}"
                  );
                }
                book.reset();
                applied_deltas = 0;
                pace_futures(2, None);
              } else {
                snapshot_applied = true;
              }
            }
          } else {
            match book.apply_futures_delta(&delta) {
              DepthApplyOutcome::Applied => applied_deltas += 1,
              DepthApplyOutcome::IgnoredStale => {}
              other => {
                if sync_attempts < 3 {
                  // A REST snapshot can occasionally land slightly behind the first post-snapshot
                  // delta on a read replica; retry cleanly once from a fresh snapshot.
                  book.reset();
                  snapshot_applied = false;
                  applied_deltas = 0;
                  depth_buffer.clear();
                  depth_buffer.push(delta);
                  pace_futures(2, None);
                } else {
                  panic!("unexpected Futures L2BookState outcome on live delta: {other:?}");
                }
              }
            }
          }
        }
        _ => {}
      },
      _ => {}
    }
  }

  assert!(sub_acked, "did not receive Futures SUBSCRIBE ControlAck");
  assert_eq!(ws.session().confirmed_subscriptions().len(), streams.len());
  assert!(
    seen_kinds.contains("bookTicker"),
    "did not receive Futures bookTicker; seen={seen_kinds:?}"
  );
  assert!(
    seen_kinds.contains("markPriceUpdate"),
    "did not receive Futures markPriceUpdate; seen={seen_kinds:?}"
  );
  assert!(
    snapshot_applied && applied_deltas >= 2 && book.is_synced(),
    "Futures L2BookState did not sync cleanly (snapshot_applied={snapshot_applied}, applied_deltas={applied_deltas})"
  );
  assert!(book.best_bid().is_some() && book.best_ask().is_some());

  // Published WS control rate limit is 5 msg/s (200 ms/msg); wait >= 500 ms before UNSUBSCRIBE.
  thread::sleep(Duration::from_millis(500));
  let unsub_id = ws
    .unsubscribe(streams)
    .expect("Futures UNSUBSCRIBE failed")
    .expect("UNSUBSCRIBE should allocate correlation id");
  let mut unsub_acked = false;
  let unsub_deadline = Instant::now() + Duration::from_secs(10);
  while !unsub_acked && Instant::now() < unsub_deadline {
    if let Some(ev) = ws
      .next_event(Some(Duration::from_secs(2)))
      .expect("Futures WS decode failed awaiting UNSUBSCRIBE ack")
      && let Some(WsEvent::ControlAck(ack)) = ev.into_protocol()
      && ack.id() == Some(unsub_id)
    {
      unsub_acked = true;
    }
  }
  assert!(
    unsub_acked,
    "did not receive Futures UNSUBSCRIBE ControlAck"
  );
  ws.close().expect("Futures combined WS close failed");

  // 2. Raw single-stream (`/ws/<sym>@bookTicker`) verification.
  let raw_opts = WsClientOptions::futures(network).with_raw_stream(WsStreamName::book_ticker(&sym));
  let mut raw_ws =
    TungsteniteWsClient::connect_default(&raw_opts).expect("Futures raw WS connect failed");
  let mut raw_seen = false;
  let raw_deadline = Instant::now() + Duration::from_secs(15);
  while !raw_seen && Instant::now() < raw_deadline {
    if let Some(ev) = raw_ws
      .next_event(Some(Duration::from_secs(3)))
      .expect("Futures raw WS strict-serde decode failed")
      && let Some(WsEvent::MarketEvent(inner)) = ev.into_protocol()
      && inner.is_book_ticker()
    {
      raw_seen = true;
    }
  }
  assert!(raw_seen, "did not receive Futures raw bookTicker frame");
  raw_ws.close().expect("Futures raw WS close failed");
}

#[test]
#[ignore = "hits live AsterDEX V3 Spot WebSocket API; run via live-public.yml"]
fn tier0_public_ws_spot_strict_serde() {
  let network = target_network();
  let http = live_http_client(network);
  let sym = discover_active_spot_symbol(&http);

  // 1. Spot combined stream (`/stream`): subscribe, decode live market events, sync L2BookState, unsubscribe.
  let mut ws = TungsteniteWsClient::connect_default(&WsClientOptions::spot(network))
    .expect("Spot combined WS connect failed");

  let connected = ws
    .next_event(Some(Duration::from_secs(10)))
    .expect("read Spot Connected event failed")
    .expect("timed out waiting for Spot Connected");
  assert_eq!(connected, WsClientEvent::Protocol(WsEvent::Connected));

  let streams = vec![
    WsStreamName::book_ticker(&sym),
    WsStreamName::diff_depth(&sym, Some(WsDepthSpeed::Ms100)),
  ];
  let sub_id = ws
    .subscribe(streams.clone())
    .expect("Spot SUBSCRIBE failed")
    .expect("Spot SUBSCRIBE should allocate correlation id");

  let mut sub_acked = false;
  let mut seen_book_ticker = false;
  let mut depth_buffer: Vec<WsDepthUpdate> = Vec::new();
  let mut book = L2BookState::new(sym.clone());
  let mut snapshot_applied = false;
  let mut sync_attempts = 0usize;
  let mut applied_deltas = 0usize;

  let deadline = Instant::now() + Duration::from_secs(30);
  while Instant::now() < deadline && (!sub_acked || !seen_book_ticker || applied_deltas < 1) {
    let Some(ev) = ws
      .next_event(Some(Duration::from_secs(3)))
      .expect("Spot WS strict-serde decode failed")
    else {
      continue;
    };
    let Some(proto_ev) = ev.into_protocol() else {
      continue;
    };
    match proto_ev {
      WsEvent::ControlAck(ack) if ack.id() == Some(sub_id) => {
        sub_acked = true;
      }
      WsEvent::ServerError { id, error } => {
        panic!("unexpected Spot WS ServerError (id={id:?}): {error:?}");
      }
      WsEvent::CombinedMarketEvent { event, .. } => match *event {
        WsMarketEvent::BookTicker(_) => {
          seen_book_ticker = true;
        }
        WsMarketEvent::DepthUpdate(delta) => {
          if !snapshot_applied {
            depth_buffer.push(delta);
            sync_attempts += 1;
            let snap = http
              .execute(&GetSpotDepth::new(sym.clone()).with_limit(50))
              .expect("GET /api/v3/depth snapshot failed")
              .into_body();
            book.apply_snapshot(&snap);
            let mut gap = None;
            for buffered in depth_buffer.drain(..) {
              match book.apply_spot_delta(&buffered) {
                DepthApplyOutcome::Applied => applied_deltas += 1,
                DepthApplyOutcome::IgnoredStale => {}
                other => {
                  gap = Some(other);
                  break;
                }
              }
            }
            if let Some(other) = gap {
              if sync_attempts >= 3 {
                panic!(
                  "Spot L2BookState failed to sync for {sym} after {sync_attempts} attempts: {other:?}"
                );
              }
              book.reset();
              applied_deltas = 0;
              pace_spot(1, None);
            } else {
              snapshot_applied = true;
            }
          } else {
            match book.apply_spot_delta(&delta) {
              DepthApplyOutcome::Applied => applied_deltas += 1,
              DepthApplyOutcome::IgnoredStale => {}
              other => {
                if sync_attempts < 3 {
                  book.reset();
                  snapshot_applied = false;
                  applied_deltas = 0;
                  depth_buffer.clear();
                  depth_buffer.push(delta);
                  pace_spot(1, None);
                } else {
                  panic!("unexpected Spot L2BookState outcome on live delta for {sym}: {other:?}");
                }
              }
            }
          }
        }
        _ => {}
      },
      _ => {}
    }
  }

  assert!(sub_acked, "did not receive Spot SUBSCRIBE ControlAck");
  assert!(
    seen_book_ticker,
    "did not receive Spot combined bookTicker for {sym}"
  );
  assert!(
    snapshot_applied && applied_deltas >= 1 && book.is_synced(),
    "Spot L2BookState did not sync cleanly for {sym} (snapshot_applied={snapshot_applied}, applied_deltas={applied_deltas})"
  );
  assert!(book.best_bid().is_some() && book.best_ask().is_some());

  thread::sleep(Duration::from_millis(500));
  let unsub_id = ws
    .unsubscribe(streams)
    .expect("Spot UNSUBSCRIBE failed")
    .expect("Spot UNSUBSCRIBE should allocate correlation id");
  let mut unsub_acked = false;
  let unsub_deadline = Instant::now() + Duration::from_secs(10);
  while !unsub_acked && Instant::now() < unsub_deadline {
    if let Some(ev) = ws
      .next_event(Some(Duration::from_secs(2)))
      .expect("Spot WS decode failed awaiting UNSUBSCRIBE ack")
      && let Some(WsEvent::ControlAck(ack)) = ev.into_protocol()
      && ack.id() == Some(unsub_id)
    {
      unsub_acked = true;
    }
  }
  assert!(unsub_acked, "did not receive Spot UNSUBSCRIBE ControlAck");
  ws.close().expect("Spot combined WS close failed");

  // 2. Spot raw single-stream (`/ws/<sym>@bookTicker`) verification.
  let raw_opts = WsClientOptions::spot(network).with_raw_stream(WsStreamName::book_ticker(&sym));
  let mut raw_ws =
    TungsteniteWsClient::connect_default(&raw_opts).expect("Spot raw WS connect failed");
  let mut raw_seen = false;
  let raw_deadline = Instant::now() + Duration::from_secs(20);
  while !raw_seen && Instant::now() < raw_deadline {
    if let Some(ev) = raw_ws
      .next_event(Some(Duration::from_secs(3)))
      .expect("Spot raw WS strict-serde decode failed")
      && let Some(WsEvent::MarketEvent(inner)) = ev.into_protocol()
      && inner.is_book_ticker()
    {
      raw_seen = true;
    }
  }
  assert!(raw_seen, "did not receive Spot raw bookTicker frame");
  raw_ws.close().expect("Spot raw WS close failed");
}

#[cfg(feature = "tokio-tungstenite")]
#[tokio::test]
#[ignore = "hits live AsterDEX V3 Futures and Spot WebSocket APIs via tokio-tungstenite; run via live-public.yml"]
async fn tier0_public_ws_async_strict_serde() {
  let network = target_network();
  let (futures_sym, spot_sym) = tokio::task::spawn_blocking(move || {
    let http = live_http_client(network);
    (
      discover_active_futures_symbol(&http),
      discover_active_spot_symbol(&http),
    )
  })
  .await
  .expect("blocking symbol discovery task panicked");

  // 1. Async Futures combined stream.
  let mut f_ws = TokioTungsteniteWsClient::connect_default(&WsClientOptions::futures(network))
    .await
    .expect("async Futures WS connect failed");
  let connected = tokio::time::timeout(Duration::from_secs(10), f_ws.next_event())
    .await
    .expect("timed out waiting for async Futures Connected")
    .expect("async Futures Connected read failed");
  assert_eq!(connected, WsClientEvent::Protocol(WsEvent::Connected));

  let f_streams = vec![
    WsStreamName::book_ticker(&futures_sym),
    WsStreamName::mark_price_1s(&futures_sym),
  ];
  let f_sub_id = f_ws
    .subscribe(f_streams.clone())
    .await
    .expect("async Futures SUBSCRIBE failed")
    .expect("async Futures SUBSCRIBE should allocate id");

  let mut f_acked = false;
  let mut f_event = false;
  let f_deadline = tokio::time::Instant::now() + Duration::from_secs(20);
  while (!f_acked || !f_event) && tokio::time::Instant::now() < f_deadline {
    let remaining = f_deadline.saturating_duration_since(tokio::time::Instant::now());
    let ev = tokio::time::timeout(remaining, f_ws.next_event())
      .await
      .expect("timed out waiting for async Futures WS event")
      .expect("async Futures WS strict-serde decode failed");
    match ev.into_protocol() {
      Some(WsEvent::ControlAck(ack)) if ack.id() == Some(f_sub_id) => f_acked = true,
      Some(WsEvent::CombinedMarketEvent { .. }) => f_event = true,
      Some(WsEvent::ServerError { id, error }) => {
        panic!("unexpected async Futures ServerError (id={id:?}): {error:?}");
      }
      _ => {}
    }
  }
  assert!(
    f_acked && f_event,
    "async Futures WS incomplete (acked={f_acked}, event={f_event})"
  );

  tokio::time::sleep(Duration::from_millis(500)).await;
  let f_unsub_id = f_ws
    .unsubscribe(f_streams)
    .await
    .expect("async Futures UNSUBSCRIBE failed")
    .expect("async Futures UNSUBSCRIBE should allocate id");
  let mut f_unsub_acked = false;
  let f_unsub_deadline = tokio::time::Instant::now() + Duration::from_secs(10);
  while !f_unsub_acked && tokio::time::Instant::now() < f_unsub_deadline {
    let remaining = f_unsub_deadline.saturating_duration_since(tokio::time::Instant::now());
    if let Ok(Ok(ev)) = tokio::time::timeout(remaining, f_ws.next_event()).await
      && let Some(WsEvent::ControlAck(ack)) = ev.into_protocol()
      && ack.id() == Some(f_unsub_id)
    {
      f_unsub_acked = true;
    }
  }
  assert!(
    f_unsub_acked,
    "did not receive async Futures UNSUBSCRIBE ControlAck"
  );
  f_ws.close().await.expect("async Futures WS close failed");

  // 2. Async Spot combined stream.
  let mut s_ws = TokioTungsteniteWsClient::connect_default(&WsClientOptions::spot(network))
    .await
    .expect("async Spot WS connect failed");
  let s_connected = tokio::time::timeout(Duration::from_secs(10), s_ws.next_event())
    .await
    .expect("timed out waiting for async Spot Connected")
    .expect("async Spot Connected read failed");
  assert_eq!(s_connected, WsClientEvent::Protocol(WsEvent::Connected));

  let s_streams = vec![WsStreamName::book_ticker(&spot_sym)];
  let s_sub_id = s_ws
    .subscribe(s_streams.clone())
    .await
    .expect("async Spot SUBSCRIBE failed")
    .expect("async Spot SUBSCRIBE should allocate id");

  let mut s_acked = false;
  let mut s_event = false;
  let s_deadline = tokio::time::Instant::now() + Duration::from_secs(20);
  while (!s_acked || !s_event) && tokio::time::Instant::now() < s_deadline {
    let remaining = s_deadline.saturating_duration_since(tokio::time::Instant::now());
    let ev = tokio::time::timeout(remaining, s_ws.next_event())
      .await
      .expect("timed out waiting for async Spot WS event")
      .expect("async Spot WS strict-serde decode failed");
    match ev.into_protocol() {
      Some(WsEvent::ControlAck(ack)) if ack.id() == Some(s_sub_id) => s_acked = true,
      Some(WsEvent::CombinedMarketEvent { .. }) => s_event = true,
      Some(WsEvent::ServerError { id, error }) => {
        panic!("unexpected async Spot ServerError (id={id:?}): {error:?}");
      }
      _ => {}
    }
  }
  assert!(
    s_acked && s_event,
    "async Spot WS incomplete (acked={s_acked}, event={s_event})"
  );

  tokio::time::sleep(Duration::from_millis(500)).await;
  let s_unsub_id = s_ws
    .unsubscribe(s_streams)
    .await
    .expect("async Spot UNSUBSCRIBE failed")
    .expect("async Spot UNSUBSCRIBE should allocate id");
  let mut s_unsub_acked = false;
  let s_unsub_deadline = tokio::time::Instant::now() + Duration::from_secs(10);
  while !s_unsub_acked && tokio::time::Instant::now() < s_unsub_deadline {
    let remaining = s_unsub_deadline.saturating_duration_since(tokio::time::Instant::now());
    if let Ok(Ok(ev)) = tokio::time::timeout(remaining, s_ws.next_event()).await
      && let Some(WsEvent::ControlAck(ack)) = ev.into_protocol()
      && ack.id() == Some(s_unsub_id)
    {
      s_unsub_acked = true;
    }
  }
  assert!(
    s_unsub_acked,
    "did not receive async Spot UNSUBSCRIBE ControlAck"
  );
  s_ws.close().await.expect("async Spot WS close failed");
}
