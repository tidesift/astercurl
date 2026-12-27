use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  ChaseOffsetType, ChaseQuantityUnit, Decimal, ErrorCode, EvmAddress, NonceWindow, OrderSide,
  PositionSide, StpMode, Symbol, TimeInForce, TimestampMs, rest::builder::BuilderFeeParams,
};

/// Exchange-assigned identifier of a Chase or composite strategy.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct StrategyId(i64);

impl StrategyId {
  /// Creates a strategy identifier from the exchange's integer value.
  pub const fn new(value: i64) -> Self {
    Self(value)
  }

  /// Returns the exchange's integer value.
  pub const fn get(self) -> i64 {
    self.0
  }
}

/// Parameters for placing a Chase strategy.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ChaseOrderRequest {
  /// Futures symbol.
  symbol: Symbol,
  /// Buy or sell direction.
  side: OrderSide,
  /// Quantity in the requested unit.
  quantity: Decimal,
  /// Whether quantity is expressed in base or quote units.
  quantity_unit: ChaseQuantityUnit,
  /// Position side when specified.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  position_side: Option<PositionSide>,
  /// Reduce-only instruction when specified.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  reduce_only: Option<bool>,
  /// Distance from the best bid or ask.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  chase_offset: Option<Decimal>,
  /// Offset interpretation. The venue currently implements only `ABSOLUTE`.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  chase_offset_type: Option<ChaseOffsetType>,
  /// Maximum tolerated distance from the original best bid or ask.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_chase_offset: Option<Decimal>,
  /// Unit of the maximum distance, when a boundary is supplied.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_chase_offset_type: Option<ChaseOffsetType>,
  /// Requested time-in-force policy.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  time_in_force: Option<TimeInForce>,
  /// Client-assigned strategy identifier, one to 28 permitted ASCII characters.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_strategy_id: Option<Utf8Bytes>,
  /// Self-trade prevention is not documented for the Chase endpoint and is refused when supplied.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stp_mode: Option<StpMode>,
  /// Builder address, refused until the Chase endpoint documents support for it.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder: Option<EvmAddress>,
  /// Builder fee rate, refused until the Chase endpoint documents support for it.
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

impl ChaseOrderRequest {
  /// Attaches builder parameters; Chase encoding refuses them until venue support is documented.
  #[must_use]
  pub fn with_builder_fee(mut self, params: &BuilderFeeParams) -> Self {
    self.builder = Some(params.builder().clone());
    self.fee_rate = Some(params.fee_rate());
    self
  }
}

/// Parameters for modifying an active Chase strategy.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct UpdateChaseRequest {
  /// Futures symbol.
  symbol: Symbol,
  /// Exchange strategy ID; takes precedence when both IDs are provided.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  strategy_id: Option<StrategyId>,
  /// Client-assigned strategy ID.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_strategy_id: Option<Utf8Bytes>,
  /// New total quantity, including the executed part.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quantity: Option<Decimal>,
  /// Unit of the new quantity; required exactly when quantity is supplied.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quantity_unit: Option<ChaseQuantityUnit>,
  /// New distance from the best bid or ask.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  chase_offset: Option<Decimal>,
  /// New maximum distance; zero removes an existing boundary.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_chase_offset: Option<Decimal>,
  /// An attempted change to the fixed boundary unit; encoding rejects this field.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_chase_offset_type: Option<ChaseOffsetType>,
  /// Optional sequencer deadline in milliseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  nonce_window: Option<NonceWindow>,
}

/// Parameters for reading an active Chase strategy without changing it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct QueryChaseRequest {
  /// Futures symbol.
  symbol: Symbol,
  /// Exchange strategy ID; takes precedence when both IDs are provided.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  strategy_id: Option<StrategyId>,
  /// Client-assigned strategy ID.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_strategy_id: Option<Utf8Bytes>,
}

/// Receipt from placing a Chase strategy.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ChaseOrderResponse {
  /// Exchange-assigned strategy identifier.
  strategy_id: StrategyId,
  /// Client strategy identifier, when returned.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_strategy_id: Option<Utf8Bytes>,
  /// Futures symbol.
  symbol: Symbol,
  /// Buy or sell direction.
  side: OrderSide,
  /// Position side.
  position_side: PositionSide,
  /// Quantity in `quantity_unit`.
  quantity: Decimal,
  /// Unit of the quantity.
  quantity_unit: ChaseQuantityUnit,
  /// Reduce-only flag.
  reduce_only: bool,
  /// Chase distance from the best bid or ask.
  chase_offset: Decimal,
  /// Chase-offset interpretation.
  chase_offset_type: ChaseOffsetType,
  /// Maximum distance, when a boundary exists.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_chase_offset: Option<Decimal>,
  /// Unit of the maximum distance, when a boundary exists.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_chase_offset_type: Option<ChaseOffsetType>,
  /// Time-in-force policy.
  time_in_force: TimeInForce,
  /// Strategy status as reported by the venue.
  #[view(get(const = false))]
  strategy_status: Utf8Bytes,
  /// Book timestamp in milliseconds.
  book_time: TimestampMs,
  /// Last update timestamp in milliseconds.
  update_time: TimestampMs,
}

/// Receipt from modifying or querying a Chase strategy.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct UpdateChaseResponse {
  /// Exchange-assigned strategy identifier.
  strategy_id: StrategyId,
  /// Client strategy identifier, when returned.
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
  /// Update result, such as `SUCCESS` or `FAIL`.
  #[view(get(const = false))]
  update_status: Utf8Bytes,
  /// Last update timestamp in milliseconds.
  update_time: TimestampMs,
  /// Venue failure code; zero on success.
  failure_code: ErrorCode,
  /// Venue failure explanation, when supplied.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  failure_reason: Option<Utf8Bytes>,
  /// Total strategy quantity, when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quantity: Option<Decimal>,
  /// Executed quantity in base units, when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  executed_qty: Option<Decimal>,
  /// Current chase offset, when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  chase_offset: Option<Decimal>,
  /// Maximum chase distance, when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_chase_offset: Option<Decimal>,
  /// Unit of the maximum distance, when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_chase_offset_type: Option<ChaseOffsetType>,
  /// Maximum chase price, when a boundary exists.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_chase_price: Option<Decimal>,
  /// Current resting price, when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  current_price: Option<Decimal>,
  /// Current total order quantity in base units, when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  current_qty: Option<Decimal>,
}

impl UpdateChaseResponse {
  /// Returns whether the venue reports that this modification's outcome is unknown.
  ///
  /// Query the Chase with `query=true` before deciding whether to retry.
  pub fn is_execution_unknown(&self) -> bool {
    self.failure_reason() == Some("chase modify result unknown, please query the order")
  }
}
