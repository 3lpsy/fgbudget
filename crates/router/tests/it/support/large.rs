//! A household's five years as one sync log: what a long-lived budget weighs. Every account,
//! payee, category and amount is invented; ids are plain so a test can name any row.

use chrono::{DateTime, Datelike, Days, Months, NaiveDate, Utc};
use fgbudget_sync_proto::MessageEnvelope;

use super::budget::{NODE_A, envelope};

pub const ACCOUNTS: usize = 10;
/// The last two accounts are off budget.
pub const ON_BUDGET: usize = 8;
pub const GROUPS: usize = 15;
pub const CATEGORIES_PER_GROUP: usize = 10;
pub const PAYEES: usize = 2_000;
pub const RULES: usize = 300;
/// Entries a person would count: a split is one, a transfer is one.
pub const ENTRIES: usize = 25_000;
pub const DAYS: u64 = 1_825;
pub const MONTHS: u32 = 61;

/// The first millisecond of the log: before any wall clock of a test, so no clock refuses it.
const FIRST_MILLIS: i64 = 1_717_200_000_000;

fn text(value: impl std::fmt::Display) -> String {
    format!("S:{value}")
}

fn number(value: i64) -> String {
    format!("N:{value}")
}

/// The messages of the whole budget, in the order a client would have written them.
pub struct Log {
    pub messages: Vec<MessageEnvelope>,
    /// The day of the first entry.
    pub first_day: NaiveDate,
    /// Top-level transactions with no category in an on-budget account.
    pub uncategorized: Vec<String>,
}

impl Log {
    fn set(&mut self, dataset: &str, row: &str, cells: &[(&str, String)]) {
        for (column, value) in cells {
            let millis = FIRST_MILLIS + self.messages.len() as i64;
            let at = DateTime::from_timestamp_millis(millis).unwrap();
            let stamp = format!("{}-0000-{NODE_A}", at.format("%Y-%m-%dT%H:%M:%S%.3fZ"));
            self.messages
                .push(envelope(&stamp, dataset, row, column, value));
        }
    }

    fn accounts(&mut self) {
        for index in 0..ACCOUNTS {
            let id = format!("acct-{index}");
            let cells = [
                ("name", text(format!("Account {index}"))),
                ("offbudget", number(i64::from(index >= ON_BUDGET))),
                ("closed", number(0)),
                ("sort_order", number(index as i64 * 1024)),
            ];
            self.set("accounts", &id, &cells);
            let payee = format!("payee-acct-{index}");
            let transfer = [("name", text("")), ("transfer_acct", text(&id))];
            self.set("payees", &payee, &transfer);
            self.set("payee_mapping", &payee, &[("targetId", text(&payee))]);
        }
    }

    fn categories(&mut self) {
        for group in 0..GROUPS {
            let id = format!("group-{group}");
            let is_income = number(i64::from(group == 0));
            let cells = [
                ("name", text(format!("Invented group {group}"))),
                ("is_income", is_income.clone()),
                ("sort_order", number(group as i64 * 1024)),
                ("hidden", number(0)),
            ];
            self.set("category_groups", &id, &cells);
            for index in 0..CATEGORIES_PER_GROUP {
                let category = format!("cat-{group}-{index}");
                let cells = [
                    ("name", text(format!("Invented category {group} {index}"))),
                    ("cat_group", text(&id)),
                    ("is_income", is_income.clone()),
                    ("sort_order", number(index as i64 * 1024)),
                    ("hidden", number(0)),
                ];
                self.set("categories", &category, &cells);
                let mapping = [("transferId", text(&category))];
                self.set("category_mapping", &category, &mapping);
            }
        }
    }

    fn payees(&mut self) {
        for index in 0..PAYEES {
            let id = format!("payee-{index}");
            let name = text(format!("Invented payee {index:04}"));
            self.set("payees", &id, &[("name", name)]);
            self.set("payee_mapping", &id, &[("targetId", text(&id))]);
        }
    }

    fn rules(&mut self) {
        for index in 0..RULES {
            let payee = format!("payee-{index}");
            let category = format!("cat-{}-{}", 1 + index % 14, index % 10);
            let conditions =
                format!(r#"[{{"op":"is","field":"payee","value":"{payee}","type":"id"}}]"#);
            let actions =
                format!(r#"[{{"op":"set","field":"category","value":"{category}","type":"id"}}]"#);
            let cells = [
                ("stage", "0:".to_owned()),
                ("conditions_op", text("and")),
                ("conditions", text(conditions)),
                ("actions", text(actions)),
            ];
            self.set("rules", &format!("rule-{index}"), &cells);
        }
    }

    fn budgets(&mut self) {
        let first = self.first_day.with_day(1).unwrap();
        for offset in 0..MONTHS {
            let month = first + Months::new(offset);
            let yyyymm = i64::from(month.year()) * 100 + i64::from(month.month());
            for group in 1..GROUPS {
                for index in 0..CATEGORIES_PER_GROUP {
                    let category = format!("cat-{group}-{index}");
                    let cells = [
                        ("month", number(yyyymm)),
                        ("category", text(&category)),
                        ("amount", number(40_000 + (index as i64) * 1_000)),
                    ];
                    self.set("zero_budgets", &format!("{yyyymm}-{category}"), &cells);
                }
            }
        }
    }

    /// The cells every transaction row has.
    fn row(account: &str, date: i64, amount: i64, sort: i64) -> Vec<(&'static str, String)> {
        vec![
            ("acct", text(account)),
            ("date", number(date)),
            ("amount", number(amount)),
            ("cleared", number(1)),
            ("sort_order", number(sort)),
        ]
    }

    fn entries(&mut self) {
        for entry in 0..ENTRIES {
            let day = self.first_day + Days::new(entry as u64 * DAYS / ENTRIES as u64);
            let date = i64::from(day.year()) * 10_000 + i64::from(day.month() * 100 + day.day());
            let id = format!("tx-{entry:05}");
            let from = entry % ON_BUDGET;
            let account = format!("acct-{from}");
            let amount = -(500 + (entry as i64 * 37) % 20_000);
            let sort = entry as i64 * 1024;
            let payee = format!("payee-{}", entry % PAYEES);
            let mut cells = Self::row(&account, date, amount, sort);
            match entry % 20 {
                0 => {
                    cells.extend([
                        ("description", text(&payee)),
                        ("isParent", number(1)),
                        ("isChild", number(0)),
                    ]);
                    self.set("transactions", &id, &cells);
                    let third = amount / 3;
                    for (part, share) in [third, third, amount - 2 * third].into_iter().enumerate()
                    {
                        let mut cells = Self::row(&account, date, share, sort - part as i64 - 1);
                        let category = format!("cat-{}-{part}", 1 + (entry + part) % 14);
                        cells.extend([
                            ("description", text(&payee)),
                            ("category", text(category)),
                            ("isParent", number(0)),
                            ("isChild", number(1)),
                            ("parent_id", text(&id)),
                        ]);
                        self.set("transactions", &format!("{id}-{part}"), &cells);
                    }
                }
                1 => {
                    let to = (from + 1 + (entry / 20) % (ACCOUNTS - 1)) % ACCOUNTS;
                    let other = format!("{id}-t");
                    cells.extend([
                        ("description", text(format!("payee-acct-{to}"))),
                        ("transferred_id", text(&other)),
                        ("isParent", number(0)),
                        ("isChild", number(0)),
                    ]);
                    // Money that leaves the budget is spending and carries a category.
                    if to >= ON_BUDGET {
                        cells.push(("category", text(format!("cat-{}-0", 1 + entry % 14))));
                    }
                    self.set("transactions", &id, &cells);
                    let mut cells = Self::row(&format!("acct-{to}"), date, -amount, sort);
                    cells.extend([
                        ("description", text(format!("payee-acct-{from}"))),
                        ("transferred_id", text(&id)),
                        ("isParent", number(0)),
                        ("isChild", number(0)),
                    ]);
                    self.set("transactions", &other, &cells);
                }
                _ => {
                    cells.extend([
                        ("description", text(&payee)),
                        ("isParent", number(0)),
                        ("isChild", number(0)),
                    ]);
                    if entry % 50 == 7 {
                        self.uncategorized.push(id.clone());
                    } else if entry % 25 == 3 {
                        cells[2] = ("amount", number(-amount * 12));
                        cells.push(("category", text(format!("cat-0-{}", entry % 10))));
                    } else {
                        let category = format!("cat-{}-{}", 1 + entry % 14, (entry / 14) % 10);
                        cells.push(("category", text(category)));
                    }
                    if entry % 7 == 0 {
                        cells.push(("notes", text(format!("invented note {entry}"))));
                    }
                    if entry % 3 == 0 {
                        let imported = text(format!("INVENTED PAYEE {:04}", entry % PAYEES));
                        cells.push(("imported_description", imported));
                        cells.push(("financial_id", text(format!("bank-{entry}"))));
                    }
                    self.set("transactions", &id, &cells);
                }
            }
        }
    }
}

/// The whole log, ending today so the budget's months are the ones the server shows.
pub fn log() -> Log {
    let today = Utc::now().date_naive();
    let mut log = Log {
        messages: Vec::new(),
        first_day: today - Days::new(DAYS),
        uncategorized: Vec::new(),
    };
    log.accounts();
    log.categories();
    log.payees();
    log.rules();
    log.budgets();
    log.entries();
    log
}
