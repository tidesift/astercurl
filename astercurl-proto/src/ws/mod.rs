//! Transport-blind AsterDEX V3 WebSocket session state machine and L2 order book synchronization.

/// Deterministic L2 order book synchronization for AsterDEX Futures (`pu == prev.u`) and Spot.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod book;
/// Sans-I/O WebSocket session state machine (heartbeat, replay, listenKey keepalive, 24h rollover).
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod session;

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use book::{DepthApplyOutcome, L2BookState};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use session::{WsEvent, WsOutbound, WsSession, WsSessionConfig};
pub use tidecurl_utils::{HeartbeatAction, HeartbeatConfig, HeartbeatTracker};
