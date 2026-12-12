use fgbudget_webui_model::{BudgetRef, Notice, NoticeSeverity, ago};

/// A name of the server's own, read as words: `bank-sync` and `retry_at` lose their marks.
pub(crate) fn humanized(name: &str) -> String {
    let spaced = name.replace(['-', '_'], " ");
    let mut letters = spaced.trim().chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// The part of the server a notice comes from, as a person would name it.
pub(crate) fn source_name(source: &str) -> String {
    match source {
        "bank-sync" => "Bank sync".to_owned(),
        "worker" => "Background work".to_owned(),
        "declared" => "Budget setup files".to_owned(),
        "sync" => "Sync".to_owned(),
        other => humanized(other),
    }
}

/// How long until a Unix time, in the largest unit that fits: `in 8 min`, `in 3 hours`.
pub(crate) fn until(now: i64, then: i64) -> String {
    let seconds = (then - now).max(0);
    match seconds {
        0..60 => "in a moment".to_owned(),
        60..3_600 => format!("in {} min", seconds / 60),
        3_600..7_200 => "in 1 hour".to_owned(),
        7_200..86_400 => format!("in {} hours", seconds / 3_600),
        86_400..172_800 => "in 1 day".to_owned(),
        _ => format!("in {} days", seconds / 86_400),
    }
}

/// The stretch a repeated failure covers: `in the last hour`, `in 5 hours`, `in 2 days`.
fn stretch(seconds: i64) -> String {
    match seconds.max(0) {
        0..7_200 => "in the last hour".to_owned(),
        7_200..86_400 => format!("in {} hours", seconds / 3_600),
        86_400..172_800 => "in 1 day".to_owned(),
        _ => format!("in {} days", seconds / 86_400),
    }
}

fn joined(parts: Vec<String>) -> String {
    let kept: Vec<String> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    kept.join(" · ")
}

/// The one line under a notice: whose budget if not the open one, where from, how often, when.
pub(crate) fn seen_line(notice: &Notice, budget: &str, now: i64) -> String {
    let last = ago(now, notice.last_seen_at);
    let source = source_name(&notice.source);
    if notice.count > 1 {
        let often = format!(
            "{} times {}",
            notice.count,
            stretch(now - notice.first_seen_at)
        );
        joined(vec![
            budget.to_owned(),
            source,
            often,
            format!("latest {last}"),
        ])
    } else {
        joined(vec![budget.to_owned(), source, last])
    }
}

/// The line under several notices about the same thing, newest first.
pub(crate) fn group_line(notices: &[Notice], now: i64) -> String {
    let Some(newest) = notices.first() else {
        return String::new();
    };
    let times: u64 = notices.iter().map(|notice| notice.count).sum();
    let latest = notices
        .iter()
        .map(|notice| notice.last_seen_at)
        .max()
        .unwrap_or(newest.last_seen_at);
    joined(vec![
        source_name(&newest.source),
        format!("{} notices", notices.len()),
        format!("{times} times in all"),
        format!("latest {}", ago(now, latest)),
    ])
}

/// The worst severity among notices shown as one.
pub(crate) fn worst(notices: &[Notice]) -> NoticeSeverity {
    let rank = |severity: NoticeSeverity| match severity {
        NoticeSeverity::Info => 0,
        NoticeSeverity::Warning => 1,
        NoticeSeverity::Error => 2,
    };
    notices
        .iter()
        .map(|notice| notice.severity)
        .max_by_key(|severity| rank(*severity))
        .unwrap_or(NoticeSeverity::Info)
}

/// Whose budget a notice is about, when that is not the open one. Nothing for the open
/// budget, for the server's own notices and while the budgets are not known.
pub(crate) fn budget_label(
    budget_id: Option<&str>,
    open: Option<&str>,
    budgets: Option<&[BudgetRef]>,
) -> String {
    let (Some(id), Some(budgets)) = (budget_id, budgets) else {
        return String::new();
    };
    if Some(id) == open {
        return String::new();
    }
    budgets
        .iter()
        .find(|budget| budget.id == id)
        .map_or_else(|| "Another budget".to_owned(), |budget| budget.name.clone())
}

/// What the unread count says aloud.
pub(crate) fn unread_words(unread: u64) -> String {
    match unread {
        0 => "No unread notifications".to_owned(),
        1 => "1 unread notification".to_owned(),
        count => format!("{count} unread notifications"),
    }
}

/// What the toast says after several were marked read.
pub(crate) fn marked_words(count: usize) -> String {
    match count {
        0 => "Nothing was unread".to_owned(),
        1 => "Marked 1 as read".to_owned(),
        count => format!("Marked {count} as read"),
    }
}
