//! Exact base-10 decimal seam for AsterDEX V3 wire values.

use core::{
  fmt,
  ops::{Add, Neg, Sub},
  str::FromStr,
};

use packvec::Utf8Bytes;
use vitrina::View;

use crate::error::ParseDecimalError;

/// Exact base-10 decimal number serialized strictly as a JSON string on the wire.
///
/// AsterDEX encodes prices, quantities, funding rates, fees, balances, and position amounts as
/// base-10 decimal strings (up to 13 significant digits and scale 8 observed on live mainnet).
/// This transparent wrapper hides the underlying backend so the crate can swap decimal
/// implementations without changing the public API while preserving trailing fractional zeros for
/// lossless wire round-trips.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
pub struct Decimal(rust_decimal::Decimal);

impl Decimal {
  /// The additive identity (`0`).
  pub const ZERO: Self = Self(rust_decimal::Decimal::ZERO);

  /// The multiplicative identity (`1`).
  pub const ONE: Self = Self(rust_decimal::Decimal::ONE);

  /// The value `10`.
  pub const TEN: Self = Self(rust_decimal::Decimal::TEN);

  /// Constructs a `Decimal` from raw 96-bit mantissa parts, sign flag, and base-10 scale (`0..=28`).
  #[inline]
  pub const fn from_parts(lo: u32, mid: u32, hi: u32, negative: bool, scale: u32) -> Self {
    Self(rust_decimal::Decimal::from_parts(
      lo, mid, hi, negative, scale,
    ))
  }

  /// Parses plain or scientific base-10 notation without rounding.
  ///
  /// Fractional trailing zeroes are retained when the value fits, and removed only as needed to
  /// represent it. Values that cannot be represented exactly are rejected.
  #[inline]
  pub fn from_str_exact(s: &str) -> Result<Self, ParseDecimalError> {
    parse_exact(s).map(Self).map_err(ParseDecimalError::new)
  }

  /// Constructs a `Decimal` from a scaled signed integer (`unscaled * 10^-decimals`).
  ///
  /// Returns `None` if `decimals > 28` or the value overflows 96-bit decimal precision.
  #[inline]
  pub fn from_scaled_i64(unscaled: i64, decimals: u8) -> Option<Self> {
    rust_decimal::Decimal::try_from_i128_with_scale(i128::from(unscaled), u32::from(decimals))
      .ok()
      .map(Self)
  }

  /// Constructs a `Decimal` from a scaled unsigned integer (`unscaled * 10^-decimals`).
  ///
  /// Returns `None` if `decimals > 28` or the value overflows 96-bit decimal precision.
  #[inline]
  pub fn from_scaled_u64(unscaled: u64, decimals: u8) -> Option<Self> {
    rust_decimal::Decimal::try_from_i128_with_scale(i128::from(unscaled), u32::from(decimals))
      .ok()
      .map(Self)
  }

  /// Returns `true` if the value is zero.
  #[inline]
  pub const fn is_zero(&self) -> bool {
    self.0.is_zero()
  }

  /// Returns `true` if the value is strictly less than zero.
  #[inline]
  pub const fn is_negative(&self) -> bool {
    self.0.is_sign_negative() && !self.0.is_zero()
  }

  /// Returns `true` if the value is strictly greater than zero.
  #[inline]
  pub const fn is_positive(&self) -> bool {
    self.0.is_sign_positive() && !self.0.is_zero()
  }

  /// Returns the number of fractional digits preserved by this value.
  #[inline]
  pub const fn scale(&self) -> u32 {
    self.0.scale()
  }

  /// Returns the absolute value of `self`.
  #[inline]
  pub fn abs(self) -> Self {
    Self(self.0.abs())
  }

  /// Strips trailing fractional zeros (for example, `"100.00"` becomes `"100"`).
  #[inline]
  pub fn normalize(self) -> Self {
    Self(self.0.normalize())
  }

  /// Checked addition, returning `None` on overflow.
  #[inline]
  pub fn checked_add(self, rhs: Self) -> Option<Self> {
    self.0.checked_add(rhs.0).map(Self)
  }

  /// Checked subtraction, returning `None` on overflow.
  #[inline]
  pub fn checked_sub(self, rhs: Self) -> Option<Self> {
    self.0.checked_sub(rhs.0).map(Self)
  }

  /// Checked multiplication, returning `None` on overflow.
  #[inline]
  pub fn checked_mul(self, rhs: Self) -> Option<Self> {
    self.0.checked_mul(rhs.0).map(Self)
  }

  /// Checked division, returning `None` on division by zero or overflow.
  #[inline]
  pub fn checked_div(self, rhs: Self) -> Option<Self> {
    self.0.checked_div(rhs.0).map(Self)
  }
}

fn parse_exact(input: &str) -> Result<rust_decimal::Decimal, rust_decimal::Error> {
  const MAX_MANTISSA: u128 = (1_u128 << 96) - 1;
  const MAX_SCALE: i128 = 28;

  let invalid = || rust_decimal::Error::from("invalid decimal syntax");
  let (significand, exponent) = match input.find(['e', 'E']) {
    Some(index) => (&input[..index], Some(&input[index + 1..])),
    None => (input, None),
  };
  let (negative, significand) = match significand.as_bytes().first() {
    Some(b'-') => (true, &significand[1..]),
    Some(b'+') => (false, &significand[1..]),
    _ => (false, significand),
  };

  let mut fractional_digits = 0_usize;
  let mut digit_count = 0_usize;
  let mut significant_digits = 0_usize;
  let mut trailing_zeroes = 0_usize;
  let mut point = false;
  let mut saw_digit = false;
  for byte in significand.bytes() {
    match byte {
      b'0'..=b'9' => {
        saw_digit = true;
        digit_count += 1;
        fractional_digits += usize::from(point);
        if byte != b'0' || significant_digits != 0 {
          significant_digits += 1;
          if byte == b'0' {
            trailing_zeroes += 1;
          } else {
            trailing_zeroes = 0;
          }
        }
      }
      b'.' if !point => point = true,
      b'_' if saw_digit => {}
      _ => return Err(invalid()),
    }
  }
  if !saw_digit {
    return Err(invalid());
  }

  let exponent = if let Some(exponent) = exponent {
    let (negative_exponent, digits) = match exponent.as_bytes().first() {
      Some(b'-') => (true, &exponent[1..]),
      Some(b'+') => (false, &exponent[1..]),
      _ => (false, exponent),
    };
    if digits.is_empty() {
      return Err(invalid());
    }
    let mut value = 0_i128;
    for byte in digits.bytes() {
      if !byte.is_ascii_digit() {
        return Err(invalid());
      }
      value = value
        .saturating_mul(10)
        .saturating_add(i128::from(byte - b'0'));
    }
    if negative_exponent { -value } else { value }
  } else {
    0
  };

  let mut scale = (fractional_digits as i128).saturating_sub(exponent);
  if significant_digits == 0 {
    return Ok(rust_decimal::Decimal::from_parts(
      0,
      0,
      0,
      negative,
      scale.clamp(0, MAX_SCALE) as u32,
    ));
  }

  // Only trailing zeroes can be discarded without changing the value. First make the scale and
  // significant-digit count fit, then check the 96-bit bound itself.
  let trim = scale
    .saturating_sub(MAX_SCALE)
    .max((significant_digits as i128) - 29)
    .max(0);
  if trim > 0 && (trim > trailing_zeroes as i128 || trim > scale) {
    return Err(rust_decimal::Error::Underflow);
  }
  scale -= trim;
  let keep_digits = digit_count - trim as usize;
  let mut seen_digits = 0_usize;
  let mut mantissa = 0_u128;
  for byte in significand.bytes() {
    if byte.is_ascii_digit() {
      if seen_digits < keep_digits {
        mantissa = mantissa * 10 + u128::from(byte - b'0');
      }
      seen_digits += 1;
    }
  }
  if mantissa > MAX_MANTISSA {
    if scale <= 0 || trim == trailing_zeroes as i128 {
      return Err(rust_decimal::Error::ExceedsMaximumPossibleValue);
    }
    mantissa /= 10;
    scale -= 1;
  }

  if scale < 0 {
    let zeroes = -scale;
    if zeroes > MAX_SCALE {
      return Err(rust_decimal::Error::ExceedsMaximumPossibleValue);
    }
    for _ in 0..zeroes {
      if mantissa > MAX_MANTISSA / 10 {
        return Err(rust_decimal::Error::ExceedsMaximumPossibleValue);
      }
      mantissa *= 10;
    }
    scale = 0;
  }

  Ok(rust_decimal::Decimal::from_parts(
    mantissa as u32,
    (mantissa >> 32) as u32,
    (mantissa >> 64) as u32,
    negative,
    scale as u32,
  ))
}

impl fmt::Display for Decimal {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    self.0.fmt(f)
  }
}

impl FromStr for Decimal {
  type Err = ParseDecimalError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s)
  }
}

impl TryFrom<&str> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: &str) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s)
  }
}

impl TryFrom<Utf8Bytes> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: Utf8Bytes) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
impl TryFrom<std::string::String> for Decimal {
  type Error = ParseDecimalError;

  #[inline]
  fn try_from(s: std::string::String) -> Result<Self, ParseDecimalError> {
    Self::from_str_exact(s.as_str())
  }
}

macro_rules! impl_from_int {
  ($($int:ty),* $(,)?) => {
    $(
      impl From<$int> for Decimal {
        #[inline]
        fn from(value: $int) -> Self {
          Self(rust_decimal::Decimal::from(value))
        }
      }
    )*
  };
}

impl_from_int!(u8, u16, u32, u64, i8, i16, i32, i64);

impl Neg for Decimal {
  type Output = Self;

  #[inline]
  fn neg(self) -> Self::Output {
    Self(-self.0)
  }
}

impl Add for Decimal {
  type Output = Self;

  #[inline]
  fn add(self, rhs: Self) -> Self::Output {
    Self(self.0 + rhs.0)
  }
}

impl Sub for Decimal {
  type Output = Self;

  #[inline]
  fn sub(self, rhs: Self) -> Self::Output {
    Self(self.0 - rhs.0)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::de::{Error, Visitor};
  use serde::{Deserialize, Deserializer, Serialize, Serializer};

  struct DecimalVisitor;

  impl Visitor<'_> for DecimalVisitor {
    type Value = Decimal;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
      formatter.write_str("a base-10 decimal string")
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
      Decimal::from_str_exact(value).map_err(E::custom)
    }
  }

  impl Serialize for Decimal {
    #[inline]
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
      S: Serializer,
    {
      rust_decimal::serde::str::serialize(&self.0, serializer)
    }
  }

  impl<'de> Deserialize<'de> for Decimal {
    #[inline]
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
      D: Deserializer<'de>,
    {
      deserializer.deserialize_str(DecimalVisitor)
    }
  }
};

#[cfg(test)]
mod tests {
  use super::Decimal;
  use std::string::ToString;

  #[test]
  fn exact_plain_and_scientific_values_preserve_scale() {
    for (input, expected, scale) in [
      ("0E-10", "0.0000000000", 10),
      ("1.3E-7", "0.00000013", 8),
      ("100.00", "100.00", 2),
      ("1.00e+1", "10.0", 1),
      ("1e+2", "100", 0),
      ("1e-28", "0.0000000000000000000000000001", 28),
      ("10e-29", "0.0000000000000000000000000001", 28),
      (
        "79228162514264337593543950335",
        "79228162514264337593543950335",
        0,
      ),
      (
        "792281625142643375935439503350e-1",
        "79228162514264337593543950335",
        0,
      ),
      ("-1_000.00", "-1000.00", 2),
      (
        "0e-999999999999999999999999999999999",
        "0.0000000000000000000000000000",
        28,
      ),
      ("0e+999999999999999999999999999999999", "0", 0),
    ] {
      let decimal = Decimal::from_str_exact(input).unwrap();
      assert_eq!(decimal.to_string(), expected, "{input}");
      assert_eq!(decimal.scale(), scale, "{input}");
      assert_eq!(input.parse::<Decimal>().unwrap(), decimal, "{input}");
    }
  }

  #[test]
  fn rejects_unrepresentable_and_invalid_values() {
    for input in [
      "1e-29",
      "0.00000000000000000000000000001",
      "79228162514264337593543950336",
      "79228162514264337593543950336.0",
      "1e999999999999999999999999999999999",
      "1e-999999999999999999999999999999999",
      "",
      ".",
      "1e",
      "1e+",
      "1e2e3",
      "1.2.3",
      "_1",
      "1 2",
    ] {
      assert!(Decimal::from_str_exact(input).is_err(), "{input}");
      assert!(input.parse::<Decimal>().is_err(), "{input}");
    }
  }

  #[cfg(feature = "serde")]
  #[test]
  fn serde_requires_strings_and_uses_exact_parser() {
    for (input, expected) in [
      (r#""1.3E-7""#, "0.00000013"),
      (r#""100.00""#, "100.00"),
      (r#""10e-29""#, "0.0000000000000000000000000001"),
    ] {
      let value: Decimal = serde_json::from_str(input).unwrap();
      assert_eq!(value.to_string(), expected);
    }
    for input in ["1", "1.25", r#""1e-29""#] {
      assert!(serde_json::from_str::<Decimal>(input).is_err(), "{input}");
    }
  }
}
