use crate::format::MINUS;
use crate::style::style;

/// Why typed text is not an amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    /// Something other than digits, one decimal mark, group marks and a sign.
    NotANumber,
    /// More digits after the mark than the currency has.
    TooPrecise,
    TooLarge,
}

impl ParseError {
    pub fn message(self) -> &'static str {
        match self {
            Self::Empty => "Enter an amount",
            Self::NotANumber => "Not an amount",
            Self::TooPrecise => match style().places() {
                0 => "Whole amounts only",
                1 => "One decimal at most",
                2 => "Two decimals at most",
                3 => "Three decimals at most",
                _ => "Four decimals at most",
            },
            Self::TooLarge => "Too large",
        }
    }
}

/// The largest amount upstream's client keeps exactly: 2^51 - 1 minor units.
const MAX_AMOUNT: i64 = (1 << 51) - 1;

/// Typed text to minor units. In `comma-dot` it accepts `42.5`, `1,234.50`, `12,50`, `-12`,
/// `−12`, `$12` and `.5`.
pub fn parse(text: &str) -> Result<i64, ParseError> {
    let style = style();
    let text = text.trim();
    let (is_negative, text) = match text.strip_prefix(['-', MINUS]) {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let text = text.trim_start();
    let text = text.strip_prefix(style.symbol()).unwrap_or(text);
    if text.is_empty() {
        return Err(ParseError::Empty);
    }
    // As an Actual client reads it: the last point or comma starts the fraction, unless it is
    // the group mark with three digits or more after it.
    let (whole, fraction) = match text.rfind(['.', ',']) {
        Some(at) if !(text[at..].starts_with(style.group_mark()) && text.len() - at > 3) => {
            (&text[..at], &text[at + 1..])
        }
        _ => (text, ""),
    };
    let whole: String = whole.chars().filter(|c| !style.is_group(*c)).collect();
    let is_digits = |part: &str| part.chars().all(|c| c.is_ascii_digit());
    if !is_digits(&whole) || !is_digits(fraction) || (whole.is_empty() && fraction.is_empty()) {
        return Err(ParseError::NotANumber);
    }
    let places = usize::from(style.places());
    if fraction.len() > places {
        return Err(ParseError::TooPrecise);
    }
    let whole: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().map_err(|_| ParseError::TooLarge)?
    };
    // Fewer digits than the currency has are its leading ones: `.5` is fifty cents.
    let fraction: i64 = format!("{fraction:0<places$}").parse().unwrap_or(0);
    let unit = i64::try_from(style.unit()).unwrap_or(1);
    let minor = whole
        .checked_mul(unit)
        .and_then(|value| value.checked_add(fraction))
        .filter(|value| *value <= MAX_AMOUNT)
        .ok_or(ParseError::TooLarge)?;
    Ok(if is_negative { -minor } else { minor })
}

/// The typed text with its sign turned, for a keyboard without a minus key such as a phone's
/// decimal pad: a leading minus comes off, or one goes on.
pub fn flip_sign(text: &str) -> String {
    let text = text.trim();
    match text.strip_prefix(['-', MINUS]) {
        Some(rest) => rest.trim_start().to_owned(),
        None => format!("-{}", text.strip_prefix('+').unwrap_or(text)),
    }
}
