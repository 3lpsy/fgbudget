//! What the server says about itself: the notices feed, its recent log and its jobs.
use async_trait::async_trait;
use serde_json::Value;

use crate::backend::FixtureBackend;
use crate::observe_seed::recent_log;
pub(super) use crate::observe_seed::seed_notices;
use crate::seed::clock;
use crate::state::Outcome;
use fgbudget_webui_model::{
    BackendError, BudgetJob, BudgetJobs, Job, Listing, LogApi, LogBufferUse, LogEntry, LogFilter,
    Notice, NoticeApi, NoticeCount, ServerStatus,
};

pub(super) fn is_matching(entry: &LogEntry, filter: &LogFilter) -> bool {
    let text = filter.text.trim().to_lowercase();
    let request = filter.request_id.trim();
    let has_text = text.is_empty()
        || entry.message.to_lowercase().contains(&text)
        || entry.target.to_lowercase().contains(&text)
        || Value::Object(entry.fields.clone())
            .to_string()
            .to_lowercase()
            .contains(&text);
    filter.level.is_none_or(|least| entry.level >= least)
        && filter.since_ms.is_none_or(|since| entry.at_ms >= since)
        && filter.until_ms.is_none_or(|until| entry.at_ms <= until)
        && has_text
        && (request.is_empty() || entry.request_id.as_deref() == Some(request))
}

fn job(name: &str, last_ok: Option<bool>, minutes_ago: i64) -> Job {
    Job {
        name: name.into(),
        enabled: true,
        running: false,
        last_run_at: last_ok.map(|_| clock().now - minutes_ago * 60),
        last_ok,
        next_run_at: Some(clock().now + (60 - minutes_ago) * 60),
    }
}

/// The fixture's switches and jobs: everything on, the bank sync failing.
pub(super) fn status(has_features: bool) -> ServerStatus {
    ServerStatus {
        worker_enabled: has_features,
        bank_sync_enabled: has_features,
        ai_categorization_enabled: has_features,
        ai_model: has_features.then(|| "local-small".into()),
        tracing_enabled: false,
        rum_enabled: false,
        jobs: vec![
            job("bank-sync", Some(false), 12),
            job("mail", Some(true), 12),
            job("inbox", Some(true), 12),
            job("notice-retention", None, 0),
        ],
        budgets: vec![BudgetJobs {
            budget_id: "budget-home".into(),
            running: false,
            jobs: vec![
                budget_job("bank-sync", Some(false)),
                budget_job("mail", Some(true)),
                budget_job("inbox", Some(true)),
            ],
        }],
        open_budgets: 1,
        open_budget_capacity: 16,
        uptime_secs: 3 * 86_400 + 4 * 3_600,
        log_buffer: LogBufferUse {
            events: 5,
            bytes: 1_840,
        },
    }
}

fn budget_job(name: &str, last_ok: Option<bool>) -> BudgetJob {
    BudgetJob {
        name: name.into(),
        last_run_at: last_ok.map(|_| clock().now - 12 * 60),
        last_ok,
        next_run_at: Some(clock().now + 48 * 60),
    }
}

impl FixtureBackend {
    fn change_notice(&self, id: i64, change: impl FnOnce(&mut Vec<Notice>, usize)) -> Outcome {
        self.ensure_signed_in()?;
        self.ensure_writer()?;
        let mut notices = self.notices.borrow_mut();
        let at = notices
            .iter()
            .position(|notice| notice.id == id)
            .ok_or(BackendError::NotFound)?;
        change(&mut notices, at);
        Ok(())
    }
}

#[async_trait(?Send)]
impl NoticeApi for FixtureBackend {
    async fn notices(&self, unread_only: bool, limit: u32) -> Outcome<Listing<Notice>> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        let shown: Vec<Notice> = self
            .notices
            .borrow()
            .iter()
            .filter(|notice| !unread_only || !notice.is_read)
            .cloned()
            .collect();
        Ok(Listing::first(&shown, limit))
    }

    async fn unread_notices(&self) -> Outcome<NoticeCount> {
        self.ensure_signed_in()?;
        let unread = self
            .notices
            .borrow()
            .iter()
            .filter(|notice| !notice.is_read)
            .count();
        Ok(NoticeCount {
            unread: u64::try_from(unread).unwrap_or(u64::MAX),
        })
    }

    async fn mark_notice_read(&self, id: i64) -> Outcome {
        self.change_notice(id, |notices, at| notices[at].is_read = true)
    }

    async fn dismiss_notice(&self, id: i64) -> Outcome {
        self.change_notice(id, |notices, at| {
            notices.remove(at);
        })
    }
}

#[async_trait(?Send)]
impl LogApi for FixtureBackend {
    async fn logs(&self, filter: LogFilter, limit: u32) -> Outcome<Listing<LogEntry>> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        if self.is_empty_server {
            return Ok(Listing::first(&[], limit));
        }
        let mut shown: Vec<LogEntry> = recent_log()
            .into_iter()
            .filter(|entry| is_matching(entry, &filter))
            .collect();
        if !filter.oldest_first {
            shown.reverse();
        }
        Ok(Listing::first(&shown, limit))
    }
}
