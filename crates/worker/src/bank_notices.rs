//! The standing notices of bank connections: one per bad state when a connection enters it,
//! taken out of the feed when no connection stands behind it any more.

use std::collections::HashMap;

use fgbudget_notices::{Notice, Source, codes, is_standing, messages, report, resolve};
use fgbudget_orm::bank_connection::Status;
use fgbudget_queries::list_bank_connections;
use serde_json::json;

use crate::Worker;

/// Per connection read in this pass: the host a refused redirect named, if that is why it failed.
pub(crate) type Reads = HashMap<String, Option<String>>;

/// The code a bad connection is filed under: a refused redirect when this pass read it so,
/// the code it was filed under while it was not read, else its state's own.
fn bad_code(
    state: Status,
    read: Option<&Option<String>>,
    kept: Option<(Status, &'static str)>,
) -> Option<&'static str> {
    let own = match state {
        Status::Working => return None,
        Status::NeedsReconnect => codes::BANK_NEEDS_RECONNECT,
        Status::Failed => codes::BANK_CONNECTION_FAILED,
    };
    Some(match (read, kept) {
        (Some(Some(_)), _) if state == Status::Failed => codes::BANK_REDIRECT_REFUSED,
        (Some(_), _) => own,
        (None, Some((before, code))) if before == state => code,
        (None, _) => own,
    })
}

/// The notice filed under `code`, with the host when a redirect was refused.
fn bank_notice(code: &'static str, connection_id: &str, host: Option<&str>) -> Notice {
    let notice = match code {
        codes::BANK_NEEDS_RECONNECT => {
            Notice::warning(Source::BankSync, code, messages::BANK_NEEDS_RECONNECT)
        }
        codes::BANK_REDIRECT_REFUSED => {
            Notice::error(Source::BankSync, code, messages::BANK_REDIRECT_REFUSED)
        }
        _ => Notice::error(Source::BankSync, code, messages::BANK_CONNECTION_FAILED),
    };
    let detail = match host {
        Some(host) => json!({ "connection_id": connection_id, "host": host }),
        None => json!({ "connection_id": connection_id }),
    };
    notice.with_detail(detail)
}

impl Worker {
    /// Files each connection that entered a bad state since the last look, whoever moved it
    /// there, and takes out the notices no connection of the file stands behind any more.
    /// What was seen is kept in memory: after a restart, the notice still open in the feed
    /// stands for a connection that is still bad, and it is not filed a second time.
    pub(crate) async fn settle_banks(&self, file_id: &str, reads: &Reads) {
        let Ok(rows) = list_bank_connections(&self.db, file_id).await else {
            return;
        };
        let mut entered = Vec::new();
        let mut filed_under = Vec::new();
        {
            let mut board = self.board();
            for row in &rows {
                let state = Status::parse(&row.status);
                let kept = board.bad_connections.get(&row.id).copied();
                let Some(code) = bad_code(state, reads.get(&row.id), kept) else {
                    board.bad_connections.remove(&row.id);
                    continue;
                };
                filed_under.push(code);
                let is_known = state != Status::Failed || reads.contains_key(&row.id);
                // An unread failure after restart must not make a guessed code authoritative.
                if is_known || kept.is_some() {
                    board.bad_connections.insert(row.id.clone(), (state, code));
                }
                if kept != Some((state, code)) {
                    entered.push((row.id.as_str(), code, kept.is_none(), is_known));
                }
            }
        }
        let file = Some(file_id);
        for (connection_id, code, is_first_look, is_known) in entered {
            let host = reads.get(connection_id).and_then(Option::as_deref);
            if is_first_look && self.is_filed_already(code, file, is_known).await {
                continue;
            }
            let notice = bank_notice(code, connection_id, host);
            report(&self.db, notice.for_budget(file_id)).await;
        }
        // Why a failed connection failed is known only once this pass has read every one.
        let failed = rows
            .iter()
            .filter(|row| Status::parse(&row.status) == Status::Failed);
        let is_known = failed.clone().all(|row| reads.contains_key(&row.id));
        let has_failed = failed.count() > 0;
        for code in [
            codes::BANK_NEEDS_RECONNECT,
            codes::BANK_CONNECTION_FAILED,
            codes::BANK_REDIRECT_REFUSED,
        ] {
            let is_failure = code != codes::BANK_NEEDS_RECONNECT;
            let is_unsure = is_failure && has_failed && !is_known;
            if !filed_under.contains(&code) && !is_unsure {
                resolve(&self.db, Source::BankSync, code, file).await;
            }
        }
        if !rows.is_empty() {
            self.token_accepted(file_id).await;
        }
    }

    /// An unread failure may stand under either code after restart. Once read, only its
    /// exact code counts, since settling may resolve the other notice.
    async fn is_filed_already(
        &self,
        code: &'static str,
        file: Option<&str>,
        is_known: bool,
    ) -> bool {
        let both = [codes::BANK_CONNECTION_FAILED, codes::BANK_REDIRECT_REFUSED];
        let asked = if !is_known && both.contains(&code) {
            both.to_vec()
        } else {
            vec![code]
        };
        for one in asked {
            if is_standing(&self.db, Source::BankSync, one, file).await {
                return true;
            }
        }
        false
    }
}
