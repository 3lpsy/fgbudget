use std::path::{Path, PathBuf};

use clap::Parser;
use fgbudget_config::{Config, Overrides};
use fgbudget_server::{Cli, Command, DeclaredAction, DeclaredMode, lock_data_dir, run_declared};

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn config(data: &Path, declared_dir: Option<PathBuf>) -> Config {
    let args = Overrides {
        data_dir: Some(data.to_owned()),
        declared_amounts_file: declared_dir
            .is_some()
            .then(|| examples().join("declared-amounts.toml")),
        declared_dir,
        ..Overrides::default()
    };
    fgbudget_config::load(args, |_| None).unwrap()
}

#[tokio::test]
async fn declared_plan_stores_no_budget_and_apply_leaves_nothing_to_plan() {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path(), Some(examples().join("declared")));

    let planned = run_declared(&config, DeclaredMode::Plan).await.unwrap();
    let lines = planned.to_string();
    assert!(lines.starts_with("household: create user \"ada\" (ADMIN, server owner)\n"));
    assert!(lines.contains("household: create budget \"Household\"\n"));
    assert!(!data.path().join("budgets").exists());

    let applied = run_declared(&config, DeclaredMode::Apply).await.unwrap();
    assert_eq!(applied.to_string(), lines);
    assert!(data.path().join("budgets").exists());
    let again = run_declared(&config, DeclaredMode::Plan).await.unwrap();
    assert_eq!(again.to_string(), "");
}

#[tokio::test]
async fn declared_without_a_directory_is_refused_before_anything_is_created() {
    let data = tempfile::tempdir().unwrap();
    let refused = run_declared(&config(data.path(), None), DeclaredMode::Plan).await;
    assert!(refused.unwrap_err().to_string().contains("declared_dir"));
    assert!(!data.path().join("server.db").exists());
}

#[test]
fn declared_takes_plan_or_apply_with_the_settings_of_serve() {
    let line = [
        "fgbudget-server",
        "declared",
        "plan",
        "--declared-dir",
        "/etc/declared",
    ];
    let Command::Declared(args) = Cli::try_parse_from(line).unwrap().command else {
        panic!("declared did not parse as declared");
    };
    let DeclaredAction::Plan(settings) = args.action else {
        panic!("plan did not parse as plan");
    };
    assert_eq!(settings.declared_dir, Some(PathBuf::from("/etc/declared")));
    let apply = [
        "fgbudget-server",
        "declared",
        "apply",
        "--data-dir",
        "/var/lib/fgbudget",
    ];
    assert!(Cli::try_parse_from(apply).is_ok());
    assert!(Cli::try_parse_from(["fgbudget-server", "declared"]).is_err());
}

#[tokio::test]
async fn a_held_data_directory_refuses_serve_and_declared_apply_but_not_plan() {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path(), Some(examples().join("declared")));
    let held = lock_data_dir(data.path()).unwrap();
    assert!(data.path().join("server.lock").exists());

    let in_use = "the data directory is in use by another fgbudget-server";
    let refused = run_declared(&config, DeclaredMode::Apply).await;
    assert!(refused.unwrap_err().to_string().starts_with(in_use));
    assert!(!data.path().join("budgets").exists());
    let refused = fgbudget_server::serve(config.clone()).await;
    assert!(refused.unwrap_err().to_string().starts_with(in_use));
    let second = lock_data_dir(data.path());
    assert!(second.unwrap_err().to_string().starts_with(in_use));

    // A plan stores no budget, so it may run beside the holder.
    let planned = run_declared(&config, DeclaredMode::Plan).await.unwrap();
    assert!(!planned.is_empty());

    drop(held);
    let applied = run_declared(&config, DeclaredMode::Apply).await.unwrap();
    assert_eq!(applied.to_string(), planned.to_string());
    // The apply let go of the directory when it returned.
    assert!(lock_data_dir(data.path()).is_ok());
}

#[tokio::test]
async fn declared_plan_takes_people_from_the_people_file_and_prints_no_name() {
    let data = tempfile::tempdir().unwrap();
    let args = Overrides {
        data_dir: Some(data.path().to_owned()),
        declared_dir: Some(examples().join("declared-split")),
        declared_people_file: Some(examples().join("declared-people.toml")),
        ..Overrides::default()
    };
    let config = fgbudget_config::load(args, |_| None).unwrap();
    let lines = run_declared(&config, DeclaredMode::Plan).await.unwrap();
    let lines = lines.to_string();
    assert!(
        lines.starts_with("cabin: create user <cabin.users[0].user_name> (ADMIN, server owner)\n")
    );
    assert!(lines.contains("cabin: give <cabin.members[0]> access\n"));
    assert!(!lines.contains("Example"));
}
