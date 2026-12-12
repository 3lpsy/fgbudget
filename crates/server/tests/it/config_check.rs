use std::collections::HashMap;
use std::io::Write;

use clap::Parser;
use fgbudget_server::{CheckArgs, Cli, Command, ConfigAction, check_config};

fn parsed(line: &[&str]) -> CheckArgs {
    let Command::Config(args) = Cli::try_parse_from(line).unwrap().command else {
        panic!("config check did not parse as config");
    };
    let ConfigAction::Check(settings) = args.action;
    settings
}

fn checked(line: &[&str], env: &[(&str, &str)]) -> Result<String, String> {
    let env: HashMap<&str, &str> = env.iter().copied().collect();
    let lookup = |key: &str| env.get(key).map(|value| (*value).to_owned());
    check_config(parsed(line), lookup).map_err(|error| error.to_string())
}

#[test]
fn config_check_prints_each_setting_with_its_source_sorted() {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(b"data_dir = \"/from/file\"\n[worker]\nenabled = true\n")
        .unwrap();
    let path = file.path().to_str().unwrap();
    let line = [
        "fgbudget-server",
        "config",
        "check",
        "--config",
        path,
        "--log-level",
        "warn",
    ];
    let env = [("FGBUDGET_TIMEZONE", "America/Chicago")];
    let text = checked(&line, &env).unwrap();
    for expected in [
        "FGBUDGET_LISTEN = 127.0.0.1:5006  (default)\n",
        "FGBUDGET_DATA_DIR = /from/file  (file)\n",
        "FGBUDGET_WORKER_ENABLED = true  (file)\n",
        "FGBUDGET_TIMEZONE = America/Chicago  (env)\n",
        "FGBUDGET_LOG_LEVEL = warn  (flag)\n",
        "FGBUDGET_BANK_SYNC_ENABLED = false  (default)\n",
        "FGBUDGET_PUBLIC_URL = (unset)  (default)\n",
        "dev_mode = false  (default)\n",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in:\n{text}");
    }
    let keys: Vec<&str> = text
        .lines()
        .filter_map(|line| line.split(" = ").next())
        .collect();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(keys, sorted, "one line a setting, sorted");
    assert_eq!(checked(&line, &env).unwrap(), text, "the output is stable");
}

#[test]
fn config_check_never_prints_a_secret_or_the_path_of_its_file() {
    let line = ["fgbudget-server", "config", "check"];
    let env = [
        ("FGBUDGET_PUBLIC_URL", "https://budget.example.test"),
        ("FGBUDGET_OPENID_ISSUER", "https://id.example.test"),
        ("FGBUDGET_OPENID_CLIENT_ID", "fgbudget"),
        ("FGBUDGET_OPENID_CLIENT_SECRET_FILE", "/run/CANARY/openid"),
        ("FGBUDGET_BANK_SYNC_ENABLED", "true"),
        ("FGBUDGET_BANK_SYNC_KEY_FILE", "/run/CANARY/bank"),
        ("FGBUDGET_UI_RUM_ENABLED", "true"),
        ("FGBUDGET_UI_RUM_ORGANIZATION", "example"),
        ("FGBUDGET_UI_RUM_CLIENT_TOKEN", "CANARY-token"),
        ("FGBUDGET_CATEGORIZER_API_KEY_FILE", "/run/CANARY/unread"),
    ];
    let text = checked(&line, &env).unwrap();
    assert!(!text.contains("CANARY"), "{text}");
    assert!(text.contains("FGBUDGET_BANK_SYNC_KEY_FILE = <redacted>  (env)\n"));
    assert!(text.contains("FGBUDGET_OPENID_CLIENT_ID = fgbudget  (env)\n"));
    // Set while its feature is off: told, so a switch left off is noticed.
    assert!(text.contains("FGBUDGET_CATEGORIZER_API_KEY_FILE = (set, but not read"));
}

#[test]
fn config_check_refuses_what_serve_refuses_with_the_same_message() {
    let line = ["fgbudget-server", "config", "check"];
    let env = [("FGBUDGET_BANK_SYNC_ENABLED", "true")];
    let refused = checked(&line, &env).unwrap_err();
    let served = fgbudget_config::load(fgbudget_config::Overrides::default(), |key| {
        (key == "FGBUDGET_BANK_SYNC_ENABLED").then(|| "true".to_owned())
    });
    assert_eq!(refused, served.unwrap_err().to_string());
    assert_eq!(refused, "bank_sync.enabled needs key_file");
    let bad = ["fgbudget-server", "config", "check", "--listen", "nowhere"];
    assert!(Cli::try_parse_from(bad).is_err());
    assert!(Cli::try_parse_from(["fgbudget-server", "config"]).is_err());
}

#[test]
fn config_check_files_names_each_unreadable_file_by_setting_and_prints_no_content() {
    let dir = tempfile::tempdir().unwrap();
    let (key, ca, missing) = (
        dir.path().join("key"),
        dir.path().join("ca.pem"),
        dir.path().join("absent"),
    );
    std::fs::write(&key, "5a5a-invented-secret\n").unwrap();
    std::fs::write(&ca, "not a certificate\n").unwrap();
    let mut file = tempfile::NamedTempFile::new().unwrap();
    write!(
        file,
        "[bank_sync]\nenabled = true\nkey_file = {key:?}\nsimplefin_setup_token_file = {missing:?}\n\
         [simplefin]\nca_file = {ca:?}\n"
    )
    .unwrap();
    let path = file.path().to_str().unwrap();
    let plain = ["fgbudget-server", "config", "check", "--config", path];
    // Without the flag nothing is opened, so nothing is found.
    assert!(checked(&plain, &[]).is_ok());

    let with_files = [plain.as_slice(), &["--files"]].concat();
    let refused = checked(&with_files, &[]).unwrap_err();
    assert_eq!(
        refused,
        "could not read bank_sync.simplefin_setup_token_file\n\
         simplefin.ca_file holds no PEM certificate"
    );
    for hidden in [
        "5a5a-invented-secret",
        "not a certificate",
        "absent",
        "ca.pem",
    ] {
        assert!(!refused.contains(hidden), "{refused}");
    }

    // Every file usable: the settings print as without the flag.
    std::fs::write(&missing, "invented-token\n").unwrap();
    std::fs::write(
        &ca,
        "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n",
    )
    .unwrap();
    assert_eq!(checked(&with_files, &[]), checked(&plain, &[]));
}
