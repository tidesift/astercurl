use astercurl_types::{
  AsterChainNetwork, ChainId, EvmAddress, NonceUs, TimestampMs, WalletAddress,
};

use super::*;
use crate::SerdeJson;

#[test]
fn registration_weight_is_distinct_from_approval() {
  let request = ApproveAgentRequest::new(
    AsterChainNetwork::Mainnet,
    WalletAddress::from("0x1111111111111111111111111111111111111111"),
    Utf8Bytes::from_static("bot"),
    EvmAddress::from("0x2222222222222222222222222222222222222222"),
    TimestampMs::new(1_900_000_000_000),
    true,
    true,
    false,
    NonceUs::new(1),
    ChainId::new(56),
  );
  assert_eq!(
    RegisterAndApproveAgent::new(request.clone())
      .encode(&SerdeJson)
      .unwrap()
      .weight(),
    50
  );
  assert_eq!(
    ApproveAgent::new(request)
      .encode(&SerdeJson)
      .unwrap()
      .weight(),
    1
  );
}
