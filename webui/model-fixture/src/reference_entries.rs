//! The lines of a reference document that name a purchase: a day and an amount.
use fgbudget_webui_model::Date;

/// One line that names a purchase: its day and its amount, positive minor units.
pub(super) struct Entry {
    pub line: String,
    pub date: Date,
    pub amount: i64,
}

fn amount_of(word: &str) -> Option<i64> {
    let word = word.trim_start_matches('$').trim_end_matches([',', ';']);
    let (whole, cents) = word.split_once('.')?;
    let is_digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    if !is_digits(whole) || cents.len() != 2 || !is_digits(cents) {
        return None;
    }
    whole
        .parse::<i64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(cents.parse::<i64>().ok()?)
}

pub(super) fn dates<'a>(text: &'a str, format: &'a str) -> impl Iterator<Item = Date> + 'a {
    text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '.' | '-' | '/')))
        .filter_map(move |word| {
            word.parse()
                .or_else(|_| Date::from_pattern(word, format))
                .ok()
        })
}

/// Every line with an ISO or budget-formatted day and a positive amount.
pub(super) fn entries(text: &str, format: &str) -> Vec<Entry> {
    text.lines()
        .filter_map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            let date = dates(line, format).next()?;
            let amount = words.iter().rev().find_map(|word| amount_of(word))?;
            (amount > 0).then(|| Entry {
                line: line.trim().to_owned(),
                date,
                amount,
            })
        })
        .collect()
}
