use fgbudget_config::Locale;
use fgbudget_extractors::ReadBudget;
use fgbudget_wire_meta::ApiError;

const SIGNS: [char; 3] = ['-', '+', '\u{2212}'];

/// A filter without search text does not need the budget's number format.
pub(crate) async fn budget_search_amount(
    budget: &mut ReadBudget<'_>,
    text: &str,
) -> Result<Option<i64>, ApiError> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let locale = budget.locale().await?;
    Ok(search_amount(text, &locale))
}

/// Minor units when a search reads as money in the configured format: `84.50`, `84`,
/// `1,250.5`, with or without a sign or the currency mark in front.
pub(crate) fn search_amount(text: &str, locale: &Locale) -> Option<i64> {
    let format = locale.number_format;
    let places = usize::from(locale.decimal_places);
    let text = text.trim().trim_start_matches(SIGNS);
    let text = text
        .strip_prefix(locale.currency_symbol.as_str())
        .unwrap_or(text)
        .trim_start_matches(SIGNS);
    // A typed space or apostrophe groups as the format's own mark does.
    let is_group = |c: char| c == format.group_mark();
    let typed = match format.group_mark() {
        '\u{a0}' => Some(' '),
        '\u{2019}' => Some('\''),
        _ => None,
    };
    let digits: String = text
        .chars()
        .filter(|c| !is_group(*c) && Some(*c) != typed)
        .collect();
    let (whole, fraction) = digits
        .split_once(format.decimal_mark())
        .unwrap_or((&digits, ""));
    let is_number = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    let is_money = !whole.is_empty()
        && whole.len() <= 12
        && fraction.len() <= places
        && is_number(whole)
        && is_number(fraction);
    if !is_money {
        return None;
    }
    let unit = 10_i64.checked_pow(u32::from(locale.decimal_places))?;
    let fraction = match places {
        0 => 0,
        _ => format!("{fraction:0<places$}").parse::<i64>().ok()?,
    };
    whole
        .parse::<i64>()
        .ok()?
        .checked_mul(unit)?
        .checked_add(fraction)
}
