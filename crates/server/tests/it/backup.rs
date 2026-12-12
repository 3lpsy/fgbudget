use std::path::{Path, PathBuf};

use clap::Parser;
use fgbudget_config::{Config, Overrides};
use fgbudget_server::{Cli, Command, DeclaredMode, lock_data_dir, run_backup, run_declared};

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn config(data: &Path) -> Config {
    let args = Overrides {
        data_dir: Some(data.to_owned()),
        declared_amounts_file: Some(examples().join("declared-amounts.toml")),
        declared_dir: Some(examples().join("declared")),
        ..Overrides::default()
    };
    fgbudget_config::load(args, |_| None).unwrap()
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn backup_command_runs_while_a_server_holds_the_data_directory_and_adds_nothing_to_it() {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path());
    run_declared(&config, DeclaredMode::Apply).await.unwrap();
    // What `serve` holds for as long as it runs.
    let _serving = lock_data_dir(data.path()).unwrap();
    let before = names(data.path());
    let budgets = names(&data.path().join("budgets"));
    assert_eq!(budgets.len(), 1, "{budgets:?}");

    let to = tempfile::tempdir().unwrap();
    let written = run_backup(&config, to.path()).await.unwrap();
    assert_eq!(written.parent(), Some(to.path()));
    assert_eq!(names(to.path()).len(), 1);
    assert_eq!(names(&written), ["budgets", "packed", "server.db"]);
    assert_eq!(names(&written.join("budgets")), budgets);
    assert_eq!(
        names(&written.join("packed")),
        [format!("{}.zip", budgets[0])]
    );
    // No lock file, no backups directory, nothing but SQLite's own side files.
    let after: Vec<String> = names(data.path())
        .into_iter()
        .filter(|name| !name.ends_with("-wal") && !name.ends_with("-shm"))
        .collect();
    let before: Vec<String> = before
        .into_iter()
        .filter(|name| !name.ends_with("-wal") && !name.ends_with("-shm"))
        .collect();
    assert_eq!(after, before);
}

#[tokio::test]
async fn backup_command_refuses_the_budgets_directory_and_a_directory_without_a_database() {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path());
    let to = tempfile::tempdir().unwrap();
    let nothing = run_backup(&config, to.path()).await.unwrap_err();
    assert!(nothing.to_string().contains("no server.db"), "{nothing:#}");
    assert!(names(to.path()).is_empty() && names(data.path()).is_empty());

    run_declared(&config, DeclaredMode::Apply).await.unwrap();
    let inside = data.path().join("budgets").join("copies");
    let refused = run_backup(&config, &inside).await.unwrap_err();
    assert!(format!("{refused:#}").contains("budgets/"), "{refused:#}");
    assert!(!inside.exists());
}

#[test]
fn backup_command_needs_a_destination_and_takes_the_settings_of_serve() {
    let line = [
        "fgbudget-server",
        "backup",
        "--to",
        "/mnt/copies",
        "--data-dir",
        "/data",
    ];
    let Command::Backup(args) = Cli::try_parse_from(line).unwrap().command else {
        panic!("backup did not parse as backup");
    };
    assert_eq!(args.to, PathBuf::from("/mnt/copies"));
    assert_eq!(args.settings.data_dir, Some(PathBuf::from("/data")));
    assert!(Cli::try_parse_from(["fgbudget-server", "backup"]).is_err());
}
