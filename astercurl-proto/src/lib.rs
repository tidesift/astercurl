#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, allow(unused_attributes))]
#![deny(missing_docs)]

#[cfg(all(not(feature = "std"), not(test), feature = "alloc"))]
extern crate alloc as std;

#[cfg(all(not(feature = "std"), test))]
#[allow(unused_extern_crates, reason = "unit tests use std in no_std builds")]
extern crate std;

/// The version of this crate, as `Cargo.toml` declares it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Pure AsterDEX V3 wire data models.
pub use astercurl_types as types;

/// Zero-crypto two-phase EIP-712 agent and main-wallet signing seams plus microsecond nonce
/// tracking.
pub mod auth;
/// Validated multi-host REST and WebSocket endpoint configuration.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod endpoints;
/// Protocol encoding, decoding, signing, endpoint validation, and WebSocket errors.
pub mod error;
/// Transport-blind AsterDEX V3 REST operations (Futures, Builder, Spot, and Aster Chain).
pub mod http;
/// Canonical AsterDEX Mainnet/Testnet environments, service hosts, EIP-712 constants, and timing
/// limits.
pub mod network;
/// `X-MBX-*` response header parsing and deterministic sliding-window request weight budgets.
pub mod rate_limit;
/// Transport-blind AsterDEX V3 WebSocket session state machine and L2 order book synchronization.
pub mod ws;

pub use auth::MainWalletAction;
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use auth::{
  AgentCredentials, AgentSigner, Eip712Domain, MainWalletSigner, NonceTracker, SignatureHex,
  V3SignPayload, build_canonical_v3_msg, sign_agent_request,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use endpoints::{EndpointOptions, Endpoints};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use error::{ApiErrorResponse, DecodeError, WsProtocolError};
pub use error::{EncodeError, EndpointConfigError, EndpointUrlField, SigningError};
pub use http::{AuthRequirement, HttpMethod};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use http::{DefaultJsonCodec, HttpOperation, JsonCodec, SerdeJson};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use http::{EncodedBody, EncodedRequest, QueryBuilder};
pub use network::{EndpointHost, Network};
pub use rate_limit::AsterResponseHeaders;
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use rate_limit::RateLimitBudget;
pub use tidecurl_utils::{ClockOffsetTracker, SlidingWindowConfig};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use ws::{DepthApplyOutcome, L2BookState};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use ws::{WsEvent, WsOutbound, WsSession, WsSessionConfig};

#[cfg(test)]
mod tests;
