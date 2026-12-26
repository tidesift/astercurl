use core::{fmt, marker::PhantomData};
use std::{string::String, vec::Vec};

use packvec::{ThinVec, Utf8Bytes, format_utf8bytes};
use serde::{
  Deserialize, Deserializer, Serialize, Serializer,
  de::{
    DeserializeOwned, Error, IntoDeserializer, MapAccess, SeqAccess, Visitor,
    value::{MapAccessDeserializer, MapDeserializer, SeqDeserializer, StringDeserializer},
  },
};

use crate::decimal::Decimal;

/// Serde adapter for optional string-backed fields that AsterDEX emits as `""` when unset
/// (for example, `"pegPriceType": ""` and `"stpMode": ""` on order responses).
///
/// Deserializes `null` and `""` as `None`, and any non-empty string through `T::deserialize`
/// via [`StringDeserializer`].
pub(crate) mod empty_str_as_none {
  use super::*;

  #[inline]
  pub(crate) fn serialize<T, S>(value: &Option<T>, serializer: S) -> Result<S::Ok, S::Error>
  where
    T: Serialize,
    S: Serializer,
  {
    match value {
      Some(v) => v.serialize(serializer),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
  where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
  {
    match Option::<String>::deserialize(deserializer)? {
      None => Ok(None),
      Some(s) if s.is_empty() => Ok(None),
      Some(s) => T::deserialize(StringDeserializer::<D::Error>::new(s)).map(Some),
    }
  }
}

struct DecimalStrOrNumVisitor;

impl Visitor<'_> for DecimalStrOrNumVisitor {
  type Value = Decimal;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("a base-10 decimal string or JSON number")
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    Decimal::from_str_exact(value).map_err(E::custom)
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    Ok(Decimal::from(value))
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    Ok(Decimal::from(value))
  }

  fn visit_f64<E: Error>(self, value: f64) -> Result<Self::Value, E> {
    if !value.is_finite() {
      return Err(E::custom("non-finite floating point number for Decimal"));
    }
    let formatted = format_utf8bytes!("{value}");
    Decimal::from_str_exact(formatted.as_str()).map_err(E::custom)
  }
}

struct OptDecimalStrOrNumVisitor;

impl<'de> Visitor<'de> for OptDecimalStrOrNumVisitor {
  type Value = Option<Decimal>;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("an optional base-10 decimal string or JSON number")
  }

  fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
    deserializer.deserialize_any(OptDecimalInnerVisitor)
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    if value.is_empty() {
      Ok(None)
    } else {
      DecimalStrOrNumVisitor.visit_str(value).map(Some)
    }
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    DecimalStrOrNumVisitor.visit_i64(value).map(Some)
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    DecimalStrOrNumVisitor.visit_u64(value).map(Some)
  }

  fn visit_f64<E: Error>(self, value: f64) -> Result<Self::Value, E> {
    DecimalStrOrNumVisitor.visit_f64(value).map(Some)
  }
}

struct OptDecimalInnerVisitor;

impl Visitor<'_> for OptDecimalInnerVisitor {
  type Value = Option<Decimal>;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("a base-10 decimal string, JSON number, empty string, or null")
  }

  fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    if value.is_empty() {
      Ok(None)
    } else {
      DecimalStrOrNumVisitor.visit_str(value).map(Some)
    }
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    DecimalStrOrNumVisitor.visit_i64(value).map(Some)
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    DecimalStrOrNumVisitor.visit_u64(value).map(Some)
  }

  fn visit_f64<E: Error>(self, value: f64) -> Result<Self::Value, E> {
    DecimalStrOrNumVisitor.visit_f64(value).map(Some)
  }
}

/// Serializes a [`Decimal`] canonically as a JSON string and deserializes from either a JSON
/// string or a JSON number.
pub(crate) mod decimal_str_or_num {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Decimal,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    value.serialize(serializer)
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Decimal, D::Error> {
    deserializer.deserialize_any(DecimalStrOrNumVisitor)
  }
}

/// Optional variant of [`decimal_str_or_num`] that also treats `null` and `""` as `None`.
pub(crate) mod opt_decimal_str_or_num {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<Decimal>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => v.serialize(serializer),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<Decimal>, D::Error> {
    deserializer.deserialize_option(OptDecimalStrOrNumVisitor)
  }
}

struct U32StrOrNumVisitor;

impl Visitor<'_> for U32StrOrNumVisitor {
  type Value = u32;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("a u32 integer or decimal string")
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    u32::try_from(value).map_err(|_| E::custom(format_args!("u32 out of range: {value}")))
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    u32::try_from(value).map_err(|_| E::custom(format_args!("u32 out of range: {value}")))
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    value
      .parse::<u32>()
      .map_err(|_| E::custom(format_args!("invalid u32 string `{value}`")))
  }
}

/// Serializes a `u32` as a JSON string and deserializes from either a JSON string or integer.
pub(crate) mod u32_str_or_num {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(value: &u32, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(value)
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    deserializer.deserialize_any(U32StrOrNumVisitor)
  }
}

struct OptU32StrOrNumVisitor;

impl<'de> Visitor<'de> for OptU32StrOrNumVisitor {
  type Value = Option<u32>;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("an optional u32 integer or decimal string")
  }

  fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
    deserializer.deserialize_any(OptU32InnerVisitor)
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    U32StrOrNumVisitor.visit_u64(value).map(Some)
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    U32StrOrNumVisitor.visit_i64(value).map(Some)
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    if value.is_empty() {
      Ok(None)
    } else {
      U32StrOrNumVisitor.visit_str(value).map(Some)
    }
  }
}

struct OptU32InnerVisitor;

impl Visitor<'_> for OptU32InnerVisitor {
  type Value = Option<u32>;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("a u32 integer, decimal string, empty string, or null")
  }

  fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    U32StrOrNumVisitor.visit_u64(value).map(Some)
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    U32StrOrNumVisitor.visit_i64(value).map(Some)
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    if value.is_empty() {
      Ok(None)
    } else {
      U32StrOrNumVisitor.visit_str(value).map(Some)
    }
  }
}

/// Optional variant of [`u32_str_or_num`] that also treats `null` and `""` as `None`.
pub(crate) mod opt_u32_str_or_num {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<u32>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => serializer.collect_str(v),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<u32>, D::Error> {
    deserializer.deserialize_option(OptU32StrOrNumVisitor)
  }
}

struct BoolStrOrBoolVisitor;

impl Visitor<'_> for BoolStrOrBoolVisitor {
  type Value = bool;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("a boolean or boolean string (\"true\" / \"false\")")
  }

  fn visit_bool<E: Error>(self, value: bool) -> Result<Self::Value, E> {
    Ok(value)
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    match value {
      "true" => Ok(true),
      "false" => Ok(false),
      _ => Err(E::custom(format_args!("invalid boolean string `{value}`"))),
    }
  }
}

/// Serializes a `bool` as a JSON boolean and deserializes from either a JSON boolean or
/// `"true"` / `"false"` string (used for `PositionRisk.isAutoAddMargin`).
pub(crate) mod bool_str_or_bool {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(value: &bool, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_bool(*value)
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    deserializer.deserialize_any(BoolStrOrBoolVisitor)
  }
}

struct StrOrIntVisitor;

impl Visitor<'_> for StrOrIntVisitor {
  type Value = Utf8Bytes;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("a string or integer identifier")
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    Ok(Utf8Bytes::copy_from_str(value))
  }

  fn visit_string<E: Error>(self, value: String) -> Result<Self::Value, E> {
    Ok(crate::utf8_from_string(value))
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    Ok(format_utf8bytes!("{value}"))
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    Ok(format_utf8bytes!("{value}"))
  }
}

/// Serializes a [`Utf8Bytes`] as a JSON string and deserializes from either a string or integer
/// (for fields like `IncomeRecord.tranId` that may appear as either type on wire).
pub(crate) mod utf8_or_int {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Utf8Bytes,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(value.as_str())
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Utf8Bytes, D::Error> {
    deserializer.deserialize_any(StrOrIntVisitor)
  }
}

struct OptStrOrIntVisitor;

impl<'de> Visitor<'de> for OptStrOrIntVisitor {
  type Value = Option<Utf8Bytes>;

  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("an optional string or integer identifier")
  }

  fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
    Ok(None)
  }

  fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
    deserializer.deserialize_any(StrOrIntVisitor).map(Some)
  }

  fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
    StrOrIntVisitor.visit_str(value).map(Some)
  }

  fn visit_string<E: Error>(self, value: String) -> Result<Self::Value, E> {
    StrOrIntVisitor.visit_string(value).map(Some)
  }

  fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
    StrOrIntVisitor.visit_i64(value).map(Some)
  }

  fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
    StrOrIntVisitor.visit_u64(value).map(Some)
  }
}

/// Optional variant of [`utf8_or_int`].
pub(crate) mod opt_utf8_or_int {
  use super::*;

  #[inline]
  pub(crate) fn serialize<S: Serializer>(
    value: &Option<Utf8Bytes>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    match value {
      Some(v) => serializer.serialize_str(v.as_str()),
      None => serializer.serialize_none(),
    }
  }

  #[inline]
  pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Option<Utf8Bytes>, D::Error> {
    deserializer.deserialize_option(OptStrOrIntVisitor)
  }
}

/// Deserializes a JSON `null` or array into a [`ThinVec<T>`] (treating `null` as empty).
pub(crate) mod thin_vec_or_null {
  use super::*;

  #[inline]
  pub(crate) fn serialize<T: Serialize, S: Serializer>(
    value: &ThinVec<T>,
    serializer: S,
  ) -> Result<S::Ok, S::Error> {
    value.serialize(serializer)
  }

  #[inline]
  pub(crate) fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<ThinVec<T>, D::Error> {
    Ok(Option::<ThinVec<T>>::deserialize(deserializer)?.unwrap_or_default())
  }
}

/// Owned value buffer used only when a JSON object places discriminator-dependent fields before
/// its discriminator tag (`"e"`, `"method"`, or `"stream"`).
///
/// Preserves exact entry order and duplicate map keys via `Vec<(Self, Self)>` so inner
/// `Deserialize` implementations enforce `strict-serde` duplicate/unknown-field rules identically
/// to the zero-allocation streaming fast path.
pub(crate) enum BufferedValue {
  Null,
  Bool(bool),
  I64(i64),
  U64(u64),
  I128(i128),
  U128(u128),
  F64(f64),
  Char(char),
  Str(String),
  Bytes(Vec<u8>),
  Seq(Vec<Self>),
  Map(Vec<(Self, Self)>),
}

impl BufferedValue {
  #[inline]
  pub(crate) fn deserialize_into<T, E>(self) -> Result<T, E>
  where
    T: DeserializeOwned,
    E: Error,
  {
    T::deserialize(BufferedDeserializer::<E>::new(self))
  }
}

impl<'de> Deserialize<'de> for BufferedValue {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    struct BufferedValueVisitor;

    impl<'de> Visitor<'de> for BufferedValueVisitor {
      type Value = BufferedValue;

      fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any valid value")
      }

      fn visit_bool<E: Error>(self, v: bool) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bool(v))
      }

      fn visit_i64<E: Error>(self, v: i64) -> Result<Self::Value, E> {
        Ok(BufferedValue::I64(v))
      }

      fn visit_u64<E: Error>(self, v: u64) -> Result<Self::Value, E> {
        Ok(BufferedValue::U64(v))
      }

      fn visit_i128<E: Error>(self, v: i128) -> Result<Self::Value, E> {
        Ok(BufferedValue::I128(v))
      }

      fn visit_u128<E: Error>(self, v: u128) -> Result<Self::Value, E> {
        Ok(BufferedValue::U128(v))
      }

      fn visit_f64<E: Error>(self, v: f64) -> Result<Self::Value, E> {
        Ok(BufferedValue::F64(v))
      }

      fn visit_char<E: Error>(self, v: char) -> Result<Self::Value, E> {
        Ok(BufferedValue::Char(v))
      }

      fn visit_str<E: Error>(self, v: &str) -> Result<Self::Value, E> {
        Ok(BufferedValue::Str(String::from(v)))
      }

      fn visit_string<E: Error>(self, v: String) -> Result<Self::Value, E> {
        Ok(BufferedValue::Str(v))
      }

      fn visit_bytes<E: Error>(self, v: &[u8]) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bytes(Vec::from(v)))
      }

      fn visit_byte_buf<E: Error>(self, v: Vec<u8>) -> Result<Self::Value, E> {
        Ok(BufferedValue::Bytes(v))
      }

      fn visit_none<E: Error>(self) -> Result<Self::Value, E> {
        Ok(BufferedValue::Null)
      }

      fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        BufferedValue::deserialize(deserializer)
      }

      fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
        Ok(BufferedValue::Null)
      }

      fn visit_newtype_struct<D: Deserializer<'de>>(
        self,
        deserializer: D,
      ) -> Result<Self::Value, D::Error> {
        BufferedValue::deserialize(deserializer)
      }

      fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(1024));
        while let Some(elem) = seq.next_element()? {
          items.push(elem);
        }
        Ok(BufferedValue::Seq(items))
      }

      fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut entries = Vec::with_capacity(map.size_hint().unwrap_or(0).min(1024));
        while let Some(entry) = map.next_entry()? {
          entries.push(entry);
        }
        Ok(BufferedValue::Map(entries))
      }
    }

    deserializer.deserialize_any(BufferedValueVisitor)
  }
}

pub(crate) struct BufferedDeserializer<E> {
  value: BufferedValue,
  _error: PhantomData<fn() -> E>,
}

impl<E> BufferedDeserializer<E> {
  #[inline]
  fn new(value: BufferedValue) -> Self {
    Self {
      value,
      _error: PhantomData,
    }
  }
}

impl<E: Error> IntoDeserializer<'_, E> for BufferedValue {
  type Deserializer = BufferedDeserializer<E>;

  #[inline]
  fn into_deserializer(self) -> Self::Deserializer {
    BufferedDeserializer::new(self)
  }
}

impl<'de, E: Error> Deserializer<'de> for BufferedDeserializer<E> {
  type Error = E;

  fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.value {
      BufferedValue::Null => visitor.visit_unit(),
      BufferedValue::Bool(v) => visitor.visit_bool(v),
      BufferedValue::I64(v) => visitor.visit_i64(v),
      BufferedValue::U64(v) => visitor.visit_u64(v),
      BufferedValue::I128(v) => visitor.visit_i128(v),
      BufferedValue::U128(v) => visitor.visit_u128(v),
      BufferedValue::F64(v) => visitor.visit_f64(v),
      BufferedValue::Char(v) => visitor.visit_char(v),
      BufferedValue::Str(v) => visitor.visit_string(v),
      BufferedValue::Bytes(v) => visitor.visit_byte_buf(v),
      BufferedValue::Seq(items) => visitor.visit_seq(SeqDeserializer::new(items.into_iter())),
      BufferedValue::Map(entries) => visitor.visit_map(MapDeserializer::new(entries.into_iter())),
    }
  }

  fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    match self.value {
      BufferedValue::Null => visitor.visit_none(),
      other => visitor.visit_some(Self::new(other)),
    }
  }

  fn deserialize_newtype_struct<V: Visitor<'de>>(
    self,
    _name: &'static str,
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    visitor.visit_newtype_struct(self)
  }

  fn deserialize_enum<V: Visitor<'de>>(
    self,
    _name: &'static str,
    _variants: &'static [&'static str],
    visitor: V,
  ) -> Result<V::Value, Self::Error> {
    match self.value {
      BufferedValue::Str(s) => visitor.visit_enum(StringDeserializer::new(s)),
      BufferedValue::Map(entries) => visitor.visit_enum(MapAccessDeserializer::new(
        MapDeserializer::new(entries.into_iter()),
      )),
      other => Self::new(other).deserialize_any(visitor),
    }
  }

  fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    drop(self.value);
    visitor.visit_unit()
  }

  serde::forward_to_deserialize_any! {
    bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
    bytes byte_buf unit unit_struct seq tuple tuple_struct map struct identifier
  }
}
