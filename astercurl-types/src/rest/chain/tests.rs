use super::{
  AccountPrivacy, BatchTransferHistory, BatchTransferHistoryItem, BatchTransferHistoryPage,
  BatchTransferReceipt, BatchTransferReceiptItem, ChainTransferReceipt, ClaimableRewards,
  StakingPosition, WithdrawFeeEstimate,
};
use crate::{AccountPrivacyStatus, BatchTransferStatus, Decimal};

fn rejects_sequences<T: for<'de> serde::Deserialize<'de>>(matching_arity: &str) {
  assert!(serde_json::from_str::<T>("[]").is_err());
  assert!(serde_json::from_str::<T>(matching_arity).is_err());
}

#[test]
fn chain_response_models_require_objects() {
  rejects_sequences::<AccountPrivacy>(r#"[null,"PRIVATE",null]"#);
  rejects_sequences::<ChainTransferReceipt>(r#"["7",null,null,null,null,null]"#);
  rejects_sequences::<BatchTransferReceiptItem>("[null,null,null]");
  rejects_sequences::<BatchTransferReceipt>("[null,null,null,null]");
  rejects_sequences::<BatchTransferHistoryItem>(
    "[null,null,null,null,null,null,null,null,null,null,null]",
  );
  rejects_sequences::<BatchTransferHistory>(
    "[null,null,null,null,null,null,null,null,null,null,null]",
  );
  rejects_sequences::<BatchTransferHistoryPage>("[0,[]]");
  rejects_sequences::<StakingPosition>("[null,null,null,null,null,null]");
  rejects_sequences::<ClaimableRewards>("[null,null,null,null]");
  rejects_sequences::<WithdrawFeeEstimate>("[null,null,null,null,null,null,null,null,null]");

  assert!(serde_json::from_str::<BatchTransferReceipt>("null").is_err());
  assert!(serde_json::from_str::<BatchTransferReceipt>(r#"{"items":[[]]}"#).is_err());
  assert!(
    serde_json::from_str::<BatchTransferHistoryPage>(r#"{"rows":[{"details":[[]]}]}"#).is_err()
  );
}

#[test]
fn batch_receipt_keeps_named_fields_and_absence() {
  let receipt: BatchTransferReceipt = serde_json::from_str(
    r#"{"clientTranId":"batch-20261026-000000001","status":"Z","items":[{"asset":"USDT","transferId":"100001"}]}"#,
  ).unwrap();
  assert_eq!(
    receipt.client_tran_id.as_ref().unwrap().as_str(),
    "batch-20261026-000000001"
  );
  assert_eq!(receipt.status.as_ref().unwrap().as_str(), "Z");
  assert!(receipt.total_count.is_none());
  let items = receipt.items.as_ref().unwrap();
  assert_eq!(items.len(), 1);
  assert_eq!(items[0].transfer_id.as_deref(), Some("100001"));
  assert!(items[0].to_address.is_none());

  let empty: BatchTransferReceipt = serde_json::from_str("{}").unwrap();
  assert!(empty.items.is_none());
  let encoded = serde_json::to_value(&receipt).unwrap();
  assert!(encoded.get("totalCount").is_none());
  assert_eq!(encoded["status"], "Z");
  assert!(serde_json::from_str::<BatchTransferReceipt>(r#"{"status":"I","status":"P"}"#).is_err());
}

#[test]
fn documented_objects_keep_their_fields_and_numeric_adapters() {
  let privacy: AccountPrivacy = serde_json::from_str(r#"{"status":"PRIVATE"}"#).unwrap();
  assert_eq!(privacy.status(), AccountPrivacyStatus::Private);
  let single: ChainTransferReceipt = serde_json::from_str(r#"{"transferId":"7"}"#).unwrap();
  assert_eq!(single.transfer_id.as_str(), "7");
  assert!(single.amount.is_none());

  let page: BatchTransferHistoryPage = serde_json::from_str(
    r#"{"total":1,"rows":[{"status":"M","details":[{"status":"S","successAmount":"1.5"},{"status":"F","errorMsg":"refused"}]}]}"#,
  ).unwrap();
  let row = &page.rows.as_ref().unwrap()[0];
  assert_eq!(
    row.status.as_ref(),
    Some(&BatchTransferStatus::PartialSuccess)
  );
  let details = row.details.as_ref().unwrap();
  assert_eq!(
    details[0].success_amount,
    Some(Decimal::from_str_exact("1.5").unwrap())
  );
  assert_eq!(details[1].error_msg.as_deref(), Some("refused"));
  assert!(row.failed_items.is_none());

  let staking: StakingPosition = serde_json::from_str(r#"{"stakeAmount":"1000.00"}"#).unwrap();
  assert_eq!(
    staking.stake_amount,
    Some(Decimal::from_str_exact("1000.00").unwrap())
  );
  let rewards: ClaimableRewards = serde_json::from_str(r#"{"claimableAmount":"12.50"}"#).unwrap();
  assert_eq!(
    rewards.claimable_amount,
    Some(Decimal::from_str_exact("12.50").unwrap())
  );
  let fee: WithdrawFeeEstimate =
    serde_json::from_str(r#"{"tokenPrice":0.999415,"gasCost":2.2E-4,"fee":"0.5"}"#).unwrap();
  assert_eq!(
    fee.token_price(),
    Some(Decimal::from_str_exact("0.999415").unwrap())
  );
  assert_eq!(
    fee.gas_cost(),
    Some(Decimal::from_str_exact("0.00022").unwrap())
  );
  assert_eq!(fee.fee(), Some(Decimal::from_str_exact("0.5").unwrap()));
}

#[test]
fn response_unknown_fields_follow_strict_serde() {
  let result = serde_json::from_str::<BatchTransferReceipt>(r#"{"unknownField":1}"#);
  #[cfg(feature = "strict-serde")]
  assert!(result.is_err());
  #[cfg(not(feature = "strict-serde"))]
  assert!(result.is_ok());
}
