//! WebSocket stream names, combined `/stream` envelopes, and live RPC subscription control
//! frames (`SUBSCRIBE`, `UNSUBSCRIBE`, `LIST_SUBSCRIPTIONS`, `SET_PROPERTY`, `GET_PROPERTY`).

use packvec::{ThinVec, Utf8Bytes, format_utf8bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  enums::{KlineInterval, WsControlMethod},
  error::ApiError,
  ids::{ListenKey, Symbol},
};

/// Partial order book depth levels (`5`, `10`, or `20`) for `<symbol>@depth<levels>`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
pub enum WsDepthLevels {
  /// Top 5 bid/ask levels (`"5"`).
  #[view(str = "5")]
  Top5,
  /// Top 10 bid/ask levels (`"10"`).
  #[view(str = "10")]
  Top10,
  /// Top 20 bid/ask levels (`"20"`).
  #[view(str = "20")]
  Top20,
}

/// Depth update push cadence suffix (`@500ms` or `@100ms`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
pub enum WsDepthSpeed {
  /// 500-millisecond push cadence (`"@500ms"`).
  #[view(str = "@500ms")]
  Ms500,
  /// 100-millisecond push cadence (`"@100ms"`).
  #[view(str = "@100ms")]
  Ms100,
}

string_id_newtype!(
  /// Canonical AsterDEX WebSocket stream topic (for example, `"btcusdt@depth5@100ms"`,
  /// `"!bookTicker"`, or a private `listenKey`).
  WsStreamName
);

impl WsStreamName {
  /// Builds `<symbol>@aggTrade`.
  #[inline]
  pub fn agg_trade(symbol: &Symbol) -> Self {
    Self::new(format_utf8bytes!(
      "{}@aggTrade",
      symbol.as_str().to_ascii_lowercase()
    ))
  }

  /// Builds `<symbol>@markPrice` (default 3-second push cadence).
  #[inline]
  pub fn mark_price(symbol: &Symbol) -> Self {
    Self::new(format_utf8bytes!(
      "{}@markPrice",
      symbol.as_str().to_ascii_lowercase()
    ))
  }

  /// Builds `<symbol>@markPrice@1s` (1-second push cadence).
  #[inline]
  pub fn mark_price_1s(symbol: &Symbol) -> Self {
    Self::new(format_utf8bytes!(
      "{}@markPrice@1s",
      symbol.as_str().to_ascii_lowercase()
    ))
  }

  /// Returns `!markPrice@arr`.
  #[inline]
  pub const fn all_mark_prices() -> Self {
    Self(Utf8Bytes::from_static("!markPrice@arr"))
  }

  /// Returns `!markPrice@arr@1s`.
  #[inline]
  pub const fn all_mark_prices_1s() -> Self {
    Self(Utf8Bytes::from_static("!markPrice@arr@1s"))
  }

  /// Builds `<symbol>@kline_<interval>`.
  #[inline]
  pub fn kline(symbol: &Symbol, interval: KlineInterval) -> Self {
    Self::new(format_utf8bytes!(
      "{}@kline_{}",
      symbol.as_str().to_ascii_lowercase(),
      interval.as_str()
    ))
  }

  /// Builds `<symbol>@miniTicker`.
  #[inline]
  pub fn mini_ticker(symbol: &Symbol) -> Self {
    Self::new(format_utf8bytes!(
      "{}@miniTicker",
      symbol.as_str().to_ascii_lowercase()
    ))
  }

  /// Returns `!miniTicker@arr`.
  #[inline]
  pub const fn all_mini_tickers() -> Self {
    Self(Utf8Bytes::from_static("!miniTicker@arr"))
  }

  /// Builds `<symbol>@ticker`.
  #[inline]
  pub fn ticker(symbol: &Symbol) -> Self {
    Self::new(format_utf8bytes!(
      "{}@ticker",
      symbol.as_str().to_ascii_lowercase()
    ))
  }

  /// Returns `!ticker@arr`.
  #[inline]
  pub const fn all_tickers() -> Self {
    Self(Utf8Bytes::from_static("!ticker@arr"))
  }

  /// Builds `<symbol>@bookTicker`.
  #[inline]
  pub fn book_ticker(symbol: &Symbol) -> Self {
    Self::new(format_utf8bytes!(
      "{}@bookTicker",
      symbol.as_str().to_ascii_lowercase()
    ))
  }

  /// Returns `!bookTicker`.
  #[inline]
  pub const fn all_book_tickers() -> Self {
    Self(Utf8Bytes::from_static("!bookTicker"))
  }

  /// Builds `<symbol>@forceOrder`.
  #[inline]
  pub fn force_order(symbol: &Symbol) -> Self {
    Self::new(format_utf8bytes!(
      "{}@forceOrder",
      symbol.as_str().to_ascii_lowercase()
    ))
  }

  /// Returns `!forceOrder@arr`.
  #[inline]
  pub const fn all_force_orders() -> Self {
    Self(Utf8Bytes::from_static("!forceOrder@arr"))
  }

  /// Builds `<symbol>@depth<5|10|20>[@500ms|@100ms]`.
  #[inline]
  pub fn partial_depth(
    symbol: &Symbol,
    levels: WsDepthLevels,
    speed: Option<WsDepthSpeed>,
  ) -> Self {
    let suffix = speed.as_ref().map_or("", WsDepthSpeed::as_str);
    Self::new(format_utf8bytes!(
      "{}@depth{}{suffix}",
      symbol.as_str().to_ascii_lowercase(),
      levels.as_str()
    ))
  }

  /// Builds `<symbol>@depth[@500ms|@100ms]`.
  #[inline]
  pub fn diff_depth(symbol: &Symbol, speed: Option<WsDepthSpeed>) -> Self {
    let suffix = speed.as_ref().map_or("", WsDepthSpeed::as_str);
    Self::new(format_utf8bytes!(
      "{}@depth{suffix}",
      symbol.as_str().to_ascii_lowercase()
    ))
  }

  /// Builds a private user data stream topic from a [`ListenKey`].
  #[inline]
  pub fn user_stream(listen_key: &ListenKey) -> Self {
    Self::from(listen_key.as_str())
  }
}

/// Combined-stream wrapper emitted on `/stream` endpoints (`{"stream": "<name>", "data": {...}}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(
  feature = "serde",
  serde(rename_all = "camelCase", bound(deserialize = "T: Deserialize<'de>"))
)]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsCombinedEnvelope<T> {
  /// Stream topic name that produced `data`.
  stream: WsStreamName,
  /// Decoded event payload (or array of events for `!arr` streams).
  #[view(get(by = ref))]
  data: T,
}

/// Two-element tuple parameters (`["combined", true]`) for `SET_PROPERTY` control frames.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
pub struct WsSetPropertyParams {
  /// Property name (for example, `"combined"`).
  #[view(new(into), get(const = false))]
  property: Utf8Bytes,
  /// Boolean property value.
  value: bool,
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, IgnoredAny, SeqAccess, Visitor},
    ser::SerializeTuple,
  };

  impl Serialize for WsSetPropertyParams {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut tup = serializer.serialize_tuple(2)?;
      tup.serialize_element(self.property.as_str())?;
      tup.serialize_element(&self.value)?;
      tup.end()
    }
  }

  impl<'de> Deserialize<'de> for WsSetPropertyParams {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct SetPropertyVisitor;

      impl<'de> Visitor<'de> for SetPropertyVisitor {
        type Value = WsSetPropertyParams;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a 2-element [property, bool] array")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
          let property: Utf8Bytes = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(0, &self))?;
          let value: bool = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(1, &self))?;
          if seq.next_element::<IgnoredAny>()?.is_some() {
            return Err(A::Error::invalid_length(3, &self));
          }
          Ok(WsSetPropertyParams { property, value })
        }
      }

      deserializer.deserialize_seq(SetPropertyVisitor)
    }
  }
};

/// Single-element tuple parameters (`["combined"]`) for `GET_PROPERTY` control frames.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
pub struct WsGetPropertyParams {
  /// Property name (for example, `"combined"`).
  #[view(new(into), get(const = false))]
  property: Utf8Bytes,
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, IgnoredAny, SeqAccess, Visitor},
    ser::SerializeTuple,
  };

  impl Serialize for WsGetPropertyParams {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let mut tup = serializer.serialize_tuple(1)?;
      tup.serialize_element(self.property.as_str())?;
      tup.end()
    }
  }

  impl<'de> Deserialize<'de> for WsGetPropertyParams {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct GetPropertyVisitor;

      impl<'de> Visitor<'de> for GetPropertyVisitor {
        type Value = WsGetPropertyParams;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a 1-element [property] array")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
          let property: Utf8Bytes = seq
            .next_element()?
            .ok_or_else(|| A::Error::invalid_length(0, &self))?;
          if seq.next_element::<IgnoredAny>()?.is_some() {
            return Err(A::Error::invalid_length(2, &self));
          }
          Ok(WsGetPropertyParams { property })
        }
      }

      deserializer.deserialize_seq(GetPropertyVisitor)
    }
  }
};

/// Method-discriminated parameters for [`WsControlRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsControlParams {
  /// Subscribe to one or more stream topics (`SUBSCRIBE`).
  Subscribe(ThinVec<WsStreamName>),
  /// Unsubscribe from one or more stream topics (`UNSUBSCRIBE`).
  Unsubscribe(ThinVec<WsStreamName>),
  /// List active stream subscriptions (`LIST_SUBSCRIPTIONS`, no `params` field).
  ListSubscriptions,
  /// Set a connection property (`SET_PROPERTY`, e.g. `["combined", true]`).
  SetProperty(WsSetPropertyParams),
  /// Query a connection property (`GET_PROPERTY`, e.g. `["combined"]`).
  GetProperty(WsGetPropertyParams),
}

/// Live WebSocket subscription control RPC request frame (`SUBSCRIBE`, `UNSUBSCRIBE`,
/// `LIST_SUBSCRIPTIONS`, `SET_PROPERTY`, `GET_PROPERTY`).
///
/// Supports arbitrary JSON key ordering (including `params` arriving before `method`) while
/// preserving zero-allocation streaming on canonical `method`-first frames.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct WsControlRequest {
  /// Client-assigned correlation identifier.
  id: u64,
  /// Method-specific parameters.
  params: WsControlParams,
}

impl WsControlRequest {
  /// Builds a `SUBSCRIBE` request.
  #[inline]
  pub fn subscribe(id: u64, streams: impl Into<ThinVec<WsStreamName>>) -> Self {
    Self {
      id,
      params: WsControlParams::Subscribe(streams.into()),
    }
  }

  /// Builds an `UNSUBSCRIBE` request.
  #[inline]
  pub fn unsubscribe(id: u64, streams: impl Into<ThinVec<WsStreamName>>) -> Self {
    Self {
      id,
      params: WsControlParams::Unsubscribe(streams.into()),
    }
  }

  /// Builds a `LIST_SUBSCRIPTIONS` request.
  #[inline]
  pub const fn list_subscriptions(id: u64) -> Self {
    Self {
      id,
      params: WsControlParams::ListSubscriptions,
    }
  }

  /// Builds a `SET_PROPERTY` request for the `"combined"` stream framing property.
  #[inline]
  pub fn set_combined(id: u64, combined: bool) -> Self {
    Self {
      id,
      params: WsControlParams::SetProperty(WsSetPropertyParams::new("combined", combined)),
    }
  }

  /// Builds a `GET_PROPERTY` request for the `"combined"` stream framing property.
  #[inline]
  pub fn get_combined(id: u64) -> Self {
    Self {
      id,
      params: WsControlParams::GetProperty(WsGetPropertyParams::new("combined")),
    }
  }

  /// Returns the RPC method discriminator for this request.
  #[inline]
  pub const fn method(&self) -> WsControlMethod {
    match &self.params {
      WsControlParams::Subscribe(_) => WsControlMethod::Subscribe,
      WsControlParams::Unsubscribe(_) => WsControlMethod::Unsubscribe,
      WsControlParams::ListSubscriptions => WsControlMethod::ListSubscriptions,
      WsControlParams::SetProperty(_) => WsControlMethod::SetProperty,
      WsControlParams::GetProperty(_) => WsControlMethod::GetProperty,
    }
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  use crate::{error::Empty, utils::serde::BufferedValue};

  fn decode_buffered_params<E: DeError>(
    method: WsControlMethod,
    raw: BufferedValue,
  ) -> Result<WsControlParams, E> {
    match method {
      WsControlMethod::Subscribe => Ok(WsControlParams::Subscribe(raw.deserialize_into()?)),
      WsControlMethod::Unsubscribe => Ok(WsControlParams::Unsubscribe(raw.deserialize_into()?)),
      WsControlMethod::ListSubscriptions => {
        let _: Empty = raw.deserialize_into()?;
        Ok(WsControlParams::ListSubscriptions)
      }
      WsControlMethod::SetProperty => Ok(WsControlParams::SetProperty(raw.deserialize_into()?)),
      WsControlMethod::GetProperty => Ok(WsControlParams::GetProperty(raw.deserialize_into()?)),
    }
  }

  impl Serialize for WsControlRequest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let has_params = !matches!(self.params, WsControlParams::ListSubscriptions);
      let mut map = serializer.serialize_map(Some(if has_params { 3 } else { 2 }))?;
      map.serialize_entry("method", &self.method())?;
      match &self.params {
        WsControlParams::Subscribe(streams) => map.serialize_entry("params", streams)?,
        WsControlParams::Unsubscribe(streams) => map.serialize_entry("params", streams)?,
        WsControlParams::ListSubscriptions => {}
        WsControlParams::SetProperty(prop) => map.serialize_entry("params", prop)?,
        WsControlParams::GetProperty(prop) => map.serialize_entry("params", prop)?,
      }
      map.serialize_entry("id", &self.id)?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for WsControlRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct ControlRequestVisitor;

      impl<'de> Visitor<'de> for ControlRequestVisitor {
        type Value = WsControlRequest;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("an AsterDEX WebSocket control RPC request object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut method: Option<WsControlMethod> = None;
          let mut params: Option<WsControlParams> = None;
          let mut raw_params: Option<BufferedValue> = None;
          let mut id: Option<u64> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "method" => {
                if method.is_some() {
                  return Err(A::Error::duplicate_field("method"));
                }
                method = Some(map.next_value()?);
              }
              "params" => {
                if params.is_some() || raw_params.is_some() {
                  return Err(A::Error::duplicate_field("params"));
                }
                if let Some(m) = method {
                  let parsed = match m {
                    WsControlMethod::Subscribe => WsControlParams::Subscribe(map.next_value()?),
                    WsControlMethod::Unsubscribe => WsControlParams::Unsubscribe(map.next_value()?),
                    WsControlMethod::ListSubscriptions => {
                      let _: Empty = map.next_value()?;
                      WsControlParams::ListSubscriptions
                    }
                    WsControlMethod::SetProperty => WsControlParams::SetProperty(map.next_value()?),
                    WsControlMethod::GetProperty => WsControlParams::GetProperty(map.next_value()?),
                  };
                  params = Some(parsed);
                } else {
                  raw_params = Some(map.next_value()?);
                }
              }
              "id" => {
                if id.is_some() {
                  return Err(A::Error::duplicate_field("id"));
                }
                id = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &["method", "params", "id"],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let method = method.ok_or_else(|| A::Error::missing_field("method"))?;
          let id = id.ok_or_else(|| A::Error::missing_field("id"))?;
          let params = match (method, params, raw_params) {
            (WsControlMethod::ListSubscriptions, None, None) => WsControlParams::ListSubscriptions,
            (_, Some(p), None) => p,
            (m, None, Some(raw)) => decode_buffered_params(m, raw)?,
            (
              WsControlMethod::Subscribe
              | WsControlMethod::Unsubscribe
              | WsControlMethod::SetProperty
              | WsControlMethod::GetProperty,
              None,
              None,
            ) => return Err(A::Error::missing_field("params")),
            (_, Some(_), Some(_)) => unreachable!(),
          };

          Ok(WsControlRequest { id, params })
        }
      }

      deserializer.deserialize_map(ControlRequestVisitor)
    }
  }
};

/// Typed `result` value inside [`WsControlResponse`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsControlResult {
  /// JSON `null` acknowledgement (`SUBSCRIBE`, `UNSUBSCRIBE`, `SET_PROPERTY`).
  Null,
  /// JSON boolean property value (`GET_PROPERTY`).
  Bool(bool),
  /// Active stream list (`LIST_SUBSCRIPTIONS`).
  Streams(ThinVec<WsStreamName>),
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;

  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, SeqAccess, Visitor, value::SeqAccessDeserializer},
  };

  impl Serialize for WsControlResult {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      match self {
        Self::Null => serializer.serialize_none(),
        Self::Bool(b) => serializer.serialize_bool(*b),
        Self::Streams(streams) => streams.serialize(serializer),
      }
    }
  }

  impl<'de> Deserialize<'de> for WsControlResult {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct ControlResultVisitor;

      impl<'de> Visitor<'de> for ControlResultVisitor {
        type Value = WsControlResult;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("null, a boolean, or an array of WebSocket stream names")
        }

        fn visit_unit<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(WsControlResult::Null)
        }

        fn visit_none<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(WsControlResult::Null)
        }

        fn visit_bool<E: DeError>(self, v: bool) -> Result<Self::Value, E> {
          Ok(WsControlResult::Bool(v))
        }

        fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
          ThinVec::<WsStreamName>::deserialize(SeqAccessDeserializer::new(seq))
            .map(WsControlResult::Streams)
        }
      }

      deserializer.deserialize_any(ControlResultVisitor)
    }
  }
};

#[cfg(feature = "serde")]
mod ws_control_result_opt {
  use serde::{Deserialize, Deserializer, Serialize, Serializer};

  use super::WsControlResult;

  #[inline]
  pub(super) fn serialize<S: Serializer>(
    value: &Option<WsControlResult>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => v.serialize(serializer),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(super) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<WsControlResult>, D::Error> {
    WsControlResult::deserialize(deserializer).map(Some)
  }
}

/// Server acknowledgement or error response to a [`WsControlRequest`].
///
/// Preserves the distinction between an explicit `"result": null` ACK (`Some(WsControlResult::Null)`)
/// and an omitted `"result"` field on an error frame (`None`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsControlResponse {
  /// Echoed request correlation identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  id: Option<u64>,
  /// Typed success result (`null`, boolean, or subscribed stream list).
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "ws_control_result_opt"
    )
  )]
  result: Option<WsControlResult>,
  /// Nested API error payload if the control RPC was rejected.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  error: Option<ApiError>,
}
