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

#[cfg(all(test, feature = "serde"))]
mod tests;

/// Maximum number of recipient legs permitted in a single `POST /aster-chain/v3/batch-transfer`
/// request.
pub const MAX_BATCH_TRANSFER_ITEMS: usize = 10;

/// Account privacy status response returned by `GET /aster-chain/v3/account/status` and
/// `POST /aster-chain/v3/account/modify-status`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize))]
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
  /// Optional client transfer identifier.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_tran_id: Option<ClientTranId>,
}

/// Single recipient leg inside [`BatchTransferRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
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
  /// Optional chain ID of the asset to transfer.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  transfer_chain_id: Option<ChainId>,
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
  #[cfg_attr(feature = "serde", serde(rename = "items"))]
  transfers: ThinVec<BatchTransferItem>,
}

impl BatchTransferRequest {
  /// Checks the batch ID, item count, recipient format, amounts, and duplicate recipient/asset pairs.
  #[inline]
  pub fn is_valid(&self) -> bool {
    !self.transfers.is_empty()
      && self.transfers.len() <= MAX_BATCH_TRANSFER_ITEMS
      && ClientTranId::is_valid_batch_str(self.client_tran_id.as_str())
      && self.transfers.iter().enumerate().all(|(index, item)| {
        item.to_address.is_evm()
          && !item.asset.as_str().is_empty()
          && item.amount.is_positive()
          && item.amount.scale() <= 8
          && !self.transfers[..index].iter().any(|other| {
            item
              .to_address
              .as_str()
              .eq_ignore_ascii_case(other.to_address.as_str())
              && item
                .asset
                .as_str()
                .eq_ignore_ascii_case(other.asset.as_str())
          })
      })
  }
}

/// A single-transfer acknowledgement.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ChainTransferReceipt {
  /// Exchange-assigned transfer ID.
  #[view(get(const = false))]
  pub transfer_id: Utf8Bytes,
  /// Transferred asset, if present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub asset: Option<Asset>,
  /// Transfer amount, if present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub amount: Option<Decimal>,
  /// Destination address, if present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub to_address: Option<WalletAddress>,
  /// Exchange timestamp, if present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub timestamp: Option<TimestampMs>,
  /// Exchange status, if present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  #[view(get(const = false))]
  pub status: Option<Utf8Bytes>,
}

/// One item in an asynchronous batch acknowledgement.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BatchTransferReceiptItem {
  /// Destination address, if present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub to_address: Option<WalletAddress>,
  /// Asset ticker, if present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub asset: Option<Asset>,
  /// Exchange-assigned transfer ID, if present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  #[view(get(const = false))]
  pub transfer_id: Option<Utf8Bytes>,
}

/// Asynchronous batch acknowledgement; it does not establish settlement.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BatchTransferReceipt {
  /// Client-assigned batch ID, if present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub client_tran_id: Option<ClientTranId>,
  /// Batch status, if present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub status: Option<BatchTransferStatus>,
  /// Number of items reported by the exchange, if present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub total_count: Option<u32>,
  /// Item acknowledgements, if present.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub items: Option<ThinVec<BatchTransferReceiptItem>>,
}

/// One item and its settlement details in batch history.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BatchTransferHistoryItem {
  /// Exchange-assigned transfer ID.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  #[view(get(const = false))]
  pub transfer_id: Option<Utf8Bytes>,
  /// Recipient address.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub to_address: Option<WalletAddress>,
  /// Transferred asset.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub asset: Option<Asset>,
  /// Requested transfer amount.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub amount: Option<Decimal>,
  /// Asset chain ID.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub transfer_chain_id: Option<ChainId>,
  /// Amount actually transferred.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub success_amount: Option<Decimal>,
  /// Settlement status.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub status: Option<BatchTransferStatus>,
  /// Exchange failure code.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  #[view(get(const = false))]
  pub error_code: Option<Utf8Bytes>,
  /// Exchange failure message.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  #[view(get(const = false))]
  pub error_msg: Option<Utf8Bytes>,
  /// Creation timestamp.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub create_time: Option<TimestampMs>,
  /// Last update timestamp.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub update_time: Option<TimestampMs>,
}

/// Historical L1 batch transfer record returned by `GET /aster-chain/v3/batch-transfer/history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BatchTransferHistory {
  /// Client-assigned batch ID.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub client_tran_id: Option<ClientTranId>,
  /// Aggregate settlement status.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub status: Option<BatchTransferStatus>,
  /// Creation timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub create_time: Option<TimestampMs>,
  /// Last update timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub update_time: Option<TimestampMs>,
  /// Number of submitted items.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub total_count: Option<u32>,
  /// Number of successful items.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub success_count: Option<u32>,
  /// Number of failed items.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub fail_count: Option<u32>,
  /// Number of partially successful items.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub partial_count: Option<u32>,
  /// Number of processing items.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub processing_count: Option<u32>,
  /// Failed item details, when supplied.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub failed_items: Option<ThinVec<BatchTransferHistoryItem>>,
  /// All item details, when supplied.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub details: Option<ThinVec<BatchTransferHistoryItem>>,
}

/// A page of batch transfer history.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BatchTransferHistoryPage {
  /// Total matching batches.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub total: Option<u64>,
  /// Matching batch rows, when supplied.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub rows: Option<ThinVec<BatchTransferHistory>>,
}

/// Current staking position returned by `myStaking`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct StakingPosition {
  /// Validator address, if supplied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub validator_address: Option<WalletAddress>,
  /// Staked principal, if supplied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub stake_amount: Option<Decimal>,
  /// Lock period code, if supplied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  #[view(get(const = false))]
  pub period_code: Option<Utf8Bytes>,
  /// Position start time.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub start_time: Option<TimestampMs>,
  /// Position end time.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub end_time: Option<TimestampMs>,
  /// Staking lifecycle status.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  #[view(get(const = false))]
  pub status: Option<Utf8Bytes>,
}

/// Claimable staking rewards, separate from the staked principal.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ClaimableRewards {
  /// Amount currently claimable.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub claimable_amount: Option<Decimal>,
  /// Reward asset.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub asset: Option<Asset>,
  /// Total accrued rewards.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub accrued_rewards: Option<Decimal>,
  /// Time of the last claim.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pub last_claim_time: Option<TimestampMs>,
}

/// Multi-chain withdrawal fee estimate returned by `GET /api/v3/aster/withdraw/estimateFee`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize))]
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

#[cfg(feature = "serde")]
mod object_deserialization {
  use super::*;
  use core::fmt;
  use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor, value::MapAccessDeserializer},
  };

  macro_rules! deserialize_object {
    ($name:ident { $($(#[$attr:meta])* $field:ident: $ty:ty),* $(,)? }) => {
      impl<'de> Deserialize<'de> for $name {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
          #[derive(Deserialize)]
          #[serde(rename_all = "camelCase")]
          #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
          struct Fields {
            $($(#[$attr])* $field: $ty,)*
          }

          struct ObjectVisitor;

          impl<'de> Visitor<'de> for ObjectVisitor {
            type Value = $name;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
              formatter.write_str(concat!("a ", stringify!($name), " object"))
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
              let fields = Fields::deserialize(MapAccessDeserializer::new(map))?;
              Ok($name { $($field: fields.$field,)* })
            }
          }

          deserializer.deserialize_map(ObjectVisitor)
        }
      }
    };
  }

  deserialize_object!(AccountPrivacy {
    user: Option<WalletAddress>,
    status: AccountPrivacyStatus,
    update_time: Option<TimestampMs>,
  });

  deserialize_object!(ChainTransferReceipt {
    transfer_id: Utf8Bytes,
    asset: Option<Asset>,
    amount: Option<Decimal>,
    to_address: Option<WalletAddress>,
    timestamp: Option<TimestampMs>,
    status: Option<Utf8Bytes>,
  });

  deserialize_object!(BatchTransferReceiptItem {
    to_address: Option<WalletAddress>,
    asset: Option<Asset>,
    transfer_id: Option<Utf8Bytes>,
  });

  deserialize_object!(BatchTransferReceipt {
    client_tran_id: Option<ClientTranId>,
    status: Option<BatchTransferStatus>,
    total_count: Option<u32>,
    items: Option<ThinVec<BatchTransferReceiptItem>>,
  });

  deserialize_object!(BatchTransferHistoryItem {
    transfer_id: Option<Utf8Bytes>,
    to_address: Option<WalletAddress>,
    asset: Option<Asset>,
    amount: Option<Decimal>,
    transfer_chain_id: Option<ChainId>,
    success_amount: Option<Decimal>,
    status: Option<BatchTransferStatus>,
    error_code: Option<Utf8Bytes>,
    error_msg: Option<Utf8Bytes>,
    create_time: Option<TimestampMs>,
    update_time: Option<TimestampMs>,
  });

  deserialize_object!(BatchTransferHistory {
    client_tran_id: Option<ClientTranId>,
    status: Option<BatchTransferStatus>,
    create_time: Option<TimestampMs>,
    update_time: Option<TimestampMs>,
    total_count: Option<u32>,
    success_count: Option<u32>,
    fail_count: Option<u32>,
    partial_count: Option<u32>,
    processing_count: Option<u32>,
    failed_items: Option<ThinVec<BatchTransferHistoryItem>>,
    details: Option<ThinVec<BatchTransferHistoryItem>>,
  });

  deserialize_object!(BatchTransferHistoryPage {
    total: Option<u64>,
    rows: Option<ThinVec<BatchTransferHistory>>,
  });

  deserialize_object!(StakingPosition {
    validator_address: Option<WalletAddress>,
    stake_amount: Option<Decimal>,
    period_code: Option<Utf8Bytes>,
    start_time: Option<TimestampMs>,
    end_time: Option<TimestampMs>,
    status: Option<Utf8Bytes>,
  });

  deserialize_object!(ClaimableRewards {
    claimable_amount: Option<Decimal>,
    asset: Option<Asset>,
    accrued_rewards: Option<Decimal>,
    last_claim_time: Option<TimestampMs>,
  });

  deserialize_object!(WithdrawFeeEstimate {
    chain_id: Option<ChainId>,
    asset: Option<Asset>,
    gas_limit: Option<u64>,
    #[serde(default, with = "crate::utils::serde::opt_decimal_str_or_num")]
    gas_price: Option<Decimal>,
    #[serde(default, with = "crate::utils::serde::opt_decimal_str_or_num")]
    native_price: Option<Decimal>,
    #[serde(default, with = "crate::utils::serde::opt_decimal_str_or_num")]
    token_price: Option<Decimal>,
    #[serde(default, with = "crate::utils::serde::opt_decimal_str_or_num")]
    gas_cost: Option<Decimal>,
    #[serde(default, with = "crate::utils::serde::opt_decimal_str_or_num")]
    gas_usd_value: Option<Decimal>,
    #[serde(default, with = "crate::utils::serde::opt_decimal_str_or_num")]
    fee: Option<Decimal>,
  });
}
