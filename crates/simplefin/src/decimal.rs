use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, de};

use crate::AmountError;

/// The most decimal places a numeric string may carry.
const MAX_SCALE: u8 = 9;

/// A numeric string read exactly: an integer mantissa and the number of digits after the point.
/// No float is involved anywhere between the bank's text and the minor units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decimal {
    mantissa: i64,
    scale: u8,
}

impl Decimal {
    /// The amount in units of 10^-`digits`: cents for 2. A value with more decimal places than
    /// that is refused, never rounded.
    pub fn minor_units(self, digits: u8) -> Result<i64, AmountError> {
        if self.scale > digits {
            return Err(AmountError::TooPrecise);
        }
        let factor = 10_i64
            .checked_pow(u32::from(digits - self.scale))
            .ok_or(AmountError::Overflow)?;
        self.mantissa
            .checked_mul(factor)
            .ok_or(AmountError::Overflow)
    }
}

impl fmt::Display for Decimal {
    /// The number as it was read: its sign, its digits and every decimal place it carried.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.mantissa < 0 { "-" } else { "" };
        let scale = usize::from(self.scale);
        let digits = format!(
            "{:0>width$}",
            self.mantissa.unsigned_abs(),
            width = scale + 1
        );
        let (whole, fraction) = digits.split_at(digits.len() - scale);
        if fraction.is_empty() {
            write!(f, "{sign}{whole}")
        } else {
            write!(f, "{sign}{whole}.{fraction}")
        }
    }
}

impl FromStr for Decimal {
    type Err = AmountError;

    /// `-?digits` or `-?digits.digits`, and nothing else: no sign `+`, exponent, separator,
    /// space or bare point.
    fn from_str(text: &str) -> Result<Self, AmountError> {
        let (is_negative, unsigned) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (whole, fraction) = match unsigned.split_once('.') {
            Some((whole, fraction)) if !fraction.is_empty() => (whole, fraction),
            Some(_) => return Err(AmountError::Malformed),
            None => (unsigned, ""),
        };
        if whole.is_empty() || fraction.len() > usize::from(MAX_SCALE) {
            return Err(AmountError::Malformed);
        }
        let mut mantissa: i64 = 0;
        for byte in whole.bytes().chain(fraction.bytes()) {
            if !byte.is_ascii_digit() {
                return Err(AmountError::Malformed);
            }
            // Built negative, so the most negative value needs no special case.
            mantissa = mantissa
                .checked_mul(10)
                .and_then(|value| value.checked_sub(i64::from(byte - b'0')))
                .ok_or(AmountError::Overflow)?;
        }
        if !is_negative {
            mantissa = mantissa.checked_neg().ok_or(AmountError::Overflow)?;
        }
        let scale = u8::try_from(fraction.len()).map_err(|_| AmountError::Malformed)?;
        Ok(Self { mantissa, scale })
    }
}

impl<'de> Deserialize<'de> for Decimal {
    /// Only a JSON string: a JSON number would already have been through a float.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(de::Error::custom)
    }
}
