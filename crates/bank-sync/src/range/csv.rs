//! The bridge's transactions as CSV: every field as it came, plus the two times as UTC days.

use chrono::DateTime;
use fgbudget_simplefin::{Account, Connection};

use crate::institution;

pub(crate) const HEADER: [&str; 16] = [
    "account_id",
    "account_name",
    "institution",
    "conn_id",
    "currency",
    "transaction_id",
    "posted",
    "posted_date",
    "transacted_at",
    "transacted_date",
    "amount",
    "description",
    "payee",
    "memo",
    "pending",
    "extra",
];

/// Whether a cell is a plain number, which a spreadsheet reads as one whatever its sign.
fn is_number(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let mut parts = digits.splitn(2, '.');
    let is_digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    parts.next().is_some_and(is_digits) && parts.next().is_none_or(is_digits)
}

/// One cell. Text a spreadsheet would run as a formula gets a leading apostrophe, and a
/// cell holding a comma, a quote or a line break is quoted.
pub(crate) fn cell(text: &str) -> String {
    let is_formula = text.starts_with(['=', '+', '-', '@', '\t', '\r']) && !is_number(text);
    let guarded = if is_formula {
        format!("'{text}")
    } else {
        text.to_owned()
    };
    if guarded.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

fn line(cells: &[String]) -> String {
    let cells: Vec<String> = cells.iter().map(|text| cell(text)).collect();
    format!("{}\r\n", cells.join(","))
}

/// A Unix second as the bridge sent it, and its UTC day; both empty for none.
fn time(seconds: Option<i64>) -> (String, String) {
    let Some(seconds) = seconds else {
        return (String::new(), String::new());
    };
    let day = DateTime::from_timestamp(seconds, 0)
        .filter(|_| seconds > 0)
        .map(|time| time.date_naive().to_string());
    (seconds.to_string(), day.unwrap_or_default())
}

/// A header line and one line per transaction, accounts and rows in the bridge's order.
pub(crate) fn csv(accounts: &[&Account], connections: &[Connection]) -> String {
    let header: Vec<String> = HEADER.iter().map(|name| (*name).to_owned()).collect();
    let mut text = line(&header);
    for account in accounts {
        let institution = institution::of_account(account, connections);
        let institution = institution.map(|found| found.name).unwrap_or_default();
        for row in &account.transactions {
            let (posted, posted_date) = time(Some(row.posted));
            let (transacted_at, transacted_date) = time(row.transacted_at);
            let extra = row.extra.as_ref();
            let extra = extra.map(|extra| serde_json::to_string(extra).unwrap_or_default());
            text.push_str(&line(&[
                account.id.clone(),
                account.name.clone(),
                institution.clone(),
                account.conn_id.clone().unwrap_or_default(),
                account.currency.clone(),
                row.id.clone(),
                posted,
                posted_date,
                transacted_at,
                transacted_date,
                row.amount.to_string(),
                row.description.clone(),
                row.payee.clone().unwrap_or_default(),
                row.memo.clone().unwrap_or_default(),
                row.pending.map(|flag| flag.to_string()).unwrap_or_default(),
                extra.unwrap_or_default(),
            ]));
        }
    }
    text
}
