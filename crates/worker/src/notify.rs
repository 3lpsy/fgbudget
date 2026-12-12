use fgbudget_notices::{Notice, Source, codes, is_standing, messages, report, resolve};
use serde_json::json;

use crate::{Job, Worker};

/// Where a job's failure is filed in the notices feed, and the sentence people read.
fn kind(job: Job) -> (Source, &'static str, String) {
    let plain = |text: &str| text.to_owned();
    match job {
        Job::Schedule => (
            Source::Worker,
            codes::WORKER_PASS_FAILED,
            plain(messages::WORKER_PASS_FAILED),
        ),
        Job::BankSync => (
            Source::BankSync,
            codes::BANK_SYNC_FAILED,
            plain(messages::BANK_SYNC_FAILED),
        ),
        Job::Mail => (
            Source::Worker,
            codes::MAIL_INTAKE_FAILED,
            plain(messages::MAIL_INTAKE_FAILED),
        ),
        Job::Inbox => (
            Source::Worker,
            codes::INBOX_REFRESH_FAILED,
            plain(messages::INBOX_REFRESH_FAILED),
        ),
        Job::Recurring => (
            Source::Recurring,
            codes::RECURRING_CHECK_FAILED,
            plain(messages::RECURRING_CHECK_FAILED),
        ),
        Job::BankSeed => (
            Source::BankSync,
            codes::BANK_SEED_FAILED,
            plain(messages::BANK_SEED_FAILED),
        ),
        Job::Declared => (
            Source::Declared,
            codes::DECLARED_RECONCILE_FAILED,
            messages::declared_reconcile_failed(),
        ),
        Job::Prune => (
            Source::Worker,
            codes::RECORD_PRUNE_FAILED,
            plain(messages::RECORD_PRUNE_FAILED),
        ),
        Job::Backup => (
            Source::Worker,
            codes::BACKUP_FAILED,
            messages::backup_failed(),
        ),
    }
}
impl Worker {
    /// Files a job's failure in the notices feed, for the people of `file` or, without one,
    /// the admins. The error's text stays in the log: it may quote what a bank sent.
    pub(crate) fn notify(&self, job: Job, file: Option<&str>) {
        let (source, code, message) = kind(job);
        let mut notice =
            Notice::error(source, code, message).with_detail(json!({ "job": job.name() }));
        if let Some(file) = file {
            notice = notice.for_budget(file);
        }
        self.file_notice(notice);
    }

    /// Tells the people of a budget that a snapshot holds it without its latest changes
    /// packed: its blob and log are there, the ready-to-download copy is not.
    pub(crate) fn notify_unpacked(&self, file: &str) {
        let message = messages::BACKUP_BUDGET_NOT_PACKED;
        let notice = Notice::error(Source::Worker, codes::BACKUP_BUDGET_NOT_PACKED, message)
            .with_detail(json!({ "job": Job::Backup.name() }));
        self.file_notice(notice.for_budget(file));
    }

    /// Tells the admins once, and the log, that received mail waits for a budget to go to.
    pub(crate) async fn notify_no_mail_budget(&self) {
        let code = codes::MAIL_NO_BUDGET;
        if is_standing(&self.db, Source::Worker, code, None).await {
            return;
        }
        tracing::warn!("received mail waits: several budgets, and [mail] budget_file names none");
        let notice = Notice::warning(Source::Worker, code, messages::MAIL_NO_BUDGET);
        report(&self.db, notice).await;
    }

    /// Takes that notice back once mail has a budget again.
    pub(crate) async fn resolve_no_mail_budget(&self) {
        let code = codes::MAIL_NO_BUDGET;
        if is_standing(&self.db, Source::Worker, code, None).await {
            resolve(&self.db, Source::Worker, code, None).await;
        }
    }

    // Stored in the background: the feed logs what it cannot store and never fails a job.
    fn file_notice(&self, notice: Notice) {
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            let db = self.db.clone();
            runtime.spawn(async move { report(&db, notice).await });
        }
    }
}
