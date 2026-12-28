//! Aster Code builder fee parameters, agent/builder EIP-712 approval requests, and builder
//! reporting suite wire models (`/fapi/v3/builder/*`, `/fapi/v3/approveAgent`,
//! `/fapi/v3/approveBuilder`).

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{AsterChainNetwork, OrderSide, PositionSide},
  error::InvalidBuilderFeeError,
  ids::{
    Asset, ChainId, EvmAddress, NonceUs, OrderId, Symbol, TimestampMs, TradeId, WalletAddress,
  },
};

#[cfg(all(test, feature = "serde"))]
mod tests;

/// Maximum Aster Code builder fee rate allowed for Futures V3 orders (`0.001` = 10 bps).
pub const MAX_FUTURES_BUILDER_FEE_RATE: Decimal = Decimal::from_parts(1, 0, 0, false, 3);

/// Maximum Aster Code builder fee rate allowed for Spot V3 orders (`0.01` = 100 bps).
pub const MAX_SPOT_BUILDER_FEE_RATE: Decimal = Decimal::from_parts(1, 0, 0, false, 2);

/// Validated Aster Code builder attribution parameters (`builder` + `feeRate`) attached to
/// Futures or Spot orders.
///
/// [`BuilderFeeParams::try_new`] enforces the Futures V3 maximum cap of `0.001` (10 bps).
/// Use [`BuilderFeeParams::try_new_spot`] for Spot V3 (up to `0.01` = 100 bps) or
/// [`BuilderFeeParams::try_new_with_cap`] for a custom per-user `maxFeeRate`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderFeeParams {
  /// Authorized builder EVM address.
  builder: EvmAddress,
  /// Builder fee rate fraction (for example, `"0.0005"` = 5 bps).
  fee_rate: Decimal,
}

impl BuilderFeeParams {
  /// Validates and constructs [`BuilderFeeParams`] against [`MAX_FUTURES_BUILDER_FEE_RATE`] (`0.001`).
  #[inline]
  pub fn try_new(builder: EvmAddress, fee_rate: Decimal) -> Result<Self, InvalidBuilderFeeError> {
    Self::try_new_with_cap(builder, fee_rate, MAX_FUTURES_BUILDER_FEE_RATE)
  }

  /// Validates and constructs [`BuilderFeeParams`] against [`MAX_SPOT_BUILDER_FEE_RATE`] (`0.01`).
  #[inline]
  pub fn try_new_spot(
    builder: EvmAddress,
    fee_rate: Decimal,
  ) -> Result<Self, InvalidBuilderFeeError> {
    Self::try_new_with_cap(builder, fee_rate, MAX_SPOT_BUILDER_FEE_RATE)
  }

  /// Validates and constructs [`BuilderFeeParams`] against an explicit maximum fee cap.
  #[inline]
  pub fn try_new_with_cap(
    builder: EvmAddress,
    fee_rate: Decimal,
    max_fee: Decimal,
  ) -> Result<Self, InvalidBuilderFeeError> {
    if fee_rate.is_negative() || max_fee.is_negative() || fee_rate > max_fee {
      Err(InvalidBuilderFeeError::new(fee_rate, max_fee))
    } else {
      Ok(Self { builder, fee_rate })
    }
  }

  /// Constructs [`BuilderFeeParams`] without cap validation.
  #[inline]
  pub const fn new_unchecked(builder: EvmAddress, fee_rate: Decimal) -> Self {
    Self { builder, fee_rate }
  }
}

/// Request payload for `POST /fapi/v3/approveAgent` and `POST /fapi/v3/registerAndApproveAgent`.
///
/// Signed by the user's main wallet (EVM EIP-712 PascalCase payload or Solana Ed25519 UTF-8
/// query payload). When `can_withdraw` is `true`, `ip_whitelist` must be non-empty.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(
    const,
    attrs(
      inline,
      allow(
        clippy::too_many_arguments,
        reason = "AsterDEX V3 approveAgent payload requires 10 signed fields"
      )
    )
  ),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ApproveAgentRequest {
  /// Target Aster Chain network (`"Mainnet"` or `"Testnet"`).
  aster_chain: AsterChainNetwork,
  /// Main wallet address (0x EVM address or Base58 Solana public key).
  user: WalletAddress,
  /// Human-readable agent label.
  #[view(get(const = false))]
  agent_name: Utf8Bytes,
  /// Delegated EVM agent signer address.
  agent_address: EvmAddress,
  /// Agent expiration timestamp in Unix milliseconds.
  expired: TimestampMs,
  /// Whether this agent may place Spot V3 orders.
  can_spot_trade: bool,
  /// Whether this agent may place Futures V3 orders.
  can_perp_trade: bool,
  /// Whether this agent may initiate withdrawals (requires non-empty `ip_whitelist`).
  can_withdraw: bool,
  /// Microsecond request nonce.
  nonce: NonceUs,
  /// Signing chain ID matching the main wallet's connected chain (for example, `56` BNB Chain).
  signature_chain_id: ChainId,
  /// Optional space-separated IP / CIDR whitelist (required when `can_withdraw == true`).
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  ip_whitelist: Option<Utf8Bytes>,
  /// Main-wallet signature attached after signing.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  signature: Option<Utf8Bytes>,
}

/// Active agent authorization summary returned by `GET /fapi/v3/agent`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AgentInfo {
  /// Human-readable agent label.
  #[view(get(const = false))]
  agent_name: Utf8Bytes,
  /// Authorized EVM agent signer address.
  agent_address: EvmAddress,
  /// Expiration timestamp in Unix milliseconds.
  expired: TimestampMs,
  /// Whether spot trading is enabled for this agent.
  can_spot_trade: bool,
  /// Whether perpetual futures trading is enabled for this agent.
  can_perp_trade: bool,
  /// Whether withdrawals are enabled for this agent.
  can_withdraw: bool,
  /// Optional IP / CIDR whitelist (`""` normalizes to `None`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::empty_str_as_none"
    )
  )]
  ip_whitelist: Option<Utf8Bytes>,
  /// Optional creation timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  create_time: Option<TimestampMs>,
}

/// Request payload for `POST /fapi/v3/approveBuilder` and `POST /fapi/v3/updateBuilder`.
///
/// Main-wallet EIP-712 authorization granting a builder address permission to charge up to
/// `max_fee_rate` (`<= 0.001` = 10 bps for Futures V3).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ApproveBuilderRequest {
  /// Target Aster Chain network (`"Mainnet"` or `"Testnet"`).
  aster_chain: AsterChainNetwork,
  /// Main wallet address granting approval.
  user: WalletAddress,
  /// Builder EVM address being authorized.
  builder: EvmAddress,
  /// Maximum builder fee rate granted to `builder` (`<= 0.001` for Futures).
  max_fee_rate: Decimal,
  /// Human-readable builder name.
  #[view(get(const = false))]
  builder_name: Utf8Bytes,
  /// Microsecond request nonce.
  nonce: NonceUs,
  /// Signing chain ID matching the main wallet's connected chain.
  signature_chain_id: ChainId,
  /// Main-wallet signature attached after signing.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  signature: Option<Utf8Bytes>,
}

/// Approved-user row returned by `GET /fapi/v3/builder/approvedUserList`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ApprovedBuilderUser {
  /// Wallet address of the user who approved the builder.
  user_address: WalletAddress,
  /// Builder's EVM address.
  builder_address: EvmAddress,
  /// Maximum fee rate granted by the user (accepts JSON number or decimal string).
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  max_fee_rate: Decimal,
  /// Builder display name recorded at approval time.
  #[view(get(const = false))]
  builder_name: Utf8Bytes,
  /// Approval timestamp in Unix milliseconds.
  approve_time: TimestampMs,
}

/// Builder fee commission row returned by `GET /fapi/v3/builder/userCommissions`.
///
/// Covers trades of both public and privacy-mode users trading under the builder's code.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderCommissionRow {
  /// Executed trade identifier.
  trade_id: TradeId,
  /// Commission settlement / insert timestamp in Unix milliseconds.
  insert_time: TimestampMs,
  /// Associated order identifier.
  order_id: OrderId,
  /// Futures trading symbol.
  symbol: Symbol,
  /// Asset in which the builder fee was denominated.
  fee_asset: Asset,
  /// Margin settlement asset of the contract.
  margin_asset: Asset,
  /// Builder fee earned on this fill.
  #[cfg_attr(
    feature = "serde",
    serde(with = "crate::utils::serde::decimal_str_or_num")
  )]
  builder_fee: Decimal,
  /// Wallet address of the attributed trader.
  user_address: WalletAddress,
}

/// User trade fill returned by `GET /fapi/v3/builder/userTrades`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderUserTrade {
  /// Wallet address of the attributed trader.
  user_address: WalletAddress,
  /// Futures trading symbol.
  symbol: Symbol,
  /// Trade fill identifier.
  trade_id: TradeId,
  /// Associated order identifier.
  order_id: OrderId,
  /// Order direction (`BUY` or `SELL`).
  side: OrderSide,
  /// Fill execution price.
  price: Decimal,
  /// Fill base quantity.
  qty: Decimal,
  /// Base asset.
  base_asset: Asset,
  /// Exchange-provided base asset classification.
  #[view(get(const = false))]
  base_type: Utf8Bytes,
  /// Quote asset.
  quote_asset: Asset,
  /// Whether the active side was buying.
  active_buy: bool,
  /// Fill quote notional value.
  total_quota: Decimal,
  /// Realized profit from this fill.
  realized_profit: Decimal,
  /// Margin asset ticker.
  margin_asset: Asset,
  /// Signed fee from the trader's perspective.
  fee: Decimal,
  /// Fee asset ticker.
  fee_asset: Asset,
  /// Optional builder fee charged on this fill.
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_decimal_str_or_num"
    )
  )]
  builder_fee: Option<Decimal>,
  /// Execution timestamp in Unix milliseconds.
  insert_time: TimestampMs,
  /// Position side (`BOTH`, `LONG`, or `SHORT`).
  position_side: PositionSide,
}

/// An address omitted from a builder report and the reason supplied by the exchange.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderPageError {
  /// Omitted user address.
  address: WalletAddress,
  /// Exchange-provided explanation.
  #[view(get(const = false))]
  error_msg: Utf8Bytes,
}

/// Paginated response wrapper returned by Aster Code builder reporting endpoints
/// (`/fapi/v3/builder/approvedUserList`, `/fapi/v3/builder/userTrades`,
/// `/fapi/v3/builder/userCommissions`, etc.).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
  feature = "serde",
  serde(rename_all = "camelCase", bound(deserialize = "T: Deserialize<'de>"))
)]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderPage<T> {
  /// Rows returned in this page.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  rows: ThinVec<T>,
  /// Total matching records across all pages.
  total: u64,
  /// Current 1-based page number.
  current_page: u32,
  /// Total available pages.
  total_pages: u32,
  /// Configured page size.
  page_size: u32,
  /// Whether additional pages exist beyond `current_page`.
  has_more: bool,
  /// Omitted user addresses and reasons, when the exchange supplied them.
  #[view(skip(get))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  errors: Option<ThinVec<BuilderPageError>>,
}

impl<T> BuilderPage<T> {
  /// Returns per-address errors, preserving the absence of the field.
  pub fn errors(&self) -> Option<&[BuilderPageError]> {
    self.errors.as_deref()
  }
}
