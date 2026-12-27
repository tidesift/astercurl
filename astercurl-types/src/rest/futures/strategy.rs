use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use super::chase::StrategyId;
use crate::{
  ClientOrderId, Decimal, ErrorCode, EvmAddress, NonceWindow, OrderSide, OrderType, PegPriceType,
  PositionSide, StrategyType, Symbol, TimeInForce, TimestampMs, WorkingType,
  rest::builder::BuilderFeeParams,
};

/// Security type of a strategy leg.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum StrategySecurityType {
  /// USDT-margined futures.
  #[view(str = "USDT_FUTURES")]
  #[cfg_attr(feature = "serde", serde(rename = "USDT_FUTURES"))]
  UsdtFutures,
  /// Coin-margined futures.
  #[view(str = "COIN_FUTURES")]
  #[cfg_attr(feature = "serde", serde(rename = "COIN_FUTURES"))]
  CoinFutures,
  /// Options.
  #[view(str = "OPTIONS")]
  #[cfg_attr(feature = "serde", serde(rename = "OPTIONS"))]
  Options,
}

#[cfg(feature = "serde")]
mod bool_string {
  use serde::{Deserialize, Deserializer, Serializer, de::Error};
  use std::string::String;

  pub fn serialize<S: Serializer>(value: &Option<bool>, serializer: S) -> Result<S::Ok, S::Error> {
    match value {
      Some(true) => serializer.serialize_str("true"),
      Some(false) => serializer.serialize_str("false"),
      None => serializer.serialize_none(),
    }
  }

  pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<bool>, D::Error> {
    let value = Option::<String>::deserialize(deserializer)?;
    match value.as_deref() {
      None => Ok(None),
      Some("true") => Ok(Some(true)),
      Some("false") => Ok(Some(false)),
      _ => Err(D::Error::custom("expected true or false string")),
    }
  }
}

#[cfg(feature = "serde")]
mod protect_string {
  use serde::{Deserialize, Deserializer, Serializer, de::Error};
  use std::string::String;

  pub fn serialize<S: Serializer>(value: &Option<bool>, serializer: S) -> Result<S::Ok, S::Error> {
    match value {
      Some(true) => serializer.serialize_str("TRUE"),
      Some(false) => serializer.serialize_str("FALSE"),
      None => serializer.serialize_none(),
    }
  }

  pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<bool>, D::Error> {
    let value = Option::<String>::deserialize(deserializer)?;
    match value.as_deref() {
      None => Ok(None),
      Some("TRUE") => Ok(Some(true)),
      Some("FALSE") => Ok(Some(false)),
      _ => Err(D::Error::custom("expected TRUE or FALSE string")),
    }
  }
}

/// One order and its optional trigger relationships inside a composite strategy.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct StrategySubOrder {
  /// Sequence ID starting at `"1"`, matching this leg's position.
  #[view(get(const = false))]
  strategy_sub_id: Utf8Bytes,
  /// Security type of this leg.
  security_type: StrategySecurityType,
  /// Futures symbol.
  symbol: Symbol,
  /// Buy or sell direction.
  side: OrderSide,
  /// Order execution type for this leg.
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  order_type: OrderType,
  /// Position side when supplied.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  position_side: Option<PositionSide>,
  /// Quantity, omitted only for a close-position leg.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quantity: Option<Decimal>,
  /// Limit price, when required by the order type.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  price: Option<Decimal>,
  /// BBO pegging mode, when requested.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  peg_price_type: Option<PegPriceType>,
  /// Trigger price, when required by the order type.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stop_price: Option<Decimal>,
  /// Time-in-force policy, when supplied.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  time_in_force: Option<TimeInForce>,
  /// Conditional trigger price source.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  working_type: Option<WorkingType>,
  /// Reduce-only instruction.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none", with = "bool_string")
  )]
  reduce_only: Option<bool>,
  /// Close-position instruction.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none", with = "bool_string")
  )]
  close_position: Option<bool>,
  /// Conditional trigger protection instruction.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "protect_string"
    )
  )]
  price_protect: Option<bool>,
  /// Client-assigned ID for this particular order.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
  /// Trailing-stop activation price.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  activation_price: Option<Decimal>,
  /// Trailing-stop callback rate.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  callback_rate: Option<Decimal>,
  /// Sequence ID of the first driving leg.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  first_driven_id: Option<Utf8Bytes>,
  /// Event on the first driving leg.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  first_driven_on: Option<Utf8Bytes>,
  /// Action to take on the first event.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  first_trigger: Option<Utf8Bytes>,
  /// Sequence ID of the second driving leg.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  second_driven_id: Option<Utf8Bytes>,
  /// Event on the second driving leg.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  second_driven_on: Option<Utf8Bytes>,
  /// Action to take on the second event.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  second_trigger: Option<Utf8Bytes>,
}

/// Parameters for placing an OTO, OCO, or OTOCO strategy.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct StrategyOrderRequest {
  /// Strategy composition.
  strategy_type: StrategyType,
  /// Ordered strategy legs.
  #[view(get(const = false))]
  sub_order_list: ThinVec<StrategySubOrder>,
  /// Client-assigned strategy ID.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_strategy_id: Option<Utf8Bytes>,
  /// Builder address.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder: Option<EvmAddress>,
  /// Builder fee rate.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee_rate: Option<Decimal>,
  /// Optional sequencer deadline in milliseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  nonce_window: Option<NonceWindow>,
}

impl StrategyOrderRequest {
  /// Attaches a builder address and fee rate to the strategy.
  #[must_use]
  pub fn with_builder_fee(mut self, params: &BuilderFeeParams) -> Self {
    self.builder = Some(params.builder().clone());
    self.fee_rate = Some(params.fee_rate());
    self
  }
}

/// Receipt from placing a composite strategy, including service-level failures.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct StrategyOrderResponse {
  /// Exchange strategy identifier.
  strategy_id: StrategyId,
  /// Client-assigned strategy identifier, when returned.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_strategy_id: Option<Utf8Bytes>,
  /// Strategy type as reported by the venue.
  #[view(get(const = false))]
  strategy_type: Utf8Bytes,
  /// Strategy status as reported by the venue.
  #[view(get(const = false))]
  strategy_status: Utf8Bytes,
  /// Last update timestamp in milliseconds.
  update_time: TimestampMs,
  /// Venue service result code, zero on success.
  failure_code: ErrorCode,
  /// Service failure reason, when present.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  failure_reason: Option<Utf8Bytes>,
}
