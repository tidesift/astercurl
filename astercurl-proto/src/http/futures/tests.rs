use astercurl_types::{Empty, Symbol, rest::futures::MmpConfig};

use super::{CancelAllOpenOrders, GetMmpConfig, ResetMmp, SetMmpConfig};
use crate::{DecodeError, HttpOperation, SerdeJson};

#[test]
fn mmp_config_requires_named_objects_in_both_supported_shapes() {
  let operation = GetMmpConfig::new(Symbol::from("BTCUSDT"));
  let object =
    br#"{"symbol":"BTCUSDT","windowTimeInMilliseconds":5000,"frozenTimeInMilliseconds":10000}"#;
  let list =
    br#"[{"symbol":"BTCUSDT","windowTimeInMilliseconds":5000,"frozenTimeInMilliseconds":10000}]"#;
  for body in [object.as_slice(), list.as_slice()] {
    let config = operation.decode(200, body, &SerdeJson).unwrap();
    assert_eq!(config.symbol(), &Symbol::from("BTCUSDT"));
    assert_eq!(config.window_time_in_milliseconds(), 5_000);
    assert_eq!(config.frozen_time_in_milliseconds(), 10_000);
  }
  for body in [
    br#"["BTCUSDT",5000,10000,null,null,null]"#.as_slice(),
    br#"[["BTCUSDT",5000,10000,null,null,null]]"#.as_slice(),
    b"[]".as_slice(),
  ] {
    assert!(operation.decode(200, body, &SerdeJson).is_err());
  }
}

#[test]
fn mmp_acknowledgements_accept_only_supported_shapes() {
  fn check<O: HttpOperation<Response = Empty>>(operation: &O) {
    for body in [b"".as_slice(), b"true", b"null", b"{}", b"{  }"] {
      assert_eq!(operation.decode(200, body, &SerdeJson).unwrap(), Empty);
    }
    for body in [
      b"false".as_slice(),
      br#"[-2022,"denied"]"#,
      br#"["-2022","denied"]"#,
      br#"{"code":-2022}"#,
    ] {
      assert!(matches!(
        operation.decode(200, body, &SerdeJson),
        Err(DecodeError::Json(_))
      ));
    }
    for body in [
      br#"{"code":-2022,"msg":"denied"}"#.as_slice(),
      br#"{"code":"-2022","msg":"denied"}"#,
    ] {
      assert!(matches!(
        operation.decode(200, body, &SerdeJson),
        Err(DecodeError::Api(error)) if error.code().get() == -2022
      ));
    }
    assert!(matches!(
      operation.decode(503, br#"[-2022,"denied"]"#, &SerdeJson),
      Err(DecodeError::HttpStatus(_))
    ));
    assert!(matches!(
      operation.decode(503, br#"{"code":-2022,"msg":"denied"}"#, &SerdeJson),
      Err(DecodeError::Api(error)) if error.is_execution_unknown()
    ));
  }

  check(&SetMmpConfig::new(MmpConfig::new(
    Symbol::from("BTCUSDT"),
    5_000,
    10_000,
  )));
  check(&ResetMmp::new(Symbol::from("BTCUSDT")));
}

#[test]
fn cancel_all_acknowledgement_requires_named_fields() {
  let operation = CancelAllOpenOrders::new(Symbol::from("BTCUSDT"));
  for body in [
    br#"{"code":200,"msg":"ok"}"#.as_slice(),
    br#"{"code":"200","msg":"ok"}"#,
  ] {
    assert_eq!(
      operation
        .decode(200, body, &SerdeJson)
        .unwrap()
        .code()
        .get(),
      200
    );
  }
  for body in [
    br#"[-2022,"denied"]"#.as_slice(),
    br#"["-2022","denied"]"#,
    br#"[200,"ok"]"#,
    br#"{"code":-2022}"#,
  ] {
    assert!(matches!(
      operation.decode(200, body, &SerdeJson),
      Err(DecodeError::Json(_))
    ));
  }
  assert!(matches!(
    operation.decode(200, br#"{"code":-2022,"msg":"denied"}"#, &SerdeJson),
    Err(DecodeError::Api(error)) if error.code().get() == -2022
  ));
}
