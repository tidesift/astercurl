use std::{string::ToString, vec};

use astercurl_types::{
  AccountPrivacyStatus, Asset, BatchTransferStatus, ChainId, Decimal, WalletAddress,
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

fn item(address: &str, amount: &str) -> BatchTransferItem {
  BatchTransferItem::new(
    WalletAddress::from(address),
    Asset::from("USDT"),
    Decimal::from_str_exact(amount).unwrap(),
  )
}

fn batch(items: ThinVec<BatchTransferItem>) -> SubmitBatchTransfer {
  SubmitBatchTransfer::new(BatchTransferRequest::new(
    ClientTranId::try_new_batch("batch-20261026-000000001").unwrap(),
    items,
  ))
}

const A: &str = "0x1111111111111111111111111111111111111111";
const B: &str = "0x2222222222222222222222222222222222222222";

#[test]
fn single_transfer_accepts_positive_amounts_beyond_batch_precision() {
  let single = |amount: &str| {
    SubmitChainTransfer::new(ChainTransferRequest::new(
      WalletAddress::from(A),
      Asset::from("USDT"),
      Decimal::from_str_exact(amount).unwrap(),
    ))
  };
  let encoded = single("1.000000001").encode(&SerdeJson).unwrap();
  let body = core::str::from_utf8(encoded.body().as_bytes()).unwrap();
  assert!(body.split('&').any(|part| part == "amount=1.000000001"));
  assert!(single("0").encode(&SerdeJson).is_err());
  assert!(single("-0.1").encode(&SerdeJson).is_err());
  assert!(
    batch(ThinVec::from(vec![item(A, "1.000000001")]))
      .encode(&SerdeJson)
      .is_err()
  );
}

#[test]
fn single_transfer_receipt_and_weight() {
  let op = SubmitChainTransfer::new(ChainTransferRequest::new(
    WalletAddress::from(A),
    Asset::from("USDT"),
    Decimal::TEN,
  ));
  assert_eq!(op.encode(&SerdeJson).unwrap().weight(), 50);
  let result = op.decode(
    200,
    br#"{"transferId":"123456789","asset":"USDT","amount":"10.00","toAddress":"0x1111111111111111111111111111111111111111","timestamp":1699900800000,"status":"SUCCESS"}"#,
    &SerdeJson,
  ).unwrap();
  assert_eq!(result.transfer_id.as_str(), "123456789");
  assert_eq!(result.amount.unwrap().to_string(), "10.00");
  assert!(
    op.decode(200, br#"{"status":"SUCCESS"}"#, &SerdeJson)
      .is_err()
  );
  assert!(op.decode(200, br#"{"transferId":""}"#, &SerdeJson).is_err());
}

#[test]
fn batch_request_validates_before_encoding() {
  let op = batch(ThinVec::from(vec![
    item(A, "1.5").with_transfer_chain_id(ChainId::new(56)),
    item(B, "2"),
  ]));
  let request = op.encode(&SerdeJson).unwrap();
  assert_eq!(request.weight(), 50);
  let body = core::str::from_utf8(request.body().as_bytes()).unwrap();
  assert!(!body.contains("transfers="));
  let items = body
    .split('&')
    .find_map(|part| part.strip_prefix("items="))
    .unwrap();
  let items = tidecurl_utils::uri::percent_decode_utf8(items).unwrap();
  assert_eq!(
    items,
    r#"[{"toAddress":"0x1111111111111111111111111111111111111111","asset":"USDT","amount":"1.5","transferChainId":56},{"toAddress":"0x2222222222222222222222222222222222222222","asset":"USDT","amount":"2"}]"#
  );
  assert!(batch(ThinVec::new()).encode(&SerdeJson).is_err());
  assert!(
    batch(ThinVec::from(vec![item(A, "1"); 11]))
      .encode(&SerdeJson)
      .is_err()
  );
  assert!(
    batch(ThinVec::from(vec![item(A, "1"), item(A, "2")]))
      .encode(&SerdeJson)
      .is_err()
  );
  assert!(
    batch(ThinVec::from(vec![item(A, "0")]))
      .encode(&SerdeJson)
      .is_err()
  );
  assert!(
    batch(ThinVec::from(vec![item(A, "1.000000001")]))
      .encode(&SerdeJson)
      .is_err()
  );
  assert!(
    batch(ThinVec::from(vec![item(A, "1.00000001")]))
      .encode(&SerdeJson)
      .is_ok()
  );
}

#[test]
fn batch_receipt_preserves_each_position_and_raw_answer() {
  let op = batch(ThinVec::from(vec![item(A, "1.5"), item(B, "2")]));
  let complete = br#"{"clientTranId":"batch-20261026-000000001","status":"I","totalCount":2,"items":[{"toAddress":"0x2222222222222222222222222222222222222222","asset":"USDT","transferId":"100002"},{"toAddress":"0x1111111111111111111111111111111111111111","asset":"USDT","transferId":"100001"}]}"#;
  let decoded = op.decode(200, complete, &SerdeJson).unwrap();
  assert_eq!(
    decoded.receipt().status.as_ref(),
    Some(&BatchTransferStatus::Pending)
  );
  assert!(
    matches!(&decoded.outcomes()[0], BatchTransferItemOutcome::Accepted(item) if item.transfer_id.as_deref() == Some("100001"))
  );
  assert!(
    matches!(&decoded.outcomes()[1], BatchTransferItemOutcome::Accepted(item) if item.transfer_id.as_deref() == Some("100002"))
  );
  assert_eq!(decoded.raw_body(), complete);
  assert_eq!(decoded.request().transfers().len(), 2);

  let partial = br#"{"clientTranId":"batch-20261026-000000001","status":"Z","items":[{"toAddress":"0x1111111111111111111111111111111111111111","asset":"USDT","transferId":"100001"}]}"#;
  let decoded = op.decode(200, partial, &SerdeJson).unwrap();
  assert_eq!(decoded.receipt().status.as_ref().unwrap().as_str(), "Z");
  assert!(decoded.outcomes()[0].is_accepted());
  assert!(decoded.outcomes()[1].is_unknown());
  assert_eq!(decoded.raw_body(), partial);
  assert!(decoded.receipt().total_count.is_none());
  assert_eq!(decoded.request().transfers()[1].amount().to_string(), "2");

  let duplicate = br#"{"clientTranId":"batch-20261026-000000001","items":[{"toAddress":"0x1111111111111111111111111111111111111111","asset":"USDT","transferId":"1"},{"toAddress":"0x2222222222222222222222222222222222222222","asset":"USDT","transferId":"1"}]}"#;
  let decoded = op.decode(200, duplicate, &SerdeJson).unwrap();
  assert!(
    decoded
      .outcomes()
      .iter()
      .all(BatchTransferItemOutcome::is_unknown)
  );
  assert_eq!(decoded.raw_body(), duplicate);
  assert!(op.decode(200, b"[]", &SerdeJson).is_err());
  assert!(matches!(
    op.decode(200, br#"{"code":-2022,"msg":"rejected"}"#, &SerdeJson),
    Err(DecodeError::Api(_))
  ));
}

#[test]
fn chain_history_and_staking_keep_distinct_results() {
  let history = br#"{"total":1,"rows":[{"clientTranId":"batch-20261026-000000001","status":"M","totalCount":2,"successCount":1,"failCount":1,"details":[{"transferId":"100001","toAddress":"0x1111111111111111111111111111111111111111","asset":"USDT","amount":"1.5","successAmount":"1.5","status":"S"},{"transferId":"100002","toAddress":"0x2222222222222222222222222222222222222222","asset":"USDT","amount":"2","successAmount":null,"status":"F","errorCode":"DENIED","errorMsg":"refused"}],"failedItems":[{"transferId":"100002","status":"F","errorCode":"DENIED"}]}]}"#;
  let page = GetBatchTransferHistory::new()
    .decode(200, history, &SerdeJson)
    .unwrap();
  assert_eq!(page.total, Some(1));
  let row = &page.rows.as_ref().unwrap()[0];
  assert_eq!(row.status, Some(BatchTransferStatus::PartialSuccess));
  let details = row.details.as_ref().unwrap();
  assert_eq!(details[0].transfer_id.as_deref(), Some("100001"));
  assert_eq!(details[0].success_amount.unwrap().to_string(), "1.5");
  assert_eq!(details[1].transfer_id.as_deref(), Some("100002"));
  assert_eq!(details[1].success_amount, None);
  assert_eq!(details[1].error_msg.as_deref(), Some("refused"));
  assert_eq!(row.failed_items.as_ref().unwrap().len(), 1);
  assert!(row.create_time.is_none());

  let staking = GetMyStaking.decode(200, br#"{"validatorAddress":"0x1111111111111111111111111111111111111111","stakeAmount":"1000.00","periodCode":"90D","startTime":1699900800000,"endTime":1707676800000,"status":"ACTIVE"}"#, &SerdeJson).unwrap();
  assert_eq!(staking.stake_amount.unwrap().to_string(), "1000.00");
  let rewards = GetClaimableRewards.decode(200, br#"{"claimableAmount":"12.50","asset":"ASTER","accruedRewards":"25.00","lastClaimTime":1699900800000}"#, &SerdeJson).unwrap();
  assert_eq!(rewards.claimable_amount.unwrap().to_string(), "12.50");
  assert_eq!(rewards.accrued_rewards.unwrap().to_string(), "25.00");
}
