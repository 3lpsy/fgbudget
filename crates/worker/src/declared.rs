use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use fgbudget_changes::Now;
use fgbudget_declared::{DeclaredError, Target, apply, load};
use fgbudget_open_budgets::Registry;
use fgbudget_trace_context::Operation;
use fgbudget_writes::{local_day, now_of};

use crate::line::job_unit;
use crate::{Job, Worker};

/// Where the declared budgets are and the server they are applied to.
pub struct Declared {
    /// The one registry of the process: a budget has one writer.
    pub budgets: Arc<Registry>,
    pub dir: PathBuf,
    pub amounts_file: Option<PathBuf>,
    /// The people of the declared budgets, when their files leave them out.
    pub people_file: Option<PathBuf>,
    pub data_dir: PathBuf,
}

impl Worker {
    /// The moment in the configured zone, whose month declared amounts are set for.
    fn local_now(&self, at: DateTime<Utc>) -> Result<Now, DeclaredError> {
        now_of(self.settings.timezone, at)
            .map_err(|_| DeclaredError::Refused("the clock is outside years 1 to 9999".into()))
    }

    async fn apply_from(
        &self,
        declared: &Declared,
        at: DateTime<Utc>,
    ) -> Result<usize, DeclaredError> {
        let amounts = declared.amounts_file.as_deref();
        let people = declared.people_file.as_deref();
        let declarations = load(&declared.dir, amounts, people).await?;
        let target = Target {
            db: &self.db,
            budgets: &declared.budgets,
            data_dir: &declared.data_dir,
        };
        let plan = apply(target, &declarations, self.local_now(at)?).await?;
        Ok(plan.steps().count())
    }

    /// Applies the declared budgets again, as the server does when it starts, and returns
    /// how many steps that took. None without a declared directory.
    pub async fn apply_declared(&self, at: DateTime<Utc>) -> Option<Result<usize, DeclaredError>> {
        let declared = self.services.declared.as_ref()?;
        Some(self.apply_from(declared, at).await)
    }

    /// Once per day of the configured zone: a new month gets its declared amounts without a
    /// restart. A failed day is reported and tried again the next day, not every pass.
    pub(crate) async fn declared_daily(&self, at: DateTime<Utc>) {
        if self.services.declared.is_none() {
            return;
        }
        let day = local_day(self.settings.timezone, at).to_string();
        if self.board().declared_day.replace(day.clone()) == Some(day) {
            return;
        }
        let applied = job_unit(Operation::WorkerDeclared).run(self.apply_declared(at));
        match applied.await {
            Some(Ok(steps)) => {
                tracing::info!(steps, "declared budgets applied for the day");
                self.done(Job::Declared, at);
            }
            Some(Err(error)) => self.report(Job::Declared, None, at, &error),
            None => {}
        }
    }
}
