use fgbudget_orm::bank_connection::Status;
use fgbudget_orm::{bank_account_link, bank_connection};

use crate::Settings;
use crate::institution::{self, NEUTRAL_LABEL};
use crate::sync::is_stale;

pub use fgbudget_bank_sync_api::{ConnectionState, ConnectionView, LinkView};

/// A connection and its links as the API shows them.
pub(crate) fn connection_view(
    row: bank_connection::Model,
    links: &[bank_account_link::Model],
    is_syncing: bool,
    settings: &Settings,
) -> ConnectionView {
    let own = || links.iter().filter(|link| link.connection_id == row.id);
    let institutions = institution::counted(own());
    let links: Vec<LinkView> = own()
        .map(|link| LinkView {
            institution: institution::of_link(link),
            external_id: link.external_id.clone(),
            external_name: link.external_name.clone(),
            account_id: link.account_id.clone(),
            sync_start: link.sync_start.clone(),
            last_balance: link.last_balance,
            last_balance_at: link.last_balance_at,
            balance_date: link.balance_date,
            last_change_at: link.last_change_at,
            is_feed_behind: is_stale(link, settings),
        })
        .collect();
    let state = match Status::parse(&row.status) {
        _ if is_syncing => ConnectionState::Syncing,
        Status::Working => ConnectionState::Working,
        Status::NeedsReconnect => ConnectionState::NeedsReconnect,
        Status::Failed => ConnectionState::Failed,
    };
    ConnectionView {
        id: row.id,
        created_at: row.created_at,
        // The stored name is the last sync's; the links say it sooner after a change.
        institution: institution::label(&institutions)
            .or(row.institution)
            .unwrap_or_else(|| NEUTRAL_LABEL.to_owned()),
        institutions,
        state,
        last_sync_at: row.last_sync_at,
        message: row.message,
        account_ids: links.iter().map(|link| link.account_id.clone()).collect(),
        links,
        notices: serde_json::from_str(&row.notices).unwrap_or_default(),
    }
}
