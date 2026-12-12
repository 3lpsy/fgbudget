use chrono::{Datelike, NaiveDate};

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// The calendar dates written in `text`, in the order they appear, at most `max` of them.
/// Only unambiguous forms count: `2026-03-09`, `March 9, 2026`, `9 Mar 2026`. A numeric
/// `03/09/2026` could be either order and is left alone.
pub(crate) fn find_dates(text: &str, max: usize) -> Vec<NaiveDate> {
    let words = words(text);
    let mut dates = Vec::new();
    for index in 0..words.len() {
        if dates.len() >= max {
            break;
        }
        let found = iso_date(&words, index).or_else(|| named_date(&words, index));
        if let Some(date) = found.filter(is_plausible) {
            dates.push(date);
        }
    }
    dates
}

pub fn first_named_date(text: &str) -> Option<NaiveDate> {
    let words = words(text);
    (0..words.len())
        .filter_map(|index| named_date(&words, index))
        .find(is_plausible)
}

// Receipts are recent; a year far from now is a product code or a phone number.
fn is_plausible(date: &NaiveDate) -> bool {
    (2000..=2100).contains(&date.year())
}

// Runs of letters and digits; everything else separates.
fn words(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect()
}

fn number(word: Option<&&str>, digits: std::ops::RangeInclusive<usize>) -> Option<u32> {
    let word = word?;
    let is_number = digits.contains(&word.len()) && word.bytes().all(|b| b.is_ascii_digit());
    if is_number { word.parse().ok() } else { None }
}

// `2026-03-09` splits into three numeric words: four digits, two, two. A time zone or time
// that follows (`T10:15`) starts its own word only when a separator stands between.
fn iso_date(words: &[&str], index: usize) -> Option<NaiveDate> {
    let year = number(words.get(index), 4..=4)?;
    let month = number(words.get(index + 1), 2..=2)?;
    let day = words.get(index + 2).copied().and_then(|word| {
        // `09T10` is the day glued to an ISO time.
        let day = word.split(['T', 't']).next().unwrap_or(word);
        number(Some(&day), 2..=2)
    })?;
    NaiveDate::from_ymd_opt(i32::try_from(year).ok()?, month, day)
}

fn month(word: &str) -> Option<u32> {
    let word = word.to_ascii_lowercase();
    if word.len() < 3 {
        return None;
    }
    let position = MONTHS
        .iter()
        // A full name, its three-letter form, or `sept`.
        .position(|name| *name == word || (word.len() <= 4 && name.starts_with(&word)))?;
    u32::try_from(position + 1).ok()
}

// `9th` and `1st` are days too.
fn day(word: Option<&&str>) -> Option<u32> {
    let word = word?;
    let digits = word.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let suffix = &word[digits.len()..];
    let is_ordinal = matches!(suffix, "" | "st" | "nd" | "rd" | "th");
    let day = number(Some(&digits), 1..=2)?;
    (is_ordinal && (1..=31).contains(&day)).then_some(day)
}

// `March 9, 2026` first, then `9 March 2026`.
fn named_date(words: &[&str], index: usize) -> Option<NaiveDate> {
    let month = month(words.get(index)?)?;
    let after = day(words.get(index + 1)).zip(number(words.get(index + 2), 4..=4));
    let before = || {
        let previous = index.checked_sub(1)?;
        day(words.get(previous)).zip(number(words.get(index + 1), 4..=4))
    };
    let (day, year) = after.or_else(before)?;
    NaiveDate::from_ymd_opt(i32::try_from(year).ok()?, month, day)
}
