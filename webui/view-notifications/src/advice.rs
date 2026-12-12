use fgbudget_webui_model::{Notice, NoticeSeverity};
use fgbudget_webui_sitemap::Place;
use serde_json::Value;

use crate::words::until;

/// A notice as the page shows it: what happened, what to do next, and the page that fixes it.
/// The words are the server's own (`crates/notices/src/messages.rs`); the page adds the way
/// there and what only it knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Advice {
    /// The first sentence of the server's message, without its full stop.
    pub happened: String,
    pub next: String,
    /// `next` is the page's wording, so Details shows the server's.
    pub is_reworded: bool,
    pub place: Option<Place>,
}

/// The server's message in its two parts: what happened, and what to do. A message of one
/// sentence, as an older server filed them, has no second part.
pub(crate) fn parts(message: &str) -> (&str, &str) {
    match message.split_once(". ") {
        Some((happened, next)) => (happened, next.trim()),
        None => (message.trim().trim_end_matches('.'), ""),
    }
}

fn number(notice: &Notice, name: &str) -> Option<i64> {
    notice.detail.as_ref()?.get(name).and_then(Value::as_i64)
}

fn text<'a>(notice: &'a Notice, name: &str) -> Option<&'a str> {
    notice.detail.as_ref()?.get(name).and_then(Value::as_str)
}

/// What a refused redirect asks for: the address allowed, if it is the provider's own, or a
/// new setup token.
fn redirect_words(host: Option<&str>) -> String {
    let to = host.unwrap_or("that address");
    format!(
        "If {to} is your bank provider's own, under the same domain, the person who runs the \
         server can allow it with simplefin.redirect_sibling_hosts. If not, connect the bank \
         again with a new setup token."
    )
}

/// The page where a person acts on a code (`crates/notices/src/codes.rs`), if one does.
fn place_of(code: &str) -> Option<Place> {
    match code {
        "bank-sync-failed"
        | "bank-needs-reconnect"
        | "bank-connection-failed"
        | "bank-redirect-refused"
        | "bank-setup-token-refused"
        | "bank-seed-failed" => Some(Place::Accounts),
        "categorizer-not-answering" => Some(Place::Settings),
        "inbox-refresh-failed" => Some(Place::Inbox),
        "reserved-category-name" => Some(Place::Categories),
        "backup-failed" | "declared-reconcile-failed" => Some(Place::Logs),
        _ => None,
    }
}

pub(crate) fn advice(notice: &Notice, now: i64) -> Advice {
    let (happened, next) = parts(&notice.message);
    let place = place_of(&notice.code);
    let told = |next: String, is_reworded: bool| Advice {
        happened: happened.to_owned(),
        next,
        is_reworded,
        place,
    };
    // What the stored sentence cannot say: how long the wait still is.
    if notice.code == "bank-request-limit"
        && let Some(at) = number(notice, "retry_at").filter(|at| *at > now)
    {
        let again = until(now, at);
        return told(
            format!("Nothing to do. Syncing starts again by itself {again}."),
            true,
        );
    }
    // The page names the address, and the setting only the person running the server has.
    if notice.code == "bank-redirect-refused" {
        return told(redirect_words(text(notice, "host")), true);
    }
    if !next.is_empty() {
        return told(next.to_owned(), false);
    }
    let fallback = match notice.severity {
        NoticeSeverity::Info => "Nothing to do.",
        _ => "If it keeps happening, tell the person who runs the server.",
    };
    told(fallback.to_owned(), false)
}

/// The page a notice links to. The log is offered to the server's admins only.
pub(crate) fn link(advice: &Advice, is_admin: bool) -> Option<Place> {
    advice
        .place
        .filter(|place| *place != Place::Logs || is_admin)
}
