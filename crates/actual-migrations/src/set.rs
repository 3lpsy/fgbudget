use thiserror::Error;

use crate::list::{ADDITIVE_ONLY_CUTOFF, MIGRATIONS, RENAMED_MIGRATION};

/// How a file's applied migrations relate to the list this release mirrors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationSet {
    /// Exactly the mirrored list.
    Current,
    /// A prefix of the list (or the list minus post-cutoff ids); these are still to apply.
    Behind(Vec<i64>),
    /// The whole list plus these ids from a newer release, all additive.
    Newer(Vec<i64>),
}

/// A set no client of the mirrored release would open: it answers `out-of-sync-migrations`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MigrationSetError {
    #[error("migration {0} is unknown and not above the additive-only cutoff")]
    UnknownBeforeCutoff(i64),
    #[error("migration {missing} is not applied although unknown newer ones are")]
    MissingBesideUnknown { missing: i64 },
    #[error("migration {missing} is not applied although one above the cutoff is")]
    MissingBeforeCutoff { missing: i64 },
    #[error("migration {found} is applied where {expected} belongs")]
    OutOfOrder { expected: i64, found: i64 },
}

/// Judges the ids in a file's `__migrations__` as the client's `checkDatabaseValidity` does,
/// after the same rewrite of the one renamed id. Order and duplicates in `applied` do not matter.
pub fn classify(applied: &[i64]) -> Result<MigrationSet, MigrationSetError> {
    let mut applied: Vec<i64> = applied
        .iter()
        .map(|&id| {
            if id == RENAMED_MIGRATION.0 {
                RENAMED_MIGRATION.1
            } else {
                id
            }
        })
        .collect();
    applied.sort_unstable();
    applied.dedup();

    let is_known = |id: &i64| MIGRATIONS.iter().any(|m| m.id == *id);
    let is_applied = |id: i64| applied.binary_search(&id).is_ok();
    let first_missing = |limit: i64| {
        MIGRATIONS
            .iter()
            .map(|m| m.id)
            .find(|&id| id <= limit && !is_applied(id))
    };

    let unknown: Vec<i64> = applied.iter().copied().filter(|id| !is_known(id)).collect();
    if let Some(&id) = unknown.iter().find(|&&id| id <= ADDITIVE_ONLY_CUTOFF) {
        return Err(MigrationSetError::UnknownBeforeCutoff(id));
    }
    if !unknown.is_empty()
        && let Some(missing) = first_missing(i64::MAX)
    {
        return Err(MigrationSetError::MissingBesideUnknown { missing });
    }
    if applied.iter().any(|&id| id > ADDITIVE_ONLY_CUTOFF)
        && let Some(missing) = first_missing(ADDITIVE_ONLY_CUTOFF)
    {
        return Err(MigrationSetError::MissingBeforeCutoff { missing });
    }
    // Below the cutoff the applied ids must be a prefix of the list: it may stop early, never skip.
    let prefix = applied.iter().filter(|id| is_known(id));
    for (&found, expected) in prefix.zip(MIGRATIONS.iter().map(|m| m.id)) {
        if expected > ADDITIVE_ONLY_CUTOFF {
            break;
        }
        if found != expected {
            return Err(MigrationSetError::OutOfOrder { expected, found });
        }
    }

    if !unknown.is_empty() {
        return Ok(MigrationSet::Newer(unknown));
    }
    let pending: Vec<i64> = MIGRATIONS
        .iter()
        .map(|m| m.id)
        .filter(|&id| !is_applied(id))
        .collect();
    Ok(if pending.is_empty() {
        MigrationSet::Current
    } else {
        MigrationSet::Behind(pending)
    })
}
