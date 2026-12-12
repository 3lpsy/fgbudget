use anyhow::Context;
use chrono::Utc;
use clap::{Args, Subcommand};
use fgbudget_activity::jobs;
use fgbudget_config::Config;
use fgbudget_declared::{DeclaredError, Plan, Problem, Target, apply, load, plan, restore};
use fgbudget_handlers::AppState;
use fgbudget_notices::{Notice, Source, codes, messages};
use fgbudget_open_budgets::Registry;
use fgbudget_orm::DbConnection;
use fgbudget_trace_context::{Operation, operation_result};
use fgbudget_writes::now_of;

use crate::ServeArgs;
use crate::lock::lock_data_dir;
use crate::state::DATABASE_FILE;

#[derive(Debug, Args)]
pub struct DeclaredArgs {
    #[command(subcommand)]
    pub action: DeclaredAction,
}

/// Each takes the settings of `serve`; `declared_dir` must be set.
#[derive(Debug, Subcommand)]
pub enum DeclaredAction {
    /// Print what apply would do, one step a line, and store nothing. No output: no drift.
    /// Declared rows it would leave alone are listed on standard error.
    Plan(ServeArgs),
    /// Bring the server to the declared budgets and print the steps taken. Refused while a
    /// server or another apply holds the data directory: a budget has one writer.
    Apply(ServeArgs),
    /// Forget that a person deleted declared rows, so the next apply (a server start, the
    /// daily run or `declared apply`) makes them again. Safe while a server runs.
    Restore(RestoreArgs),
}

#[derive(Debug, Args)]
pub struct RestoreArgs {
    /// The key of the declared budget.
    #[arg(long, value_name = "KEY")]
    pub budget: String,
    /// The key of a deleted account, group or category; repeat for several. A group takes
    /// the deleted categories declared under it along.
    #[arg(long = "row", value_name = "KEY", required = true)]
    pub rows: Vec<String>,
    #[command(flatten)]
    pub settings: ServeArgs,
}

/// Whether a run only plans.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclaredMode {
    Plan,
    Apply,
}

/// `fgbudget-server declared plan|apply`: reconciles the declared budgets against the data
/// directory, from its own process. The server does the same at start.
pub async fn run_declared(config: &Config, mode: DeclaredMode) -> anyhow::Result<Plan> {
    anyhow::ensure!(
        config.declared_dir.is_some(),
        "declared needs declared_dir: the config file, FGBUDGET_DECLARED_DIR or --declared-dir"
    );
    tokio::fs::create_dir_all(&config.data_dir)
        .await
        .context("could not create the data directory")?;
    // A plan writes no budget and may run beside a server; an apply is a second writer.
    let _lock = match mode {
        DeclaredMode::Plan => None,
        DeclaredMode::Apply => Some(lock_data_dir(&config.data_dir)?),
    };
    let db = fgbudget_migrations::connect(&config.data_dir.join(DATABASE_FILE))
        .await
        .context("could not open the server database")?;
    let budgets = Registry::new(&config.data_dir, db.clone());
    let plan = reconcile(config, &db, &budgets, mode).await;
    drop(budgets);
    db.close().await?;
    Ok(plan?)
}

/// `fgbudget-server declared restore`: clears the mark a person's delete left on declared
/// rows and returns a line for each. No data-directory lock: only rows in `server.db` are
/// written, and SQLite locks those.
pub async fn run_restore(
    config: &Config,
    budget: &str,
    rows: &[String],
) -> anyhow::Result<Vec<String>> {
    let dir = config.declared_dir.as_deref();
    let dir = dir.context(
        "declared needs declared_dir: the config file, FGBUDGET_DECLARED_DIR or --declared-dir",
    )?;
    let amounts = config.declared_amounts_file.as_deref();
    let people = config.declared_people_file.as_deref();
    let declarations = load(dir, amounts, people).await?;
    let db = fgbudget_migrations::connect(&config.data_dir.join(DATABASE_FILE))
        .await
        .context("could not open the server database")?;
    let restored = restore(&db, &declarations, budget, rows).await;
    db.close().await?;
    let lines = restored?.into_iter();
    Ok(lines
        .map(|(kind, key)| format!("{budget}: restored {} {key}", kind.as_str()))
        .collect())
}

async fn reconcile(
    config: &Config,
    db: &DbConnection,
    budgets: &Registry,
    mode: DeclaredMode,
) -> Result<Plan, DeclaredError> {
    let Some(dir) = config.declared_dir.as_deref() else {
        return Ok(Plan::default());
    };
    let amounts = config.declared_amounts_file.as_deref();
    let people = config.declared_people_file.as_deref();
    let declarations = load(dir, amounts, people).await?;
    let target = Target {
        db,
        budgets,
        data_dir: &config.data_dir,
    };
    // The month declared amounts are set for is this moment's in the configured zone.
    let now = now_of(config.timezone, Utc::now())
        .map_err(|_| DeclaredError::Refused("the clock is outside years 1 to 9999".into()))?;
    match mode {
        DeclaredMode::Plan => plan(target, &declarations, now).await,
        DeclaredMode::Apply => apply(target, &declarations, now).await,
    }
}

/// Reconciles the declared budgets as the server starts. A failure is logged and the server
/// serves the budgets it has: a typo in a declaration must not take a household offline.
pub(crate) async fn reconcile_at_start(config: &Config, state: &AppState) {
    if config.declared_dir.is_none() {
        return;
    }
    let activity = &state.observe.activity;
    activity.started(jobs::DECLARED, Utc::now().timestamp());
    let reconciled = operation_result(
        Operation::DeclaredReconcile,
        reconcile(config, &state.db, &state.budgets, DeclaredMode::Apply),
    )
    .await;
    activity.finished(jobs::DECLARED, Utc::now().timestamp(), reconciled.is_ok());
    match reconciled {
        Ok(plan) => {
            tracing::info!(
                budgets = plan.budgets.len(),
                steps = plan.steps().count(),
                "declared budgets reconciled"
            );
            let code = codes::DECLARED_INVALID;
            fgbudget_notices::resolve(&state.db, Source::Declared, code, None).await;
        }
        Err(DeclaredError::Invalid(problems)) => {
            let error = DeclaredError::Invalid(problems.clone());
            tracing::error!("declared budgets were not reconciled, serving on: {error}");
            fgbudget_notices::report(&state.db, invalid_notice(&problems)).await;
        }
        Err(error) => {
            let error = anyhow::Error::new(error);
            tracing::error!("declared budgets were not reconciled, serving on: {error:#}");
            // The message names no file and no value: the log line above holds the cause.
            let message = messages::declared_reconcile_failed();
            let notice = Notice::error(Source::Declared, codes::DECLARED_RECONCILE_FAILED, message);
            fgbudget_notices::report(&state.db, notice).await;
        }
    }
}

/// The most broken rules one notice lists; the log line holds them all.
const MAX_LISTED_PROBLEMS: usize = 20;

/// What the admins read when the declared budgets break a rule: each file and field, as the
/// validator names them. The rule's text stays in the log, and no name or amount is here.
pub(crate) fn invalid_notice(problems: &[Problem]) -> Notice {
    let listed: Vec<serde_json::Value> = problems
        .iter()
        .take(MAX_LISTED_PROBLEMS)
        .map(|problem| serde_json::json!({ "file": problem.file, "path": problem.path }))
        .collect();
    let message = messages::declared_invalid(problems.len());
    Notice::error(Source::Declared, codes::DECLARED_INVALID, message)
        .with_detail(serde_json::json!({ "broken": problems.len(), "problems": listed }))
}
