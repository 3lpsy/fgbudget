/// Why a decimal amount was refused. It never repeats the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AmountError {
    #[error("an amount is not a plain decimal with the currency's precision")]
    Malformed,
    #[error("an amount is too large")]
    TooLarge,
}

/// No receipt is for more than this many minor units; a larger figure is a misread.
const MAX_MINOR: i64 = 1_000_000_000_000;

/// Decimal places of a currency's minor unit: 2 unless ISO 4217 says otherwise.
pub fn minor_digits(currency: &str) -> u32 {
    match currency {
        "BIF" | "CLP" | "DJF" | "GNF" | "ISK" | "JPY" | "KMF" | "KRW" | "PYG" | "RWF" | "UGX"
        | "UYI" | "VND" | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    }
}

/// A decimal string as integer minor units, by digits alone: `-?digits` or `-?digits.digits`,
/// with at most `digits` decimal places. Anything finer is refused, never rounded, and no
/// float is involved.
pub fn parse_minor(text: &str, digits: u32) -> Result<i64, AmountError> {
    let (is_negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (whole, fraction) = match unsigned.split_once('.') {
        Some((_, "")) => return Err(AmountError::Malformed),
        Some(parts) => parts,
        None => (unsigned, ""),
    };
    let is_digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let places = u32::try_from(fraction.len()).map_err(|_| AmountError::Malformed)?;
    if whole.is_empty() || !is_digits(whole) || !is_digits(fraction) || places > digits {
        return Err(AmountError::Malformed);
    }
    let mut minor: i64 = 0;
    let padding = (places..digits).map(|_| b'0');
    for byte in whole.bytes().chain(fraction.bytes()).chain(padding) {
        minor = minor
            .checked_mul(10)
            .and_then(|value| value.checked_add(i64::from(byte - b'0')))
            .filter(|value| *value <= MAX_MINOR)
            .ok_or(AmountError::TooLarge)?;
    }
    Ok(if is_negative { -minor } else { minor })
}
