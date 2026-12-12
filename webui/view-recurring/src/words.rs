use fgbudget_webui_component_kit::Tone;
use fgbudget_webui_model::{
    Date, Id, RecurringDecision, RecurringFlags, RecurringItem, RecurringScan, RecurringStatus,
    RecurringSuggestion,
};
use fgbudget_webui_money::{amount, figure, is_fractional};

/// The order the list groups items in.
const ORDER: [RecurringStatus; 4] = [
    RecurringStatus::Active,
    RecurringStatus::Paused,
    RecurringStatus::Cancelled,
    RecurringStatus::Ended,
];

/// One amount, or a range with the end nearer zero first: `−98.00 to −126.00`.
pub(crate) fn expected(low: i64, high: i64) -> String {
    if low == high {
        return amount(low);
    }
    let (near, far) = if low.unsigned_abs() <= high.unsigned_abs() {
        (low, high)
    } else {
        (high, low)
    };
    format!("{} to {}", amount(near), amount(far))
}

/// A large figure, with cents only when it has some.
pub(crate) fn money(minor: i64) -> String {
    figure(minor, is_fractional(minor))
}

/// `Dec 14`, with the year when it is not this year's: `Mar 1, 2027`.
pub(crate) fn day_words(date: Date, today: Date) -> String {
    let year = date.month().year();
    if year == today.month().year() {
        date.short()
    } else {
        date.with_year()
    }
}

/// When an item falls due next, or that it has no date.
pub(crate) fn next_words(next: Option<Date>, today: Date) -> String {
    next.map_or_else(|| "No date".to_owned(), |date| day_words(date, today))
}

/// Each flag that is up with the tone of its tag, the ones that need a look first.
pub(crate) fn flag_tags(flags: RecurringFlags) -> Vec<(&'static str, Tone)> {
    let tone = |word: &str| match word {
        "Missed" | "Charged twice" => Tone::Negative,
        "New" => Tone::Accent,
        _ => Tone::Warn,
    };
    flags
        .words()
        .into_iter()
        .map(|word| (word, tone(word)))
        .collect()
}

/// The tag class of a status: paused stands out, what no longer costs recedes.
pub(crate) fn status_class(status: RecurringStatus) -> &'static str {
    match status {
        RecurringStatus::Active => "tag acc",
        RecurringStatus::Paused => "tag warn",
        RecurringStatus::Cancelled | RecurringStatus::Ended => "tag",
    }
}

/// The ids with `id` added, or taken away when it was there.
pub(crate) fn toggled(ids: &[Id], id: &str) -> Vec<Id> {
    if ids.iter().any(|held| held == id) {
        ids.iter().filter(|held| *held != id).cloned().collect()
    } else {
        let mut next = ids.to_vec();
        next.push(id.to_owned());
        next
    }
}

/// A suggestion's details on one line: `Weekly · Checking · next Nov 23 · 72%`.
pub(crate) fn suggestion_line(found: &RecurringSuggestion, today: Date) -> String {
    let mut parts = vec![found.cadence.label().to_owned()];
    parts.extend(found.account.clone());
    parts.push(format!("next {}", day_words(found.next_due, today)));
    parts.push(format!("{}%", found.confidence));
    parts.join(" · ")
}

/// The items under their status, in the list's order; a status with none is left out.
pub(crate) fn grouped(items: &[RecurringItem]) -> Vec<(RecurringStatus, Vec<RecurringItem>)> {
    ORDER
        .into_iter()
        .filter_map(|status| {
            let rows: Vec<RecurringItem> = items
                .iter()
                .filter(|item| item.status == status)
                .cloned()
                .collect();
            (!rows.is_empty()).then_some((status, rows))
        })
        .collect()
}

/// `60 items` when all are shown, `The first 50` when the list goes on.
pub(crate) fn count_line(shown: usize, has_more: bool, one: &str, many: &str) -> String {
    match (shown, has_more) {
        (_, true) => format!("The first {shown}"),
        (1, false) => format!("1 {one}"),
        _ => format!("{shown} {many}"),
    }
}

/// The button that sends a decision: `Confirm 2`, or the bare verb while nothing is ticked.
pub(crate) fn decide_words(action: RecurringDecision, count: usize) -> String {
    let verb = match action {
        RecurringDecision::Confirm => "Confirm",
        RecurringDecision::Dismiss => "Dismiss",
    };
    if count == 0 {
        verb.to_owned()
    } else {
        format!("{verb} {count}")
    }
}

/// What a decision's toast says: `Confirmed 2`, and how many were already decided.
pub(crate) fn decided_words(action: RecurringDecision, done: u32, skipped: usize) -> String {
    let verb = match action {
        RecurringDecision::Confirm => "Confirmed",
        RecurringDecision::Dismiss => "Dismissed",
    };
    match skipped {
        0 => format!("{verb} {done}"),
        _ => format!("{verb} {done}, {skipped} already decided"),
    }
}

/// What a scan's toast says it found.
pub(crate) fn scan_words(scan: RecurringScan) -> String {
    match (scan.found, scan.new) {
        (0, _) => "Nothing recurring found".to_owned(),
        (found, 0) => format!("Found {found}, none new"),
        (found, new) => format!("Found {found}, {new} new"),
    }
}

/// What the item menu offers in a status: its label, the status it sets and the toast.
pub(crate) fn moves(status: RecurringStatus) -> Vec<(&'static str, RecurringStatus, &'static str)> {
    let cancel = (
        "Mark cancelled",
        RecurringStatus::Cancelled,
        "Marked cancelled",
    );
    match status {
        RecurringStatus::Active => vec![("Pause", RecurringStatus::Paused, "Paused"), cancel],
        RecurringStatus::Paused => vec![("Resume", RecurringStatus::Active, "Resumed"), cancel],
        RecurringStatus::Cancelled | RecurringStatus::Ended => {
            vec![("Reactivate", RecurringStatus::Active, "Reactivated")]
        }
    }
}
