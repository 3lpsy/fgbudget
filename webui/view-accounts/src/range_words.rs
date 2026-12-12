//! What the range tools say: the days they start with, what is wrong with a span and what a
//! read of the bank did.
use fgbudget_webui_model::{Account, BankRangeAccount, BankRangeReturned, Date};

/// The two tools of the banks' menu: both ask one connection for a named span of days.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RangeTool {
    /// Imports what the bank returns, as a sync does.
    Sync,
    /// Answers what the bank returns as a CSV and imports nothing.
    Export,
}

impl RangeTool {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Sync => "Sync range",
            Self::Export => "Export range",
        }
    }

    pub(crate) fn action(self) -> &'static str {
        match self {
            Self::Sync => "Sync",
            Self::Export => "Export",
        }
    }

    pub(crate) fn hint(self) -> &'static str {
        match self {
            Self::Sync => {
                "Asks the bank for these days again and imports what is missing. It uses the connection's requests of the day."
            }
            Self::Export => {
                "Reads these days from the bank as a CSV. Nothing is imported. It uses the connection's requests of the day."
            }
        }
    }
}

/// The week up to today, as the two fields hold days.
pub(crate) fn default_span(today: Date) -> (String, String) {
    let from = Date::from_days(today.days() - 7);
    (from.to_string(), today.to_string())
}

/// The span the fields hold, or what is wrong with it. None while a field is not a day yet.
pub(crate) fn span(from: &str, to: &str) -> Result<Option<(Date, Date)>, &'static str> {
    let (Ok(from), Ok(to)) = (from.parse::<Date>(), to.parse::<Date>()) else {
        return Ok(None);
    };
    if from > to {
        return Err("This is before the start.");
    }
    Ok(Some((from, to)))
}

/// Why rows were left out, in words; a reason this page does not know reads as the server
/// named it.
pub(crate) fn reason_words(reason: &str) -> &str {
    match reason {
        "pending" => "not posted yet",
        "before_start" => "before the link's start",
        "deleted" => "deleted in the budget",
        "locked" => "reconciled",
        "dropped" => "dropped by a rule",
        "unusable" => "unusable",
        "refused" => "refused by the budget",
        "merge_refused" => "merge refused",
        other => other,
    }
}

/// The name of a budget account, or a neutral one when the list no longer has it.
pub(crate) fn name_of(accounts: &[Account], id: &str) -> String {
    let found = accounts.iter().find(|account| account.id == id);
    found.map_or_else(|| "An account".to_owned(), |account| account.name.clone())
}

/// What the bank returned for one account: `3 posted and 1 pending, Mar 5 to Mar 7`.
pub(crate) fn returned_words(returned: &BankRangeReturned) -> String {
    if !returned.reported {
        return "The bank did not report this account.".to_owned();
    }
    let pending = match returned.pending {
        0 => String::new(),
        count => format!(" and {count} pending"),
    };
    let days = match (returned.oldest, returned.newest) {
        (Some(oldest), Some(newest)) if oldest == newest => format!(", all on {}", oldest.short()),
        (Some(oldest), Some(newest)) => format!(", {} to {}", oldest.short(), newest.short()),
        _ => String::new(),
    };
    format!("{} posted{pending}{days}", returned.posted)
}

/// What importing one account's rows did, with the skipped ones by reason.
pub(crate) fn imported_words(account: &BankRangeAccount) -> String {
    let counts = format!(
        "{} added, {} updated, {} unchanged, {} skipped",
        account.added, account.updated, account.unchanged, account.skipped
    );
    if account.skipped_reasons.is_empty() {
        return counts;
    }
    let why: Vec<String> = account
        .skipped_reasons
        .iter()
        .map(|skip| format!("{} {}", skip.count, reason_words(&skip.reason)))
        .collect();
    format!("{counts} ({})", why.join(", "))
}

/// Where the possible duplicates a range sync found went, when it found any.
pub(crate) fn duplicates_words(count: u32) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 possible duplicate is in the inbox.".to_owned()),
        count => Some(format!("{count} possible duplicates are in the inbox.")),
    }
}

/// The CSV as an address a link downloads: every byte but letters, digits and `-_.~` escaped.
pub(crate) fn csv_href(csv: &str) -> String {
    let mut href = String::from("data:text/csv;charset=utf-8,");
    for byte in csv.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            href.push(char::from(byte));
        } else {
            href.push_str(&format!("%{byte:02X}"));
        }
    }
    href
}
