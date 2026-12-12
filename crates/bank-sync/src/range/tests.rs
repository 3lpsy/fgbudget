//! The range a person names and the CSV of an export. Every bank and payee is invented.

use chrono::NaiveDate;
use fgbudget_simplefin::{Account, AccountSet};

use super::csv::{HEADER, cell, csv};
use super::input::date_range;
use crate::BankSyncError;

fn day(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

#[test]
fn range_is_its_days_as_utc_midnights_with_the_end_exclusive() {
    let today = day("2026-03-10");
    let range = date_range(day("2026-03-05"), day("2026-03-07"), today, 90).unwrap();
    assert_eq!((range.start(), range.end()), (1_772_668_800, 1_772_928_000));
    let one = date_range(day("2026-03-05"), day("2026-03-05"), today, 90).unwrap();
    assert_eq!(one.end() - one.start(), 86_400);
}

#[test]
fn range_is_refused_backwards_past_tomorrow_or_longer_than_the_bridge_reads() {
    let today = day("2026-03-10");
    let refused = |from: &str, to: &str, max| date_range(day(from), day(to), today, max);
    assert!(matches!(
        refused("2026-03-07", "2026-03-05", 90),
        Err(BankSyncError::Invalid("the range ends before it starts"))
    ));
    assert!(refused("2026-03-05", "2026-03-11", 90).is_ok());
    assert!(matches!(
        refused("2026-03-05", "2026-03-12", 90),
        Err(BankSyncError::Invalid("the range ends after tomorrow"))
    ));
    // Both ends count: three days fit a limit of three and not one of two.
    assert!(refused("2026-03-05", "2026-03-07", 3).is_ok());
    assert!(matches!(
        refused("2026-03-05", "2026-03-07", 2),
        Err(BankSyncError::RangeTooLong { max_days: 2 })
    ));
}

#[test]
fn csv_cell_guards_formulas_and_quotes_what_would_split_a_line() {
    assert_eq!(cell("Pelican Grocery"), "Pelican Grocery");
    assert_eq!(cell(""), "");
    // A signed number stays one; signed text would run as a formula.
    assert_eq!(cell("-12.34"), "-12.34");
    assert_eq!(cell("-12.34 refund"), "'-12.34 refund");
    assert_eq!(cell("=SUM(A1)"), "'=SUM(A1)");
    assert_eq!(cell("+1"), "'+1");
    assert_eq!(cell("@lantern"), "'@lantern");
    assert_eq!(cell("\tcell"), "'\tcell");
    assert_eq!(cell("a,b"), "\"a,b\"");
    assert_eq!(cell("say \"hi\""), "\"say \"\"hi\"\"\"");
    assert_eq!(cell("=1,2"), "\"'=1,2\"");
}

const ANSWER: &str = r#"{
  "connections": [{"conn_id": "CON-1", "name": "Harbor Credit Union"}],
  "accounts": [{
    "id": "ACT-1", "name": "Everyday, Checking", "currency": "USD", "balance": "10.00",
    "balance-date": 1772712000, "conn_id": "CON-1",
    "transactions": [
      {"id": "T-1", "posted": 1772712000, "transacted_at": 1772625600, "amount": "-12.34",
       "description": "=SUM(A1)", "payee": "Pelican \"Grocery\"", "memo": "+1 line\nnext",
       "pending": false, "extra": {"category": "food"}},
      {"id": "T-2", "posted": 0, "amount": "5", "description": "@hold", "pending": true}
    ]}]}"#;

#[test]
fn csv_has_one_line_a_transaction_with_the_bridges_fields_and_both_days() {
    let set: AccountSet = serde_json::from_str(ANSWER).unwrap();
    let accounts: Vec<&Account> = set.accounts.iter().collect();
    let text = csv(&accounts, &set.connections);
    let lines: Vec<&str> = text.split("\r\n").collect();
    assert_eq!(lines.len(), 4, "a header, two rows and the last line's end");
    assert_eq!(lines[0], HEADER.join(","));
    assert_eq!(
        lines[1],
        "ACT-1,\"Everyday, Checking\",Harbor Credit Union,CON-1,USD,T-1,1772712000,2026-03-05,\
         1772625600,2026-03-04,-12.34,'=SUM(A1),\"Pelican \"\"Grocery\"\"\",\"'+1 line\nnext\",\
         false,\"{\"\"category\"\":\"\"food\"\"}\""
    );
    // A pending row keeps its 0 and has no day; what the bridge left out stays empty.
    assert_eq!(
        lines[2],
        "ACT-1,\"Everyday, Checking\",Harbor Credit Union,CON-1,USD,T-2,0,,,,5,'@hold,,,true,"
    );
    assert_eq!(lines[3], "");
}
