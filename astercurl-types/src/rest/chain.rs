//! Aster Chain (`/aster-chain/v3/*`) account privacy, L1 transfers, batch transfers, staking,
//! and bridge withdrawal fee estimation wire models.

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{AccountPrivacyStatus, BatchTransferStatus},
  ids::{Asset, ChainId, ClientTranId, TimestampMs, WalletAddress},
};

/// Maximum number of recipient legs permitted in a single `POST /aster-chain/v3/batch-transfer`
/// request.
pub const MAX_BATCH_TRANSFER_ITEMS: usize = 10;

/// Account privacy status response returned by `GET /aster-chain/v3/account/status` and
/// `POST /aster-chain/v3/account/modify-status`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountPrivacy {
  /// Optional wallet address associated with this privacy setting.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  user: Option<WalletAddress>,
  /// Visibility setting (`"PUBLIC"` or `"PRIVATE"`).
  status: AccountPrivacyStatus,
  /// Optional last modification timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  update_time: Option<TimestampMs>,
}

/// Request payload for `POST /aster-chain/v3/account/modify-status`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ModifyAccountPrivacyRequest {
  /// Desired account visibility (`"PUBLIC"` or `"PRIVATE"`).
  status: AccountPrivacyStatus,
}

/// Single L1 transfer request for `POST /aster-chain/v3/transfer`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ChainTransferRequest {
  /// Recipient wallet address on Aster Chain.
  to_address: WalletAddress,
  /// Asset ticker to transfer.
  asset: Asset,
  /// Transfer amount.
  amount: Decimal,
  /// Optional idempotent client transfer identifier.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_tran_id: Option<ClientTranId>,
}

/// Single recipient leg inside [`BatchTransferRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BatchTransferItem {
  /// Recipient wallet address on Aster Chain.
  to_address: WalletAddress,
  /// Asset ticker to transfer.
  asset: Asset,
  /// Transfer amount for this recipient.
  amount: Decimal,
}

/// Multi-recipient L1 batch transfer request for `POST /aster-chain/v3/batch-transfer`.
///
/// Accepts `1..=10` recipient items with an idempotent `clientTranId` (`20..=64` characters).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BatchTransferRequest {
  /// Idempotent batch transfer identifier (`20..=64` ASCII graphic characters).
  client_tran_id: ClientTranId,
  /// Recipient transfer legs (`1..=10` items).
  #[view(get(const = false))]
  transfers: ThinVec<BatchTransferItem>,
}

impl BatchTransferRequest {
  /// Returns `true` if `client_tran_id` satisfies the 20..=64 char length rule and `transfers`
  /// contains `1..=MAX_BATCH_TRANSFER_ITEMS` items.
  #[inline]
  pub fn is_valid(&self) -> bool {
    !self.transfers.is_empty()
      && self.transfers.len() <= MAX_BATCH_TRANSFER_ITEMS
      && ClientTranId::is_valid_batch_str(self.client_tran_id.as_str())
  }
}

/// Settled recipient leg inside [`BatchTransferHistory`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BatchTransferHistoryItem {
  /// Recipient wallet address.
  to_address: WalletAddress,
  /// Asset ticker transferred.
  asset: Asset,
  /// Transferred amount.
  amount: Decimal,
  /// Per-leg settlement status.
  status: BatchTransferStatus,
  /// Optional Aster Chain transaction hash.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  tx_hash: Option<Utf8Bytes>,
}

/// Historical L1 batch transfer record returned by `GET /aster-chain/v3/batch-transfer/history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BatchTransferHistory {
  /// Client-assigned idempotent batch transfer identifier.
  client_tran_id: ClientTranId,
  /// Aggregate settlement status across all legs.
  status: BatchTransferStatus,
  /// Creation timestamp in Unix milliseconds.
  create_time: TimestampMs,
  /// Optional last update timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  update_time: Option<TimestampMs>,
  /// Per-leg settlement statuses.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, with = "crate::utils::serde::thin_vec_or_null")
  )]
  items: ThinVec<BatchTransferHistoryItem>,
}

/// Staking account / pool position returned by `/aster-chain/v3/staking/*` endpoints
/// (`stakeAccountStatus`, `myStaking`, `claimableRewards`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct StakingPosition {
  /// Optional staking pool or validator identifier.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pool_id: Option<Utf8Bytes>,
  /// Staked asset ticker (for example, `ASTER`).
  asset: Asset,
  /// Currently staked principal amount.
  staked_amount: Decimal,
  /// Accrued claimable reward amount.
  claimable_rewards: Decimal,
  /// Optional unbonding / unlock timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  unlock_time: Option<TimestampMs>,
  /// Optional staking lifecycle status label.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  status: Option<Utf8Bytes>,
}

/// Multi-chain withdrawal fee estimate returned by `GET /api/v3/aster/withdraw/estimateFee`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WithdrawFeeEstimate {
  /// Optional target destination EVM chain ID (for example, `56` BNB Chain or `42161` Arbitrum).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  chain_id: Option<ChainId>,
  /// Optional asset ticker being withdrawn (omitted by live AsterDEX responses).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  asset: Option<Asset>,
  /// Optional destination transaction gas limit (`gasLimit`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  gas_limit: Option<u64>,
  /// Optional destination gas price in wei (`gasPrice`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  gas_price: Option<Decimal>,
  /// Optional USD price of the destination chain's native gas asset (`nativePrice`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  native_price: Option<Decimal>,
  /// Optional USD price of the withdrawn token (`tokenPrice`).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  token_price: Option<Decimal>,
  /// Estimated destination gas cost in native gas token or asset units.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  gas_cost: Option<Decimal>,
  /// Estimated gas cost denominated in USD.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  gas_usd_value: Option<Decimal>,
  /// Optional total withdrawal fee in asset units.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  fee: Option<Decimal>,
}
