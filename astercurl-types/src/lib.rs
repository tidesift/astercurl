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

#[cfg(any(feature = "std", feature = "alloc"))]
#[inline]
pub(crate) fn utf8_from_string(s: std::string::String) -> packvec::Utf8Bytes {
  #[cfg(target_has_atomic = "ptr")]
  {
    packvec::Utf8Bytes::from(s)
  }
  #[cfg(not(target_has_atomic = "ptr"))]
  {
    packvec::Utf8Bytes::copy_from_str(s.as_str())
  }
}

#[macro_use]
mod macros;

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod utils;

/// Exact base-10 decimal seam for AsterDEX V3 wire values.
pub mod decimal;

/// Closed and open protocol enumerations for AsterDEX V3 REST and WebSocket APIs.
pub mod enums;

/// Negative integer error codes, API error payloads, empty placeholder, and parse/validation errors.
pub mod error;

/// Strongly-typed AsterDEX V3 identifiers, nonces, timestamps, and EVM/Solana wallet primitives.
pub mod ids;

/// REST V3 request and response wire models (Futures, Aster Code Builder, Spot, and Aster Chain).
pub mod rest;

/// WebSocket stream names, subscription control RPC frames, combined envelopes, and market/user
/// events.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod ws;

pub use decimal::Decimal;
pub use enums::{
  AccountPrivacyStatus, AsterChainNetwork, ChaseOffsetType, ChaseQuantityUnit, KlineInterval,
  MarginType, NewOrderRespType, OrderSide, PegPriceType, PositionSide, RateLimitInterval, StpMode,
  StrategyType, WalletTransferKind, WorkingType, WsControlMethod,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use enums::{
  AccountUpdateReason, BatchTransferStatus, ContractType, ExecutionType, IncomeType, OrderStatus,
  OrderType, RateLimitType, SymbolStatus, TimeInForce,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use error::ApiError;
pub use error::{
  Empty, ErrorCode, InvalidBuilderFeeError, InvalidClientOrderIdError, InvalidClientTranIdError,
  InvalidEvmAddressError, InvalidNonceWindowError, InvalidWalletAddressError, ParseDecimalError,
  ParseEnumError,
};
pub use ids::{
  ASTER_MAINNET_CHAIN_ID, ASTER_TESTNET_CHAIN_ID, AggTradeId, ChainId, MAX_NONCE_WINDOW_MS,
  MIN_NONCE_WINDOW_MS, NonceUs, NonceWindow, OrderId, TimestampMs, TradeId, UpdateId,
  ZERO_EVM_ADDRESS,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use ids::{Asset, ClientOrderId, ClientTranId, EvmAddress, ListenKey, Symbol, WalletAddress};
pub use packvec::{ThinVec, Utf8Bytes};

#[cfg(test)]
mod tests;
