//! A wait the bank imposes, said calmly and with when to come back.

/// Past this long a wait is the bank's daily ceiling, not the pause between two syncs.
const LONG_WAIT_SECS: u32 = 3_600;

/// What the linking sheet reads over its lines when the bank's day of requests is used.
pub(crate) const LINK_WAIT_TITLE: &str = "Today's bank requests are used up";
/// What stays true while the bank cannot be asked.
pub(crate) const LINK_WAIT_SAFE: &str =
    "Accounts you already linked stay linked, and everything imported so far is safe.";

/// How long a wait is, as said after "in": `a minute`, `15 min`, `about 3 hours`.
pub(crate) fn wait_length(retry_after_secs: Option<u32>) -> String {
    let minutes = retry_after_secs.unwrap_or(0).div_ceil(60);
    match minutes {
        0 | 1 => "a minute".to_owned(),
        2..60 => format!("{minutes} min"),
        60..90 => "about an hour".to_owned(),
        _ => format!("about {} hours", (minutes + 30) / 60),
    }
}

/// What the linking sheet says in place of the bank's accounts: why, and when to come back.
pub(crate) fn link_wait_words(retry_after_secs: Option<u32>) -> String {
    format!(
        "Your bank allows only a few requests a day. You can try again in {}.",
        wait_length(retry_after_secs)
    )
}

/// What "Sync now" says when nothing began: the banks were asked a moment ago, or the day's
/// requests are used.
pub(crate) fn sync_wait_words(retry_after_secs: Option<u32>) -> String {
    let length = wait_length(retry_after_secs);
    if retry_after_secs.is_some_and(|seconds| seconds > LONG_WAIT_SECS) {
        format!(
            "{LINK_WAIT_TITLE}. You can sync again in {length}. Everything imported so far is safe."
        )
    } else {
        format!("Your banks were checked a moment ago. You can sync again in {length}.")
    }
}

/// How long the sheet waits for the bank's accounts before it says it is still asking.
pub(crate) const STILL_ASKING_SECS: u32 = 5;
/// How long before the sheet stops waiting and offers to ask again.
pub(crate) const GIVE_UP_SECS: u32 = 20;
pub(crate) const STILL_ASKING: &str = "Still asking the bank\u{2026}";
pub(crate) const BANK_SILENT: &str = "The bank did not answer. Nothing was changed.";

/// What the linking sheet shows while the bank has not answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Patience {
    /// Placeholders alone: most answers come within a moment.
    Asking,
    /// Placeholders and the line that says the bank is still being asked.
    StillAsking,
    /// No more waiting: what happened and the way to ask again.
    GaveUp,
}

impl Patience {
    /// The line under the placeholders, empty while there is nothing to say.
    pub(crate) fn words(self) -> &'static str {
        match self {
            Self::Asking => "",
            Self::StillAsking => STILL_ASKING,
            Self::GaveUp => BANK_SILENT,
        }
    }
}

/// What the sheet shows after this many seconds without the bank's answer.
pub(crate) fn patience(waited_secs: u32) -> Patience {
    match waited_secs {
        secs if secs >= GIVE_UP_SECS => Patience::GaveUp,
        secs if secs >= STILL_ASKING_SECS => Patience::StillAsking,
        _ => Patience::Asking,
    }
}
