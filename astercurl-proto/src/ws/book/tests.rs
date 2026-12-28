use astercurl_types::{Decimal, Symbol, UpdateId, rest::futures::OrderBook, ws::WsDepthUpdate};

use crate::{JsonCodec, SerdeJson};

use super::{DepthApplyOutcome, L2BookState};

fn snapshot(symbol: &str) -> OrderBook {
  let input =
    std::format!(r#"{{"lastUpdateId":100,"symbol":"{symbol}","bids":[["100","2"]],"asks":[]}}"#);
  SerdeJson.decode_slice(input.as_bytes()).unwrap()
}

fn delta(symbol: &str, previous: u64, first: u64) -> WsDepthUpdate {
  let input = std::format!(
    r#"{{"E":1,"s":"{symbol}","U":{first},"u":110,"pu":{previous},"b":[["100","0"]],"a":[]}}"#
  );
  SerdeJson.decode_slice(input.as_bytes()).unwrap()
}

#[test]
fn foreign_snapshots_and_deltas_leave_the_book_unchanged() {
  for futures in [true, false] {
    let mut book = L2BookState::new(Symbol::from("BTCUSDT"));
    assert_eq!(
      book.apply_snapshot(&snapshot("BTCUSDT")),
      DepthApplyOutcome::Applied
    );
    assert_eq!(
      book.apply_snapshot(&snapshot("ETHUSDT")),
      DepthApplyOutcome::IgnoredSymbol
    );
    let foreign = delta("ETHUSDT", 100, 101);
    let outcome = if futures {
      book.apply_futures_delta(&foreign)
    } else {
      book.apply_spot_delta(&foreign)
    };
    assert_eq!(outcome, DepthApplyOutcome::IgnoredSymbol);
    assert_eq!(book.last_update_id(), Some(UpdateId::new(100)));
    assert_eq!(
      book.best_bid(),
      Some((Decimal::from(100_u32), Decimal::from(2_u32)))
    );
  }
}

#[test]
fn initial_global_id_bridge_requires_exact_predecessor_when_range_does_not_overlap() {
  for futures in [true, false] {
    let mut book = L2BookState::new(Symbol::from("BTCUSDT"));
    book.apply_snapshot(&snapshot("BTCUSDT"));
    let gap = delta("BTCUSDT", 99, 105);
    let outcome = if futures {
      book.apply_futures_delta(&gap)
    } else {
      book.apply_spot_delta(&gap)
    };
    assert_eq!(
      outcome,
      DepthApplyOutcome::SequenceGap {
        expected_prev_u: UpdateId::new(100),
        received_pu: Some(UpdateId::new(99)),
      }
    );
    assert!(!book.is_synced());
    assert!(book.book().is_empty());

    book.apply_snapshot(&snapshot("BTCUSDT"));
    let bridge = delta("BTCUSDT", 100, 105);
    let outcome = if futures {
      book.apply_futures_delta(&bridge)
    } else {
      book.apply_spot_delta(&bridge)
    };
    assert_eq!(outcome, DepthApplyOutcome::Applied);
    assert_eq!(book.last_update_id(), Some(UpdateId::new(110)));
    assert_eq!(book.best_bid(), None);

    book.apply_snapshot(&snapshot("BTCUSDT"));
    let overlap = delta("BTCUSDT", 99, 100);
    let outcome = if futures {
      book.apply_futures_delta(&overlap)
    } else {
      book.apply_spot_delta(&overlap)
    };
    assert_eq!(outcome, DepthApplyOutcome::Applied);
  }
}
