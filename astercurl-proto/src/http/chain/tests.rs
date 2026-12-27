use std::vec;

use astercurl_types::{
  AccountPrivacyStatus, Asset, Decimal, WalletAddress,
  rest::chain::{BatchTransferItem, ChainTransferRequest},
};

use super::*;
use crate::SerdeJson;

#[test]
fn mutations_are_not_repeatable() {
  let privacy = ModifyAccountPrivacy::new(ModifyAccountPrivacyRequest::new(
    AccountPrivacyStatus::Private,
  ));
  assert!(!privacy.encode(&SerdeJson).unwrap().idempotent());

  let address = WalletAddress::from("0x1111111111111111111111111111111111111111");
  let single = ChainTransferRequest::new(address.clone(), Asset::from("USDT"), Decimal::TEN)
    .with_client_tran_id(ClientTranId::try_new_wallet("tx-chain-1").unwrap());
  assert!(
    !SubmitChainTransfer::new(single)
      .encode(&SerdeJson)
      .unwrap()
      .idempotent()
  );

  let item = BatchTransferItem::new(address, Asset::from("USDT"), Decimal::TEN);
  let batch = BatchTransferRequest::new(
    ClientTranId::try_new_batch("batch_id_0123456789012345").unwrap(),
    ThinVec::from(vec![item]),
  );
  assert!(
    !SubmitBatchTransfer::new(batch)
      .encode(&SerdeJson)
      .unwrap()
      .idempotent()
  );
  assert!(GetAccountPrivacy.encode(&SerdeJson).unwrap().idempotent());
}
