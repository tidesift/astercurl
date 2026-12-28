use std::{boxed::Box, vec::Vec};

use astercurl_types::{
  ApiError, ClientOrderId, ErrorCode, OrderId, Utf8Bytes,
  rest::futures::{NewOrderRequest, OrderResponse},
};
use serde::{Deserialize, Serialize, Serializer, de::IgnoredAny, ser::SerializeMap};
use tidecurl_utils::JsonCodec;
use vitrina::View;

use crate::{
  error::DecodeError,
  http::operation::{Named, decode_aster_response},
};

pub(super) struct WireOrder<'a>(pub(super) &'a NewOrderRequest);

impl Serialize for WireOrder<'_> {
  fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    let order = self.0;
    let mut map = serializer.serialize_map(None)?;
    map.serialize_entry("symbol", order.symbol())?;
    map.serialize_entry("side", &order.side())?;
    map.serialize_entry("type", &order.order_type())?;
    if let Some(value) = order.position_side() {
      map.serialize_entry("positionSide", &value)?;
    }
    if let Some(value) = order.time_in_force() {
      map.serialize_entry("timeInForce", &value)?;
    }
    if let Some(value) = order.quantity() {
      map.serialize_entry("quantity", &value)?;
    }
    if let Some(value) = order.reduce_only() {
      map.serialize_entry("reduceOnly", if value { "true" } else { "false" })?;
    }
    if let Some(value) = order.price() {
      map.serialize_entry("price", &value)?;
    }
    if let Some(value) = order.new_client_order_id() {
      map.serialize_entry("newClientOrderId", value)?;
    }
    if let Some(value) = order.stop_price() {
      map.serialize_entry("stopPrice", &value)?;
    }
    if let Some(value) = order.close_position() {
      map.serialize_entry("closePosition", if value { "true" } else { "false" })?;
    }
    if let Some(value) = order.activation_price() {
      map.serialize_entry("activationPrice", &value)?;
    }
    if let Some(value) = order.callback_rate() {
      map.serialize_entry("callbackRate", &value)?;
    }
    if let Some(value) = order.working_type() {
      map.serialize_entry("workingType", &value)?;
    }
    if let Some(value) = order.price_protect() {
      map.serialize_entry("priceProtect", if value { "TRUE" } else { "FALSE" })?;
    }
    if let Some(value) = order.new_order_resp_type() {
      map.serialize_entry("newOrderRespType", &value)?;
    }
    if let Some(value) = order.peg_price_type() {
      map.serialize_entry("pegPriceType", &value)?;
    }
    if let Some(value) = order.stp_mode() {
      map.serialize_entry("stpMode", &value)?;
    }
    if let Some(value) = order.builder() {
      map.serialize_entry("builder", value)?;
    }
    if let Some(value) = order.fee_rate() {
      map.serialize_entry("feeRate", &value)?;
    }
    map.end()
  }
}

/// The reason a batch order's execution cannot be determined from the response.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, is(attrs(inline)))]
pub enum BatchUnknownReason {
  /// The response did not contain a row for this order.
  Missing,
  /// The row could not be decoded as a complete acceptance or refusal.
  Incomplete,
  /// The returned client order ID differs from the submitted ID.
  IdentityMismatch,
  /// The venue reported an execution-unknown error.
  ExecutionUnknown,
}

/// Information retained when the execution of one batch order is unknown.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
pub struct UnknownBatchOrder {
  /// Why the response does not determine the order outcome.
  reason: BatchUnknownReason,
  /// Client ID supplied in the corresponding request, if any.
  request_client_order_id: Option<ClientOrderId>,
  /// Order ID found in an incomplete or mismatched response row, if any.
  response_order_id: Option<OrderId>,
  /// Client order ID found in an incomplete or mismatched response row, if any.
  response_client_order_id: Option<ClientOrderId>,
  /// The venue's execution-unknown error, if supplied.
  error: Option<ApiError>,
}

/// Per-position outcome for a submitted Futures batch order.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
pub enum BatchOrderResult {
  /// The venue accepted the order.
  Accepted(Box<OrderResponse>),
  /// The venue definitively rejected the order.
  Rejected(ApiError),
  /// The order may have been accepted and requires reconciliation.
  Unknown(UnknownBatchOrder),
}

/// A batch response, retaining every request position and the original response bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
pub struct BatchOrderResponse {
  /// One outcome per submitted order, in request order.
  #[view(get(const = false))]
  results: Vec<BatchOrderResult>,
  /// Additional response rows, which cannot be assigned to a submitted order.
  #[view(get(const = false))]
  extra_results: Vec<BatchOrderResult>,
  /// The unmodified response body, including all incomplete or extra rows.
  #[view(get(const = false))]
  raw_body: Vec<u8>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PartialOrder {
  order_id: Option<OrderId>,
  client_order_id: Option<ClientOrderId>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BatchError {
  code: ErrorCode,
  msg: Utf8Bytes,
  order_id: Option<OrderId>,
  client_order_id: Option<ClientOrderId>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum WireResult {
  Error(Named<BatchError>),
  Accepted(Named<Box<OrderResponse>>),
  Partial(Named<PartialOrder>),
  Other(IgnoredAny),
}

impl WireResult {
  fn into_outcome(self, request_client_order_id: Option<ClientOrderId>) -> BatchOrderResult {
    match self {
      Self::Accepted(Named(order)) => {
        if request_client_order_id
          .as_ref()
          .is_some_and(|id| id != order.client_order_id())
        {
          BatchOrderResult::Unknown(UnknownBatchOrder {
            reason: BatchUnknownReason::IdentityMismatch,
            request_client_order_id,
            response_order_id: Some(order.order_id()),
            response_client_order_id: Some(order.client_order_id().clone()),
            error: None,
          })
        } else {
          BatchOrderResult::Accepted(order)
        }
      }
      Self::Error(Named(error)) => {
        if error.code.is_execution_unknown() {
          BatchOrderResult::Unknown(UnknownBatchOrder {
            reason: BatchUnknownReason::ExecutionUnknown,
            request_client_order_id,
            response_order_id: error.order_id,
            response_client_order_id: error.client_order_id,
            error: Some(ApiError::new(error.code, error.msg)),
          })
        } else if error.code.get() < 0 {
          BatchOrderResult::Rejected(ApiError::new(error.code, error.msg))
        } else {
          BatchOrderResult::Unknown(UnknownBatchOrder {
            reason: BatchUnknownReason::Incomplete,
            request_client_order_id,
            response_order_id: error.order_id,
            response_client_order_id: error.client_order_id,
            error: None,
          })
        }
      }
      Self::Partial(Named(partial)) => BatchOrderResult::Unknown(UnknownBatchOrder {
        reason: BatchUnknownReason::Incomplete,
        request_client_order_id,
        response_order_id: partial.order_id,
        response_client_order_id: partial.client_order_id,
        error: None,
      }),
      Self::Other(_) => BatchOrderResult::Unknown(UnknownBatchOrder {
        reason: BatchUnknownReason::Incomplete,
        request_client_order_id,
        response_order_id: None,
        response_client_order_id: None,
        error: None,
      }),
    }
  }
}

pub(super) fn decode<C: JsonCodec>(
  orders: &[NewOrderRequest],
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<BatchOrderResponse, DecodeError> {
  let wire_results: Vec<WireResult> = decode_aster_response(status, body, codec)?;
  let mut results = Vec::with_capacity(orders.len());
  let mut extra_results = Vec::new();
  for (index, wire) in wire_results.into_iter().enumerate() {
    let request_id = orders
      .get(index)
      .and_then(NewOrderRequest::new_client_order_id)
      .cloned();
    let outcome = wire.into_outcome(request_id);
    if index < orders.len() {
      results.push(outcome);
    } else {
      extra_results.push(outcome);
    }
  }
  while results.len() < orders.len() {
    let request_client_order_id = orders[results.len()].new_client_order_id().cloned();
    results.push(BatchOrderResult::Unknown(UnknownBatchOrder {
      reason: BatchUnknownReason::Missing,
      request_client_order_id,
      response_order_id: None,
      response_client_order_id: None,
      error: None,
    }));
  }
  Ok(BatchOrderResponse {
    results,
    extra_results,
    raw_body: body.to_vec(),
  })
}

#[cfg(test)]
mod tests;
