use super::*;
use crate::SerdeJson;

#[test]
fn mutations_are_not_repeatable() {
  let cancel = CancelSpotOrder::new(Symbol::from("BTCUSDT")).with_order_id(OrderId::new(77));
  assert!(!cancel.encode(&SerdeJson).unwrap().idempotent());
  assert!(!CreateSpotListenKey.encode(&SerdeJson).unwrap().idempotent());
  assert!(
    !KeepaliveSpotListenKey
      .encode(&SerdeJson)
      .unwrap()
      .idempotent()
  );
  assert!(!CloseSpotListenKey.encode(&SerdeJson).unwrap().idempotent());
  assert!(SpotPing.encode(&SerdeJson).unwrap().idempotent());
}
