use chrono::{DateTime, Utc};
use fgbudget_actual_schedules::to_repr;
use fgbudget_changes::{Now, advance_schedules};
use fgbudget_file_store::FileId;
use fgbudget_notices::{Notice, Source, codes, messages, report, resolve};
use fgbudget_open_budgets::{Lease, Registry};
use fgbudget_orm::{DbConnection, file};
use fgbudget_queries::{count_recurring_suggestions, find_file};
use fgbudget_recurring::{Item, RecurringSettings, ScanOutcome, advances, day_of, load, scan};

use crate::UpkeepError;
use crate::memory::{FLAGGED, FlagMemory, flag_keys};

/// What one pass over one budget did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Kept {
    pub scan: ScanOutcome,
    /// Next dates moved past a paid occurrence.
    pub advanced: usize,
}

/// The `[recurring]` settings and what the passes remember between them. One per server,
/// shared by the worker and the handlers so a flag files one notice.
#[derive(Debug, Default)]
pub struct Upkeep {
    pub settings: RecurringSettings,
    seen: FlagMemory,
}

impl Upkeep {
    pub fn new(settings: RecurringSettings) -> Self {
        Self {
            settings,
            seen: FlagMemory::default(),
        }
    }

    /// One pass under the budget's lease: detect, move the next dates that linked charges
    /// have paid, and tell people what is new. Changes nothing else in the budget.
    pub async fn keep(
        &self,
        db: &DbConnection,
        lease: &mut Lease<'_>,
        file: &file::Model,
        (now, at): (Now, DateTime<Utc>),
    ) -> Result<Kept, UpkeepError> {
        let settings = &self.settings;
        let today = day_of(now.today).ok_or(UpkeepError::Day)?;
        let live = lease.budget(file, now.millis).await?.db();
        let found = scan(db, live, &file.id, (today, at), settings).await?;
        let items = load(db, live, &file.id, today, settings).await?;
        let moved = advances(&items);
        let moves: Vec<(String, i64)> = moved
            .iter()
            .map(|advance| (advance.schedule_id.clone(), to_repr(advance.next)))
            .collect();
        let changes = advance_schedules(live, &moves, now).await?;
        if !changes.is_empty() {
            lease.emit(file, &changes, now.millis).await?;
        }
        self.notify(db, &file.id, &items, found.new).await?;
        Ok(Kept {
            scan: found,
            advanced: changes.len(),
        })
    }

    /// The same pass for a budget named by its file id. A file that is deleted or was never
    /// synced is passed over.
    pub async fn keep_file(
        &self,
        db: &DbConnection,
        budgets: &Registry,
        file_id: &str,
        (now, at): (Now, DateTime<Utc>),
    ) -> Result<Kept, UpkeepError> {
        let Ok(id) = FileId::parse(file_id) else {
            return Ok(Kept::default());
        };
        let mut lease = budgets.lock(&id).await;
        // Read under the lease: the file may have been reset or deleted while this waited.
        let file = find_file(db, file_id).await?;
        let Some(file) = file.filter(|file| !file.deleted && file.group_id.is_some()) else {
            return Ok(Kept::default());
        };
        self.keep(db, &mut lease, &file, (now, at)).await
    }

    async fn notify(
        &self,
        db: &DbConnection,
        file_id: &str,
        items: &[Item],
        new: u64,
    ) -> Result<(), UpkeepError> {
        let source = Source::Recurring;
        if new > 0 {
            let notice = Notice::info(source, codes::RECURRING_FOUND, messages::RECURRING_FOUND);
            report(db, notice.for_budget(file_id)).await;
        } else if count_recurring_suggestions(db, file_id).await? == 0 {
            resolve(db, source, codes::RECURRING_FOUND, Some(file_id)).await;
        }
        for code in self.seen.fresh(file_id, flag_keys(items)) {
            let flagged = FLAGGED.iter().find(|(_, known, _)| *known == code);
            let Some((_, code, message)) = flagged else {
                continue;
            };
            let notice = Notice::warning(source, code, *message);
            report(db, notice.for_budget(file_id)).await;
        }
        Ok(())
    }
}
