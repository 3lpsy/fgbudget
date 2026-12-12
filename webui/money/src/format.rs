use crate::style::{Style, style};

/// The minus sign of every negative amount: U+2212, as wide as a digit in tabular figures.
pub const MINUS: char = '\u{2212}';

/// Whole units with the style's group mark: threes, or the last three then twos in Indian
/// grouping (`1,00,000`).
fn grouped_with(units: u64, style: &Style) -> String {
    let digits = units.to_string();
    let length = digits.len();
    let mut out = String::with_capacity(length * 2);
    for (index, digit) in digits.chars().enumerate() {
        let left = length - index;
        let is_boundary = if style.is_indian() {
            left == 3 || (left > 3 && (left - 3).is_multiple_of(2))
        } else {
            left.is_multiple_of(3)
        };
        if index > 0 && is_boundary {
            out.push(style.group_mark());
        }
        out.push(digit);
    }
    out
}

/// A count with the budget's digit grouping.
pub fn grouped(units: u64) -> String {
    grouped_with(units, &style())
}

/// The digits of an amount without its sign. A style that hides fractions rounds to whole
/// units, halves away from zero; `has_fraction` false drops the fraction instead.
fn body(minor: i64, has_fraction: bool) -> String {
    let style = style();
    let (unit, magnitude) = (style.unit(), minor.unsigned_abs());
    if style.is_fraction_hidden() {
        return grouped_with((magnitude + unit / 2) / unit, &style);
    }
    let units = grouped_with(magnitude / unit, &style);
    if has_fraction && style.places() > 0 {
        let places = usize::from(style.places());
        format!(
            "{units}{}{:0places$}",
            style.decimal_mark(),
            magnitude % unit
        )
    } else {
        units
    }
}

fn sign(minor: i64) -> String {
    if minor < 0 {
        MINUS.to_string()
    } else {
        String::new()
    }
}

/// A table cell: `1,234.50`, or `−1,234.50` when negative.
pub fn amount(minor: i64) -> String {
    format!("{}{}", sign(minor), body(minor, true))
}

/// A cell without the fraction, for a column whose every amount is whole. It is dropped, not
/// rounded.
pub fn whole(minor: i64) -> String {
    format!("{}{}", sign(minor), body(minor, false))
}

/// A derived figure such as a mean, in a column without cents: rounded half away from zero,
/// where `whole` would cut it.
pub fn rounded(minor: i64) -> String {
    let unit = style().unit();
    let magnitude = minor.unsigned_abs().saturating_add(unit / 2) / unit * unit;
    let magnitude = i64::try_from(magnitude).unwrap_or(i64::MAX);
    whole(if minor < 0 { -magnitude } else { magnitude })
}

/// A cell that always says which way the money went: `+3,000.00`, `−84.50`, `0.00`.
pub fn signed(minor: i64) -> String {
    match minor {
        0 => body(0, true),
        value if value > 0 => format!("+{}", body(value, true)),
        value => format!("{MINUS}{}", body(value, true)),
    }
}

/// A large figure with the currency mark: `$420`, or `−$60.50`. The fraction shows only when
/// asked.
pub fn figure(minor: i64, has_fraction: bool) -> String {
    format!(
        "{}{}{}",
        sign(minor),
        style().symbol(),
        body(minor, has_fraction)
    )
}

/// A form field's text: no grouping and the style's decimal mark, so it parses back and a
/// keyboard can edit it. The fraction stays even where the style hides it.
pub fn plain(minor: i64) -> String {
    let style = style();
    let sign = if minor < 0 { "-" } else { "" };
    let (unit, magnitude) = (style.unit(), minor.unsigned_abs());
    if style.places() == 0 {
        return format!("{sign}{magnitude}");
    }
    let places = usize::from(style.places());
    let fraction = magnitude % unit;
    format!(
        "{sign}{}{}{fraction:0places$}",
        magnitude / unit,
        style.decimal_mark()
    )
}
