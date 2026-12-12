use std::sync::Arc;
use std::time::Duration;

use fgbudget_config::Config;
use fgbudget_inbox::{Inbox, InboxSettings, MergeLimits};
use fgbudget_open_budgets::Registry;
use fgbudget_orm::DbConnection;
use fgbudget_recurring_upkeep::Upkeep;

use super::bank::bank_sync;
use super::mail::mail;
use super::models::categorizer;
use super::reference::{context, reference};
use crate::{
    BackupPlan, BankSeed, Declared, RecurringStep, Services, Worker, WorkerError, WorkerSettings,
};

impl Worker {
    /// Builds the services and the worker from the server's settings. Every secret file and
    /// CA file a setting names is read here, so a bad one stops the start. Nothing is
    /// contacted. The worker is not started: `start` does that when `[worker] enabled`.
    /// `budgets` and `recurring` are the handlers' own, so a budget has one writer.
    pub fn from_config(
        settings: &Config,
        db: DbConnection,
        budgets: Arc<Registry>,
        recurring: Arc<Upkeep>,
    ) -> Result<Arc<Self>, WorkerError> {
        let config = &settings.bridge;
        let model = config.categorizer.as_ref().map(categorizer).transpose()?;
        let reply_retries = config.categorizer.as_ref().map(|model| model.reply_retries);
        let defaults = InboxSettings::default();
        let suggest = config.categorizer.as_ref();
        let suggest = suggest.map(|model| (model.suggest_max_items, model.suggest_per_minute));
        let (suggest_max_items, suggest_per_minute) =
            suggest.unwrap_or((defaults.suggest_max_items, defaults.suggest_per_minute));
        let inbox_settings = InboxSettings {
            sure_confidence: config.inbox.sure_confidence,
            auto_apply: config.inbox.auto_apply,
            auto_confidence: config.inbox.auto_confidence,
            max_per_run: config.inbox.max_per_run,
            reply_retries: reply_retries.unwrap_or(0),
            suggest_max_items,
            suggest_per_minute,
            timezone: settings.timezone,
            merge: MergeLimits {
                tolerance_percent: config.merge.amount_tolerance_percent,
                window_days: config.merge.window_days,
            },
            ..defaults
        };
        let source = context(settings, &db);
        let inbox = Inbox::new(db.clone(), Arc::clone(&budgets), model, inbox_settings)
            .map_err(|error| WorkerError::setup("inbox", error))?
            .with_reference(source.clone());
        let inbox = Arc::new(inbox);
        let (mail, wishes) =
            mail(config, &db, &budgets, settings.timezone, source, &inbox)?.unzip();
        let services = Services {
            mail,
            reference: reference(settings, &db, &budgets, &inbox),
            bank: bank_sync(config, &db, &budgets, settings.timezone)?,
            inbox,
            declared: settings.declared_dir.as_ref().map(|dir| Declared {
                budgets: Arc::clone(&budgets),
                dir: dir.clone(),
                amounts_file: settings.declared_amounts_file.clone(),
                people_file: settings.declared_people_file.clone(),
                data_dir: settings.data_dir.clone(),
            }),
            recurring: recurring.settings.enabled.then(|| RecurringStep {
                upkeep: recurring,
                budgets: Arc::clone(&budgets),
            }),
        };
        let bank = &config.bank_sync;
        let worker = WorkerSettings {
            poll_interval: Duration::from_secs(config.worker.poll_interval_secs),
            jitter: Duration::from_secs(config.worker.jitter_secs),
            concurrency: config.worker.concurrency,
            sync_interval: Duration::from_secs(config.bank_sync.interval_secs),
            manual_gap: Duration::from_secs(config.bank_sync.manual_gap_secs),
            seed: BankSeed {
                budget: bank
                    .budget
                    .clone()
                    .or_else(|| settings.default_budget.clone()),
                setup_token_file: bank.simplefin_setup_token_file.clone(),
                links: bank.links.clone(),
            },
            model: config
                .categorizer
                .as_ref()
                .map(|model| model.endpoint.model.clone()),
            timezone: settings.timezone,
            records_max_age_days: config.worker.records_max_age_days,
            mail_retention_days: config.mail.retention_days,
            backup: config.backup.enabled.then(|| BackupPlan {
                data_dir: settings.data_dir.clone(),
                interval: Duration::from_secs(config.backup.interval_secs),
                keep: config.backup.keep,
            }),
        };
        let worker = Self::new(db, services, worker);
        if let Some(wishes) = wishes {
            worker.hold_wishes(wishes);
        }
        Ok(worker)
    }
}
