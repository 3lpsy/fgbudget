use fgbudget_webui_component_kit::Tone;
use fgbudget_webui_model::{
    Date, MailBulkAction, MailBulkDone, MailIgnoredBy, MailMessage, MailSource, MailState, ago,
};

/// Unix seconds of an RFC 3339 time: `2026-11-15T18:20:00Z`, with fractions or an offset.
pub(crate) fn unix_of(time: &str) -> Option<i64> {
    let day: Date = time.get(..10)?.parse().ok()?;
    let mut parts = time
        .get(11..19)?
        .split(':')
        .map(|part| part.parse::<i64>().ok());
    let (hours, minutes, seconds) = (parts.next()??, parts.next()??, parts.next()??);
    // Fractions of a second say nothing a page shows.
    let zone = time.get(19..)?;
    let zone = zone.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let offset = match zone {
        "Z" | "z" => 0,
        _ => {
            let sign = if zone.starts_with('-') { -1 } else { 1 };
            let zone_hours: i64 = zone.get(1..3)?.parse().ok()?;
            let zone_minutes: i64 = zone.get(4..6)?.parse().ok()?;
            sign * (zone_hours * 3_600 + zone_minutes * 60)
        }
    };
    Some(day.unix() + hours * 3_600 + minutes * 60 + seconds - offset)
}

/// The day a message came, in UTC as the server keeps it.
pub(crate) fn received_day(message: &MailMessage) -> Option<Date> {
    unix_of(&message.received_at).map(|unix| Date::from_days(unix.div_euclid(86_400)))
}

/// How long ago a message came: `3 hours ago`, or the time as sent when it does not read.
pub(crate) fn received_words(message: &MailMessage, now: i64) -> String {
    unix_of(&message.received_at).map_or_else(|| message.received_at.clone(), |then| ago(now, then))
}

/// What became of a message, in a word or a few: why it waits, who set it aside.
pub(crate) fn state_words(message: &MailMessage) -> &'static str {
    match (message.state, message.reason, message.ignored_by) {
        (MailState::Attention, Some(reason), _) => reason.label(),
        (MailState::Ignored, _, Some(by)) => by.label(),
        (state, _, _) => state.label(),
    }
}

/// The tone of a message's state: what waits stands out, what is settled recedes.
pub(crate) fn state_tone(state: MailState) -> Tone {
    match state {
        MailState::Attention => Tone::Warn,
        MailState::Matched | MailState::Created => Tone::Accent,
        MailState::Pending | MailState::Ignored => Tone::Plain,
    }
}

/// Which reader found a value, or a person: `Pattern`. Empty when nothing was found.
pub(crate) fn source_words(source: Option<MailSource>) -> &'static str {
    source.map(MailSource::label).unwrap_or_default()
}

/// Whether a person may still set the message aside: it waits or is pending.
pub(crate) fn is_ignorable(message: &MailMessage) -> bool {
    message.state.is_waiting()
}

/// Whether a restore brings it back: only a person's ignore is taken back.
pub(crate) fn is_restorable(message: &MailMessage) -> bool {
    message.state == MailState::Ignored && message.ignored_by == Some(MailIgnoredBy::Person)
}

/// Whether reading it again can change anything: it waits, is pending or was set aside, and
/// its text is still kept.
pub(crate) fn is_rereadable(message: &MailMessage) -> bool {
    let is_open = message.state.is_waiting() || message.state == MailState::Ignored;
    is_open && message.ignored_by != Some(MailIgnoredBy::Refused)
}

/// The messages under the day they came, newest first, in the list's order.
pub(crate) fn by_day(messages: &[MailMessage], today: Date) -> Vec<(String, Vec<MailMessage>)> {
    let mut days: Vec<(String, Vec<MailMessage>)> = Vec::new();
    for message in messages {
        let label = received_day(message).map_or_else(String::new, |day| day.label(today));
        match days.last_mut() {
            Some((held, rows)) if *held == label => rows.push(message.clone()),
            _ => {
                let rows = vec![message.clone()];
                days.push((label, rows));
            }
        }
    }
    days
}

/// `14 messages` when all are shown, `The first 50` when the list goes on.
pub(crate) fn count_line(shown: usize, has_more: bool) -> String {
    match (shown, has_more) {
        (_, true) => format!("The first {shown}"),
        (1, false) => "1 message".to_owned(),
        _ => format!("{shown} messages"),
    }
}

/// `2 messages`, or `1 message`.
pub(crate) fn messages_words(count: usize) -> String {
    match count {
        1 => "1 message".to_owned(),
        _ => format!("{count} messages"),
    }
}

/// What a bulk action's toast says: what was done, and how many were left as they were.
pub(crate) fn bulk_words(action: MailBulkAction, done: &MailBulkDone) -> String {
    let (verb, after) = match action {
        MailBulkAction::Ignore => ("Ignored", ""),
        MailBulkAction::Restore => ("Restored", ""),
        MailBulkAction::Reprocess => ("Read", " again"),
        MailBulkAction::Delete => ("Deleted", ""),
    };
    let changed = messages_words(usize::try_from(done.changed).unwrap_or(usize::MAX));
    match done.skipped.len() {
        0 => format!("{verb} {changed}{after}"),
        skipped => format!("{verb} {changed}{after}, {skipped} left as they were"),
    }
}

/// How running one message again went: read, or left alone with the server's reason.
pub(crate) fn reread_words(done: &MailBulkDone) -> String {
    match done.skipped.first() {
        Some(skip) => format!("Not read again. {}", skip.reason),
        None => "Read again".to_owned(),
    }
}

/// The confirm button of a bulk delete.
pub(crate) fn delete_words(count: usize) -> String {
    format!("Delete {}", messages_words(count))
}
