//! AsterDEX V3 environments, canonical REST/WebSocket hosts, EIP-712 domain constants, and
//! rate-limit/session timing parameters.

use core::fmt;

use astercurl_types::{ASTER_MAINNET_CHAIN_ID, ASTER_TESTNET_CHAIN_ID, ChainId};
use vitrina::View;

/// Canonical Mainnet Futures V3 REST base URL.
pub const MAINNET_FUTURES_REST_URL: &str = "https://fapi.asterdex.com";

/// Canonical Mainnet Spot V3 REST base URL.
pub const MAINNET_SPOT_REST_URL: &str = "https://sapi.asterdex.com";

/// Canonical Mainnet Aster Chain V3 REST base URL.
pub const MAINNET_CHAIN_REST_URL: &str = "https://chainapi.asterdex.com";

/// Canonical Mainnet Futures WebSocket base URL.
pub const MAINNET_FUTURES_WS_URL: &str = "wss://fstream.asterdex.com";

/// Canonical Mainnet Spot WebSocket base URL.
pub const MAINNET_SPOT_WS_URL: &str = "wss://sstream.asterdex.com";

/// Canonical Testnet Futures V3 REST base URL.
pub const TESTNET_FUTURES_REST_URL: &str = "https://fapi.asterdex-testnet.com";

/// Canonical Testnet Spot V3 REST base URL.
pub const TESTNET_SPOT_REST_URL: &str = "https://sapi.asterdex-testnet.com";

/// Canonical Testnet Aster Chain V3 REST base URL.
pub const TESTNET_CHAIN_REST_URL: &str = "https://chainapi.asterdex-testnet.com";

/// Canonical Testnet Futures WebSocket base URL.
pub const TESTNET_FUTURES_WS_URL: &str = "wss://fstream.asterdex-testnet.com";

/// Canonical Testnet Spot WebSocket base URL.
pub const TESTNET_SPOT_WS_URL: &str = "wss://sstream.asterdex-testnet.com";

/// EIP-712 domain name for AsterDEX V3 signed agent transactions (`"AsterSignTransaction"`).
pub const EIP712_DOMAIN_NAME: &str = "AsterSignTransaction";

/// EIP-712 domain version for AsterDEX V3 signed agent transactions (`"1"`).
pub const EIP712_DOMAIN_VERSION: &str = "1";

/// EIP-712 primary type for AsterDEX V3 signed agent transactions (`"Message"`).
pub const EIP712_PRIMARY_TYPE: &str = "Message";

/// Response header reporting consumed 1-minute request weight (`x-mbx-used-weight-1m`).
pub const X_MBX_USED_WEIGHT_1M_HEADER: &str = "x-mbx-used-weight-1m";

/// Response header reporting 10-second order count (`x-mbx-order-count-10s`).
pub const X_MBX_ORDER_COUNT_10S_HEADER: &str = "x-mbx-order-count-10s";

/// Response header reporting 1-minute order count (`x-mbx-order-count-1m`).
pub const X_MBX_ORDER_COUNT_1M_HEADER: &str = "x-mbx-order-count-1m";

/// Standard HTTP `retry-after` header name.
pub const RETRY_AFTER_HEADER: &str = "retry-after";

/// Default Futures V3 1-minute IP/account request weight budget (`2400`).
pub const DEFAULT_FUTURES_WEIGHT_PER_MIN: u32 = 2_400;

/// Default Spot V3 1-minute IP/account request weight budget (`6000`).
pub const DEFAULT_SPOT_WEIGHT_PER_MIN: u32 = 6_000;

/// Sliding rate-limit window duration in milliseconds (`60_000` ms = 1 minute).
pub const DEFAULT_RATE_LIMIT_WINDOW_MS: u64 = 60_000;

/// Maximum number of order legs permitted in a single `POST /fapi/v3/batchOrders` call (`5`).
pub const MAX_BATCH_ORDERS: usize = 5;

/// Maximum server clock drift tolerated for V3 microsecond nonces (`60_000` ms = ±60 s).
pub const NONCE_DRIFT_WINDOW_MS: i64 = 60_000;

/// Number of recent nonces retained per agent address by AsterDEX's anti-replay cache (`100`).
pub const MAX_TRACKED_NONCES: usize = 100;

/// User data stream `listenKey` time-to-live in milliseconds (`3_600_000` ms = 60 minutes).
pub const LISTEN_KEY_TTL_MS: u64 = 3_600_000;

/// Recommended `PUT /fapi/v3/listenKey` keepalive cadence in milliseconds (`1_800_000` ms = 30 min).
pub const LISTEN_KEY_KEEPALIVE_INTERVAL_MS: u64 = 1_800_000;

/// Maximum WebSocket connection lifetime enforced by AsterDEX (`86_400_000` ms = 24 hours).
pub const WS_MAX_CONNECTION_LIFETIME_MS: u64 = 86_400_000;

/// Target AsterDEX deployment environment.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
pub enum Network {
  /// Production AsterDEX mainnet (`chainId = 1666`).
  #[default]
  #[view(str = "mainnet")]
  Mainnet,
  /// Public AsterDEX testnet (`chainId = 714`).
  #[view(str = "testnet")]
  Testnet,
}

impl Network {
  /// Returns the Aster Chain EIP-712 `chainId` (`1666` for mainnet, `714` for testnet).
  #[inline]
  pub const fn chain_id(self) -> ChainId {
    match self {
      Self::Mainnet => ASTER_MAINNET_CHAIN_ID,
      Self::Testnet => ASTER_TESTNET_CHAIN_ID,
    }
  }

  /// Returns the canonical base URL for `host` on this network.
  #[inline]
  pub const fn base_url(self, host: EndpointHost) -> &'static str {
    match (self, host) {
      (Self::Mainnet, EndpointHost::FuturesRest) => MAINNET_FUTURES_REST_URL,
      (Self::Mainnet, EndpointHost::SpotRest) => MAINNET_SPOT_REST_URL,
      (Self::Mainnet, EndpointHost::ChainRest) => MAINNET_CHAIN_REST_URL,
      (Self::Mainnet, EndpointHost::FuturesWs) => MAINNET_FUTURES_WS_URL,
      (Self::Mainnet, EndpointHost::SpotWs) => MAINNET_SPOT_WS_URL,
      (Self::Testnet, EndpointHost::FuturesRest) => TESTNET_FUTURES_REST_URL,
      (Self::Testnet, EndpointHost::SpotRest) => TESTNET_SPOT_REST_URL,
      (Self::Testnet, EndpointHost::ChainRest) => TESTNET_CHAIN_REST_URL,
      (Self::Testnet, EndpointHost::FuturesWs) => TESTNET_FUTURES_WS_URL,
      (Self::Testnet, EndpointHost::SpotWs) => TESTNET_SPOT_WS_URL,
    }
  }
}

impl fmt::Display for Network {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.as_str())
  }
}

/// Logical AsterDEX service host targeted by a REST operation or WebSocket session.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum EndpointHost {
  /// Futures V3 REST host (`fapi.asterdex.com` -> `/fapi/v3/*`).
  #[view(str = "futures-rest")]
  FuturesRest,
  /// Spot V3 REST host (`sapi.asterdex.com` -> `/api/v3/*`).
  #[view(str = "spot-rest")]
  SpotRest,
  /// Aster Chain V3 REST host (`chainapi.asterdex.com` -> `/aster-chain/v3/*`).
  #[view(str = "chain-rest")]
  ChainRest,
  /// Futures WebSocket stream host (`fstream.asterdex.com`).
  #[view(str = "futures-ws")]
  FuturesWs,
  /// Spot WebSocket stream host (`sstream.asterdex.com`).
  #[view(str = "spot-ws")]
  SpotWs,
}

impl fmt::Display for EndpointHost {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.as_str())
  }
}
