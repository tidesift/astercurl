//! AsterDEX `X-MBX-*` response header parsing and sliding-window request weight budget built on
//! `tidecurl_utils::SlidingWindowBudget`.

use core::time::Duration;

use tidecurl_utils::parse_retry_after_secs;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::{SlidingWindowBudget, SlidingWindowConfig};
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::network::{
  DEFAULT_FUTURES_WEIGHT_PER_MIN, DEFAULT_RATE_LIMIT_WINDOW_MS, DEFAULT_SPOT_WEIGHT_PER_MIN,
};
use crate::network::{
  RETRY_AFTER_HEADER, X_MBX_ORDER_COUNT_1M_HEADER, X_MBX_ORDER_COUNT_10S_HEADER,
  X_MBX_USED_WEIGHT_1M_HEADER,
};

/// Parsed AsterDEX V3 rate-limit response headers (`X-MBX-USED-WEIGHT-1M`,
/// `X-MBX-ORDER-COUNT-10S`, `X-MBX-ORDER-COUNT-1M`, `Retry-After`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, get(const, attrs(inline)))]
pub struct AsterResponseHeaders {
  /// Server-reported 1-minute cumulative request weight (`x-mbx-used-weight-1m`).
  used_weight_1m: Option<u32>,
  /// Server-reported 10-second order count (`x-mbx-order-count-10s`).
  order_count_10s: Option<u32>,
  /// Server-reported 1-minute order count (`x-mbx-order-count-1m`).
  order_count_1m: Option<u32>,
  /// Optional retry-after backoff duration from HTTP `429` or `418` responses.
  retry_after: Option<Duration>,
}

impl AsterResponseHeaders {
  /// Parses AsterDEX rate-limit headers from any `(name, value)` iterator using ASCII
  /// case-insensitive header name matching.
  pub fn parse<I, K, V>(headers: I) -> Self
  where
    I: IntoIterator<Item = (K, V)>,
    K: AsRef<str>,
    V: AsRef<str>,
  {
    let mut out = Self::default();
    for (name, value) in headers {
      let key = name.as_ref();
      let val = value.as_ref().trim();
      if key.eq_ignore_ascii_case(X_MBX_USED_WEIGHT_1M_HEADER) {
        out.used_weight_1m = val.parse::<u32>().ok();
      } else if key.eq_ignore_ascii_case(X_MBX_ORDER_COUNT_10S_HEADER) {
        out.order_count_10s = val.parse::<u32>().ok();
      } else if key.eq_ignore_ascii_case(X_MBX_ORDER_COUNT_1M_HEADER) {
        out.order_count_1m = val.parse::<u32>().ok();
      } else if key.eq_ignore_ascii_case(RETRY_AFTER_HEADER) {
        out.retry_after = parse_retry_after_secs(val);
      }
    }
    out
  }
}

/// Deterministic sliding-window weight rate-limit budget for AsterDEX V3 REST endpoints.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimitBudget {
  inner: SlidingWindowBudget,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl RateLimitBudget {
  /// Creates a [`RateLimitBudget`] with a custom [`SlidingWindowConfig`].
  #[inline]
  pub const fn new(config: SlidingWindowConfig) -> Self {
    Self {
      inner: SlidingWindowBudget::new(config),
    }
  }

  /// Creates a [`RateLimitBudget`] configured for AsterDEX Futures V3 (`2400` weight / 60 s).
  #[inline]
  pub const fn futures_default() -> Self {
    Self::new(SlidingWindowConfig::new(
      DEFAULT_FUTURES_WEIGHT_PER_MIN,
      DEFAULT_RATE_LIMIT_WINDOW_MS,
    ))
  }

  /// Creates a [`RateLimitBudget`] configured for AsterDEX Spot V3 (`6000` weight / 60 s).
  #[inline]
  pub const fn spot_default() -> Self {
    Self::new(SlidingWindowConfig::new(
      DEFAULT_SPOT_WEIGHT_PER_MIN,
      DEFAULT_RATE_LIMIT_WINDOW_MS,
    ))
  }

  /// Returns the active [`SlidingWindowConfig`].
  #[inline]
  pub const fn config(&self) -> SlidingWindowConfig {
    self.inner.config()
  }

  /// Returns the currently used weight in the active window at `now_ms`.
  #[inline]
  pub fn used(&mut self, now_ms: u64) -> u32 {
    self.inner.used(now_ms)
  }

  /// Returns the remaining available weight at `now_ms`.
  #[inline]
  pub fn remaining(&mut self, now_ms: u64) -> u32 {
    self.inner.remaining(now_ms)
  }

  /// Returns `true` if `weight` units can be acquired immediately at `now_ms`.
  #[inline]
  pub fn can_acquire(&mut self, now_ms: u64, weight: u32) -> bool {
    self.inner.can_acquire(now_ms, weight)
  }

  /// Returns `None` if `weight` is immediately available, or `Some(wait)` otherwise.
  #[inline]
  pub fn retry_after(&mut self, now_ms: u64, weight: u32) -> Option<Duration> {
    self.inner.retry_after(now_ms, weight)
  }

  /// Attempts to consume `weight` units at `now_ms`.
  #[inline]
  pub fn try_acquire(&mut self, now_ms: u64, weight: u32) -> Result<(), Duration> {
    self.inner.try_acquire(now_ms, weight)
  }

  /// Reconciles local budget accounting with authoritative `X-MBX-USED-WEIGHT-1M` and
  /// `Retry-After` response headers at `now_ms`.
  pub fn sync_from_headers(&mut self, now_ms: u64, headers: &AsterResponseHeaders) {
    if let Some(retry) = headers.retry_after() {
      self.inner.block_for_secs(now_ms, retry.as_secs());
    }
    if let Some(server_used) = headers.used_weight_1m() {
      let max = self.inner.config().max_weight();
      let remaining = max.saturating_sub(server_used);
      self
        .inner
        .reconcile_server_remaining(now_ms, remaining, None);
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Default for RateLimitBudget {
  #[inline]
  fn default() -> Self {
    Self::futures_default()
  }
}
