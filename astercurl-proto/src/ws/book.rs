//! Deterministic AsterDEX L2 order book state built on `tidecurl_utils::L2Book` with Futures
//! `pu == prev.u` chaining and Spot contiguous sequence synchronization.

use std::vec::Vec;

use astercurl_types::{Decimal, Symbol, UpdateId, rest::futures::OrderBook, ws::WsDepthUpdate};
use tidecurl_utils::L2Book;
use vitrina::View;

/// Result of applying a snapshot or incremental [`WsDepthUpdate`] onto [`L2BookState`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, is(attrs(inline)))]
pub enum DepthApplyOutcome {
  /// Snapshot or chained delta updated the local L2 book.
  Applied,
  /// Delta preceded or duplicated the current snapshot/book sequence and was safely ignored.
  IgnoredStale,
  /// Snapshot or delta names a different symbol and was ignored without changing the book.
  #[view(skip(is))]
  IgnoredSymbol,
  /// Sequence discontinuity detected; caller must reset and re-fetch a fresh REST depth snapshot.
  SequenceGap {
    /// Expected predecessor update ID (`prev.u`).
    expected_prev_u: UpdateId,
    /// Received `pu` chaining identifier (or `None` on Spot feeds without `pu`).
    received_pu: Option<UpdateId>,
  },
  /// No REST depth snapshot has been applied yet; buffer or fetch snapshot before applying deltas.
  AwaitingSnapshot,
}

/// Deterministic local L2 order book state for an AsterDEX Futures or Spot symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct L2BookState {
  symbol: Symbol,
  book: L2Book<Decimal, Decimal>,
  last_update_id: Option<UpdateId>,
  synced_first_delta: bool,
}

impl L2BookState {
  /// Creates an unsynchronized [`L2BookState`] for `symbol`.
  #[inline]
  pub const fn new(symbol: Symbol) -> Self {
    Self {
      symbol,
      book: L2Book::new(),
      last_update_id: None,
      synced_first_delta: false,
    }
  }

  /// Returns the symbol tracked by this book.
  #[inline]
  pub const fn symbol(&self) -> &Symbol {
    &self.symbol
  }

  /// Returns a shared reference to the underlying [`L2Book`].
  #[inline]
  pub const fn book(&self) -> &L2Book<Decimal, Decimal> {
    &self.book
  }

  /// Returns the last applied depth `UpdateId`, or `None` before snapshot initialization or after
  /// a sequence gap reset.
  #[inline]
  pub const fn last_update_id(&self) -> Option<UpdateId> {
    self.last_update_id
  }

  /// Returns `true` if a snapshot has been applied and no unrecovered sequence gap has occurred.
  #[inline]
  pub const fn is_synced(&self) -> bool {
    self.last_update_id.is_some()
  }

  /// Clears all levels and resets synchronization state.
  #[inline]
  pub fn reset(&mut self) {
    self.book.clear();
    self.last_update_id = None;
    self.synced_first_delta = false;
  }

  /// Replaces the local book with a REST depth snapshot.
  ///
  /// A mismatched labeled symbol returns [`DepthApplyOutcome::IgnoredSymbol`] without changing the
  /// book. The caller must route snapshots that do not contain a symbol to the correct book.
  pub fn apply_snapshot(&mut self, snapshot: &OrderBook) -> DepthApplyOutcome {
    if snapshot
      .symbol()
      .is_some_and(|symbol| !symbol.as_str().eq_ignore_ascii_case(self.symbol.as_str()))
    {
      return DepthApplyOutcome::IgnoredSymbol;
    }
    self.book.replace_snapshot(
      snapshot.bids().iter().map(|&[price, qty]| (price, qty)),
      snapshot.asks().iter().map(|&[price, qty]| (price, qty)),
      |qty| qty.is_positive(),
    );
    self.last_update_id = Some(snapshot.last_update_id());
    self.synced_first_delta = false;
    DepthApplyOutcome::Applied
  }

  /// Applies an AsterDEX Futures V3 incremental [`WsDepthUpdate`].
  ///
  /// Enforces the AsterDEX Futures synchronization contract:
  /// 1. Deltas with `u <= last_update_id` are stale and ignored.
  /// 2. The first post-snapshot delta bridges the snapshot when `U <= last_update_id + 1 <= u`
  ///    or when `pu == last_update_id < u` (which permits global update IDs to advance on other
  ///    symbols).
  /// 3. Every subsequent delta must satisfy `pu == prev.u` ([`WsDepthUpdate::chains_after`]).
  ///
  /// On a sequence gap, the book is cleared and reset so stale liquidity can never be served.
  pub fn apply_futures_delta(&mut self, delta: &WsDepthUpdate) -> DepthApplyOutcome {
    if !delta
      .symbol()
      .as_str()
      .eq_ignore_ascii_case(self.symbol.as_str())
    {
      return DepthApplyOutcome::IgnoredSymbol;
    }
    let Some(prev) = self.last_update_id else {
      return DepthApplyOutcome::AwaitingSnapshot;
    };
    if delta.final_update_id().get() <= prev.get() {
      return DepthApplyOutcome::IgnoredStale;
    }

    if !self.synced_first_delta {
      let bridges_by_range = delta.first_update_id().get() <= prev.get().saturating_add(1);
      let bridges_by_pu = delta
        .prev_final_update_id()
        .is_some_and(|pu| pu.get() == prev.get());
      if !bridges_by_range && !bridges_by_pu {
        self.reset();
        return DepthApplyOutcome::SequenceGap {
          expected_prev_u: prev,
          received_pu: delta.prev_final_update_id(),
        };
      }
      self.apply_levels(delta);
      self.last_update_id = Some(delta.final_update_id());
      self.synced_first_delta = true;
      return DepthApplyOutcome::Applied;
    }

    if !delta.chains_after(prev) {
      self.reset();
      return DepthApplyOutcome::SequenceGap {
        expected_prev_u: prev,
        received_pu: delta.prev_final_update_id(),
      };
    }

    self.apply_levels(delta);
    self.last_update_id = Some(delta.final_update_id());
    DepthApplyOutcome::Applied
  }

  /// Applies an AsterDEX Spot V3 incremental [`WsDepthUpdate`].
  ///
  /// AsterDEX Spot depth streams emit `pu` and use global update IDs across symbols, so when `pu`
  /// is present the first delta bridges the snapshot via `U <= last_update_id + 1 <= u` or
  /// `pu == last_update_id < u`, and subsequent deltas chain via `pu == prev.u`. Feeds that omit
  /// `pu` fall back to contiguous `U == prev.u + 1` chaining.
  pub fn apply_spot_delta(&mut self, delta: &WsDepthUpdate) -> DepthApplyOutcome {
    if !delta
      .symbol()
      .as_str()
      .eq_ignore_ascii_case(self.symbol.as_str())
    {
      return DepthApplyOutcome::IgnoredSymbol;
    }
    let Some(prev) = self.last_update_id else {
      return DepthApplyOutcome::AwaitingSnapshot;
    };
    if delta.final_update_id().get() <= prev.get() {
      return DepthApplyOutcome::IgnoredStale;
    }
    let next_expected = prev.get().saturating_add(1);
    let valid = if !self.synced_first_delta {
      delta.first_update_id().get() <= next_expected
        || delta
          .prev_final_update_id()
          .is_some_and(|pu| pu.get() == prev.get())
    } else if delta.prev_final_update_id().is_some() {
      delta.chains_after(prev)
    } else {
      delta.first_update_id().get() == next_expected
    };
    if !valid {
      self.reset();
      return DepthApplyOutcome::SequenceGap {
        expected_prev_u: prev,
        received_pu: delta.prev_final_update_id(),
      };
    }

    self.apply_levels(delta);
    self.last_update_id = Some(delta.final_update_id());
    self.synced_first_delta = true;
    DepthApplyOutcome::Applied
  }

  fn apply_levels(&mut self, delta: &WsDepthUpdate) {
    self.book.apply_deltas(
      delta.bids().iter().map(|&[price, qty]| (price, qty)),
      delta.asks().iter().map(|&[price, qty]| (price, qty)),
      |qty| qty.is_positive(),
    );
  }

  /// Returns the best bid `(price, quantity)`, if any.
  #[inline]
  pub fn best_bid(&self) -> Option<(Decimal, Decimal)> {
    self.book.best_bid().map(|(&p, &q)| (p, q))
  }

  /// Returns the best ask `(price, quantity)`, if any.
  #[inline]
  pub fn best_ask(&self) -> Option<(Decimal, Decimal)> {
    self.book.best_ask().map(|(&p, &q)| (p, q))
  }

  /// Returns the arithmetic midpoint `(best_bid + best_ask) / 2` when both sides are populated.
  pub fn mid_price(&self) -> Option<Decimal> {
    let (bid, _) = self.best_bid()?;
    let (ask, _) = self.best_ask()?;
    bid.checked_add(ask)?.checked_div(Decimal::from(2_u32))
  }

  /// Returns the inside spread `best_ask - best_bid` when both sides are populated.
  pub fn spread(&self) -> Option<Decimal> {
    let (bid, _) = self.best_bid()?;
    let (ask, _) = self.best_ask()?;
    ask.checked_sub(bid)
  }

  /// Returns up to `depth` bid levels ordered highest price first.
  #[inline]
  pub fn top_bids(&self, depth: usize) -> Vec<(Decimal, Decimal)> {
    self.book.top_bids(depth)
  }

  /// Returns up to `depth` ask levels ordered lowest price first.
  #[inline]
  pub fn top_asks(&self, depth: usize) -> Vec<(Decimal, Decimal)> {
    self.book.top_asks(depth)
  }
}

#[cfg(all(test, feature = "serde"))]
mod tests;
