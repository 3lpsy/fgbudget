use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_model::{Account, SyncState, ago};
use fgbudget_webui_sitemap::Place;

pub(crate) fn icon(place: Place) -> Icon {
    match place {
        Place::Budget => Icon::Budget,
        Place::Transactions => Icon::List,
        Place::Inbox => Icon::Inbox,
        Place::Accounts => Icon::Bank,
        Place::Recurring => Icon::Calendar,
        Place::Mail => Icon::Mail,
        Place::Reference => Icon::Book,
        Place::Assistant => Icon::Spark,
        Place::Categories => Icon::Tag,
        Place::Reports => Icon::Chart,
        Place::Rules => Icon::Bolt,
        Place::Payees => Icon::Users,
        Place::Notifications => Icon::Bell,
        Place::Logs => Icon::Terminal,
        Place::Settings => Icon::Sliders,
        Place::More => Icon::Dots,
    }
}

/// The one line that says how fresh the bank data is, and whether it needs someone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SyncSummary {
    pub text: String,
    pub needs_attention: bool,
}

/// A bank that needs a new sign-in outranks everything; otherwise the newest sync speaks.
pub(crate) fn sync_summary(accounts: &[Account], now: i64) -> SyncSummary {
    let stale = accounts
        .iter()
        .filter(|account| {
            matches!(
                account.sync.state,
                SyncState::NeedsReconnect | SyncState::Failed
            )
        })
        .count();
    let newest = accounts
        .iter()
        .filter_map(|account| account.sync.last_sync_at)
        .max();
    match (stale, newest) {
        (1, _) => SyncSummary {
            text: "1 bank needs you".to_owned(),
            needs_attention: true,
        },
        (2.., _) => SyncSummary {
            text: format!("{stale} banks need you"),
            needs_attention: true,
        },
        (0, Some(newest)) => SyncSummary {
            text: format!("Synced {}", ago(now, newest)),
            needs_attention: false,
        },
        (0, None) => SyncSummary {
            text: "No bank linked".to_owned(),
            needs_attention: false,
        },
    }
}
