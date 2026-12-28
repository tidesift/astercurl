use super::NonceWindow;

#[test]
fn nonce_window_serde_checks_both_boundaries() {
  assert!(serde_json::from_str::<NonceWindow>("0").is_err());
  assert_eq!(
    serde_json::from_str::<NonceWindow>("1")
      .unwrap()
      .as_millis(),
    1
  );
  assert_eq!(
    serde_json::from_str::<NonceWindow>("60000")
      .unwrap()
      .as_millis(),
    60_000
  );
  assert!(serde_json::from_str::<NonceWindow>("60001").is_err());
  assert!(serde_json::from_str::<NonceWindow>("65536").is_err());
  assert_eq!(
    serde_json::to_string(&NonceWindow::try_new(5_000).unwrap()).unwrap(),
    "5000"
  );
}
