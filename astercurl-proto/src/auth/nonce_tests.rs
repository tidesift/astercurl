use super::{NonceExhausted, NonceTracker};
use astercurl_types::NonceUs;

#[test]
fn exhausted_nonce_preserves_tracker() {
  let mut tracker = NonceTracker::new();
  assert_eq!(tracker.next_nonce(u64::MAX).unwrap().get(), u64::MAX);
  let before = tracker.clone();
  assert_eq!(tracker.next_nonce(u64::MAX), Err(NonceExhausted));
  assert_eq!(tracker.next_nonce(0), Err(NonceExhausted));
  assert_eq!(tracker, before);
  assert!(tracker.has_seen(NonceUs::new(u64::MAX)));
}

#[test]
fn recent_window_keeps_exactly_the_last_100_distinct_values() {
  let mut tracker = NonceTracker::new();
  for expected in 0..101 {
    assert_eq!(tracker.next_nonce(0).unwrap().get(), expected);
  }
  assert!(!tracker.has_seen(NonceUs::new(0)));
  for nonce in 1..101 {
    assert!(tracker.has_seen(NonceUs::new(nonce)));
  }
  assert_eq!(tracker.last(), Some(NonceUs::new(100)));
}

#[test]
fn drift_window_compares_microseconds_inclusively() {
  assert!(!NonceTracker::is_within_drift_window(
    NonceUs::new(39_999_999),
    100_000
  ));
  assert!(NonceTracker::is_within_drift_window(
    NonceUs::new(40_000_000),
    100_000
  ));
  assert!(NonceTracker::is_within_drift_window(
    NonceUs::new(160_000_000),
    100_000
  ));
  assert!(!NonceTracker::is_within_drift_window(
    NonceUs::new(160_000_001),
    100_000
  ));
  assert!(!NonceTracker::is_within_drift_window(
    NonceUs::new(u64::MAX),
    i64::MIN
  ));
}
