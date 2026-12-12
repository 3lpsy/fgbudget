//! What the pretend server reads from a message's text: its total, date, order and sender,
//! and the details a transaction made from it keeps.
use fgbudget_webui_money::parse;

use fgbudget_webui_model::{Date, MailMessage};

/// How much of the text a transaction made from mail keeps in its details.
const DETAIL_LINES: usize = 6;

/// The amount on the line labelled as the total, as a purchase in minor units.
pub(super) fn total_of(text: &str) -> Option<i64> {
    let found = text.lines().find_map(|line| {
        // ASCII lowering keeps every byte where it was, so `at` is a place in `line` too.
        let lower = line.to_ascii_lowercase();
        let at = lower.find("total")?;
        if lower[..at].trim_end().ends_with("sub") {
            return None;
        }
        let after = line.get(at + "total".len()..)?;
        after.split_whitespace().rev().find_map(|word| {
            let word = word.trim_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != ',');
            // A figure without cents is a count or a code, not a total.
            if !word.contains('.') {
                return None;
            }
            parse(word).ok()
        })
    });
    found.filter(|minor| *minor != 0).map(|minor| -minor.abs())
}

/// The first `YYYY-MM-DD` the text holds.
pub(super) fn date_in(text: &str) -> Option<Date> {
    text.split_whitespace().find_map(|word| {
        let word = word.trim_matches(|c: char| !c.is_ascii_digit());
        word.parse().ok()
    })
}

/// The token after the word "order" that holds a digit: `Order #PB-30418` reads `PB-30418`.
pub(super) fn order_in(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.windows(2).find_map(|pair| {
        let label = pair[0].trim_matches(|c: char| !c.is_alphanumeric());
        let value = pair[1].trim_matches(|c: char| matches!(c, '#' | ':' | ',' | '.'));
        let is_order = label.eq_ignore_ascii_case("order");
        (is_order && value.chars().any(|c| c.is_ascii_digit())).then(|| value.to_owned())
    })
}

/// The sender's name, else the first part of its domain with a capital.
pub(super) fn merchant_of(message: &MailMessage) -> Option<String> {
    if let Some(name) = message.sender_name.clone() {
        return Some(name);
    }
    let domain = message.sender.as_deref()?.rsplit_once('@')?.1;
    let word = domain.split('.').next()?.replace('-', " ");
    let mut letters = word.chars();
    let first = letters.next()?.to_uppercase();
    Some(first.chain(letters).collect())
}

/// What a transaction made from mail keeps as its details: who, the order, and the text's
/// first lines.
pub(super) fn made_details(message: &MailMessage, text: Option<&str>) -> String {
    let mut parts: Vec<String> = Vec::new();
    parts.extend(message.merchant.clone());
    parts.extend(
        message
            .order_number
            .as_ref()
            .map(|order| format!("Order {order}")),
    );
    let lines = text.unwrap_or_default().lines().map(str::trim);
    let lines: Vec<&str> = lines
        .filter(|line| !line.is_empty())
        .take(DETAIL_LINES)
        .collect();
    if !lines.is_empty() {
        parts.push(lines.join("\n"));
    }
    parts.join("\n")
}
