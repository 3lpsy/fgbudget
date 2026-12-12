//! The standing notices: states that need a person, filed once when they begin and taken out
//! of the feed when they end. A failure of a run is `Worker::report`'s, and a bank
//! connection's notices are `bank_notices`'.

use fgbudget_inbox::Maintained;
use fgbudget_notices::{Notice, Source, codes, messages, report, resolve};
use serde_json::json;

use crate::Worker;

impl Worker {
    /// The configured setup token is of no use any more and the budget has no connection:
    /// one notice that stands until somebody connects the bank.
    pub(crate) async fn token_refused(&self, file_id: &str) {
        let notice = Notice::error(
            Source::BankSync,
            codes::BANK_SETUP_TOKEN_REFUSED,
            messages::BANK_SETUP_TOKEN_REFUSED,
        );
        report(&self.db, notice.for_budget(file_id)).await;
    }

    pub(crate) async fn token_accepted(&self, file_id: &str) {
        let code = codes::BANK_SETUP_TOKEN_REFUSED;
        resolve(&self.db, Source::BankSync, code, Some(file_id)).await;
    }

    /// One notice per run, however many transactions the model failed on, and none left
    /// once a run got its answers.
    pub(crate) async fn categorizer_checked(&self, file_id: &str, inbox: &Maintained) {
        let failed = inbox.unanswered + inbox.unusable + inbox.truncated;
        if failed > 0 {
            let message = if inbox.truncated > 0 {
                messages::CATEGORIZER_OUT_OF_ROOM.to_owned()
            } else if inbox.unanswered > 0 {
                messages::categorizer_silent()
            } else {
                messages::categorizer_unusable()
            };
            let detail = json!({
                "transactions_unanswered": inbox.unanswered,
                "transactions_unusable": inbox.unusable,
                "transactions_truncated": inbox.truncated,
                "transactions_skipped": inbox.skipped,
            });
            let notice = Notice::warning(Source::Worker, codes::CATEGORIZER_NOT_ANSWERING, message);
            report(&self.db, notice.with_detail(detail).for_budget(file_id)).await;
        } else if inbox.answered > 0 {
            let code = codes::CATEGORIZER_NOT_ANSWERING;
            resolve(&self.db, Source::Worker, code, Some(file_id)).await;
        }
    }
}
