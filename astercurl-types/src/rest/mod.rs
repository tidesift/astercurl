//! AsterDEX V3 REST wire models for Futures (`/fapi/v3/*`), Aster Code Builder, Spot
//! (`/api/v3/*`), and Aster Chain (`/aster-chain/v3/*`).

/// Futures V3 (`/fapi/v3/*`) market data, trading, Chase, Strategy, Guarded Cancel, MMP, and
/// account models.
pub mod futures;

/// Aster Code Builder authorizations, fee parameters, agent lifecycle, and builder reporting
/// suite models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod builder;

/// Spot V3 (`/api/v3/*`) exchange info, symbol filters, orders, and account models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod spot;

/// Aster Chain (`/aster-chain/v3/*`) account privacy, L1 transfers, batch transfers, staking,
/// and withdrawal fee estimation models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod chain;
