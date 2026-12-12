use sea_orm::sqlx::{self, Row, SqliteConnection};

use crate::{LogStore, StoreError};

const DAY_MS: i64 = 86_400_000;
/// Pruning by size goes this far under the bound, so it is not needed again at once.
const KEPT_PERCENT: u64 = 90;
/// The most one statement of a prune deletes, writes to the text index or frees: each is a
/// fraction of a second at the default bound, so a write beside a prune waits no longer.
const STEP_RECORDS: i64 = 2_000;
const STEP_MERGE_PAGES: i64 = 500;
const VACUUM_STEP: &str = "PRAGMA incremental_vacuum(1000)";
const DROP_AGED: &str =
    "DELETE FROM record WHERE id IN (SELECT id FROM record WHERE at_ms < ? LIMIT ?)";
const DROP_THROUGH: &str =
    "DELETE FROM record WHERE id IN (SELECT id FROM record WHERE id <= ? ORDER BY id LIMIT ?)";
/// The last record to delete: the first at which the oldest so far reach the bound on their
/// count or the bound on their text, whichever comes first.
const CUT: &str = "SELECT min(id) FROM (
        SELECT id, row_number() OVER oldest AS place,
            sum(octet_length(message) + octet_length(fields)) OVER oldest AS text
        FROM record WINDOW oldest AS (ORDER BY id ROWS UNBOUNDED PRECEDING)
    ) WHERE place >= ? OR text >= ?";

/// How long and how much the store keeps (`log.store_days`, `log.store_bytes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    pub days: u32,
    /// The most the file's used pages may come to. The write-ahead log beside it is extra.
    pub bytes: u64,
}

impl LogStore {
    /// How many records are kept and the bytes of the file's pages in use.
    pub async fn usage(&self) -> Result<(u64, u64), StoreError> {
        let number = |sql: &'static str| async move {
            let row = sqlx::query(sql).fetch_one(&self.pool).await?;
            let value: i64 = row.try_get(0)?;
            Ok::<u64, StoreError>(u64::try_from(value).unwrap_or_default())
        };
        let records = number("SELECT count(*) FROM record").await?;
        let pages = number("PRAGMA page_count").await?;
        let free = number("PRAGMA freelist_count").await?;
        let page_bytes = number("PRAGMA page_size").await?;
        Ok((records, pages.saturating_sub(free) * page_bytes))
    }

    /// Removes the records older than `retention.days` before `now_ms`, then the oldest of
    /// the rest while the file is over `retention.bytes`. Returns how many went. Every
    /// statement that writes is short, so records may be written meanwhile.
    pub async fn prune(&self, retention: Retention, now_ms: i64) -> Result<u64, StoreError> {
        let oldest_kept = now_ms.saturating_sub(i64::from(retention.days) * DAY_MS);
        let mut removed = self.drop_in_steps(DROP_AGED, oldest_kept).await?;
        let (mut records, mut bytes) = self.usage().await?;
        let is_over = bytes > retention.bytes;
        if is_over {
            // Deleted text keeps its index pages until a merge, so the size that decides
            // what else goes is read after one.
            self.merge_text().await?;
            (records, bytes) = self.usage().await?;
        }
        // A cut only estimates what the oldest records hold, so the file is measured again
        // after each one until it fits.
        while bytes > retention.bytes && records > 0 {
            let Some(last) = self.cut(retention, records, bytes).await? else {
                break;
            };
            let dropped = self.drop_in_steps(DROP_THROUGH, last).await?;
            if dropped == 0 {
                break;
            }
            removed += dropped;
            self.merge_text().await?;
            (records, bytes) = self.usage().await?;
        }
        if removed > 0 || is_over {
            self.vacuum().await?;
        }
        Ok(removed)
    }

    /// The last of the oldest `records` to delete, at least the oldest, for a file whose used
    /// `bytes` are over the bound. `None` when no record is left.
    async fn cut(
        &self,
        retention: Retention,
        records: u64,
        bytes: u64,
    ) -> Result<Option<i64>, StoreError> {
        // A record's share of the file, index included, says how many fit. When the oldest
        // are larger than most, their text's share says it first.
        let fitting = u128::from(retention.bytes) * u128::from(KEPT_PERCENT) / 100;
        let over = |whole: u64| {
            let kept = fitting * u128::from(whole) / u128::from(bytes);
            let past = whole.saturating_sub(u64::try_from(kept).unwrap_or(u64::MAX));
            i64::try_from(past).unwrap_or(i64::MAX)
        };
        let text: i64 = sqlx::query(
            "SELECT coalesce(sum(octet_length(message) + octet_length(fields)), 0) FROM record",
        )
        .fetch_one(&self.pool)
        .await?
        .try_get(0)?;
        let last = sqlx::query(CUT)
            .bind(over(records))
            .bind(over(u64::try_from(text).unwrap_or_default()))
            .fetch_one(&self.pool)
            .await?
            .try_get(0)?;
        Ok(last)
    }

    /// Runs `delete` over `bound` a step's records at a time until fewer go. Returns how many
    /// went in all.
    async fn drop_in_steps(&self, delete: &'static str, bound: i64) -> Result<u64, StoreError> {
        let mut removed = 0;
        loop {
            let dropped = sqlx::query(delete)
                .bind(bound)
                .bind(STEP_RECORDS)
                .execute(&self.pool)
                .await?
                .rows_affected();
            removed += dropped;
            if dropped < STEP_RECORDS.unsigned_abs() {
                return Ok(removed);
            }
        }
    }

    /// Merges the text index into one segment, a step's pages at a time: only a merge frees
    /// the pages of deleted text.
    async fn merge_text(&self) -> Result<(), StoreError> {
        // The first step gathers every segment into one merge and the rest carry it on, so
        // segments written meanwhile do not start it over.
        let mut pages = -STEP_MERGE_PAGES;
        while self.merge_step(pages).await? {
            pages = STEP_MERGE_PAGES;
        }
        Ok(())
    }

    /// One step of a merge; `false` when there was nothing to merge.
    async fn merge_step(&self, pages: i64) -> Result<bool, StoreError> {
        let mut connection = self.pool.acquire().await?;
        let before = total_changes(&mut connection).await?;
        sqlx::query("INSERT INTO record_search (record_search, rank) VALUES ('merge', ?)")
            .bind(pages)
            .execute(&mut *connection)
            .await?;
        // SQLite counts a merge that found nothing to do as fewer than two changes.
        Ok(total_changes(&mut connection).await? - before >= 2)
    }

    /// Hands the file's free pages back, a step at a time.
    async fn vacuum(&self) -> Result<(), StoreError> {
        let mut free = self.free_pages().await?;
        while free > 0 {
            sqlx::query(VACUUM_STEP).execute(&self.pool).await?;
            let left = self.free_pages().await?;
            // A file made without incremental vacuum frees nothing, so the steps stop there.
            if left >= free {
                return Ok(());
            }
            free = left;
        }
        Ok(())
    }

    async fn free_pages(&self) -> Result<i64, StoreError> {
        let row = sqlx::query("PRAGMA freelist_count")
            .fetch_one(&self.pool)
            .await?;
        Ok(row.try_get(0)?)
    }
}

/// Every row `connection` has changed since it opened, the text index's own included.
async fn total_changes(connection: &mut SqliteConnection) -> Result<i64, StoreError> {
    let row = sqlx::query("SELECT total_changes()")
        .fetch_one(&mut *connection)
        .await?;
    Ok(row.try_get(0)?)
}
