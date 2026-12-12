use chrono::{DateTime, Utc};
use fgbudget_bank_sync::{BankSync, SeededConnection};
use fgbudget_config::read_secret_file;

use crate::report::Words;
use crate::{Job, Worker, WorkerError};

impl Worker {
    /// Seeds bank sync from the settings: a connection from the setup token when the budget
    /// has none, then the account links whose two sides exist. Safe to run at every start:
    /// what is there is kept, and a token is sent to the bridge once. Failures are reported,
    /// never returned, so a dead token or an absent bridge does not stop the worker.
    pub async fn seed_bank(&self, at: DateTime<Utc>) {
        let (Some(bank), true) = (&self.services.bank, self.settings.seed.is_wanted()) else {
            return;
        };
        let Some(file_id) = self.settings.seed.budget.as_deref() else {
            let error = Words("bank_sync seeding needs bank_sync.budget or default_budget");
            return self.report(Job::BankSeed, None, at, &error);
        };
        match self.seed(bank, file_id, at).await {
            Ok(()) => self.done(Job::BankSeed, at),
            // A refused token has its own standing notice, filed where it was refused.
            Err(error @ WorkerError::Seed(_)) => {
                self.fail(Job::BankSeed, Some(file_id), at, &error)
            }
            Err(error) => self.report(Job::BankSeed, Some(file_id), at, &error),
        }
    }

    async fn seed(
        &self,
        bank: &BankSync,
        file_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), WorkerError> {
        let seed = &self.settings.seed;
        if let Some(path) = &seed.setup_token_file {
            let token = read_secret_file("bank_sync.simplefin_setup_token_file", path)
                .map_err(|error| WorkerError::Setup(error.to_string()))?;
            match bank.seed_connection(file_id, token.expose(), at).await? {
                SeededConnection::Connected(connection) => {
                    tracing::info!(
                        budget_id = file_id,
                        connection_id = %connection,
                        "bank connection seeded"
                    );
                    self.token_accepted(file_id).await;
                }
                SeededConnection::AlreadyConnected => self.token_accepted(file_id).await,
                SeededConnection::AlreadyTried => {
                    tracing::warn!(
                        budget_id = file_id,
                        "the configured setup token was used before and the budget has no \
                         connection: make a new token"
                    );
                    self.token_refused(file_id).await;
                }
                SeededConnection::Refused(reason) => {
                    self.token_refused(file_id).await;
                    return Err(WorkerError::Seed(reason));
                }
            }
        }
        let links = bank.seed_links(file_id, &seed.links, at).await?;
        if let Some(retry_at) = links.limited_until {
            self.limit_reached(file_id, file_id, retry_at);
        }
        if links.linked > 0 || links.waiting > 0 {
            tracing::info!(
                budget_id = file_id,
                linked = links.linked,
                kept = links.kept,
                waiting = links.waiting,
                "bank account links seeded"
            );
        }
        Ok(())
    }
}
