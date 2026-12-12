use std::path::{Path, PathBuf};

use anyhow::Context;
use chrono::Utc;
use clap::Args;
use fgbudget_backup::{Source, snapshot};
use fgbudget_config::Config;

use crate::ServeArgs;
use crate::state::DATABASE_FILE;

#[derive(Debug, Args)]
pub struct BackupArgs {
    /// The directory the snapshot is written into, as a new directory named by its UTC time.
    /// Not the data directory or anything inside it but its backups/.
    #[arg(long, value_name = "DIR")]
    pub to: PathBuf,
    #[command(flatten)]
    pub settings: ServeArgs,
}

/// `fgbudget-server backup --to <dir>`: one snapshot of the data directory, beside a running
/// server with no lock: SQLite copies from one read, blobs are replaced whole, and budgets are
/// packed from the copy. A budget that cannot be packed fails the command by name, its blob
/// and log still kept. Returns where the snapshot is.
pub async fn run_backup(config: &Config, to: &Path) -> anyhow::Result<PathBuf> {
    let database = config.data_dir.join(DATABASE_FILE);
    anyhow::ensure!(
        database.is_file(),
        "the data directory holds no server.db: nothing to back up"
    );
    let db = fgbudget_migrations::open_existing(&database)
        .await
        .context("could not open the server database")?;
    let source = Source {
        data_dir: &config.data_dir,
        db: &db,
    };
    let taken = snapshot(source, to, Utc::now()).await;
    db.close().await?;
    let taken = taken.context("no snapshot was written")?;
    // Its blobs and database are whole, so it stays; the command still fails, loudly.
    anyhow::ensure!(
        taken.unpacked.is_empty(),
        "the snapshot {} was written, but these budgets could not be packed: {}",
        taken.dir.display(),
        taken.unpacked.join(", ")
    );
    Ok(taken.dir)
}
