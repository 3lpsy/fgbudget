use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;

use crate::{
    Api, Config, ConfigError, Environment, LogFormat, LogLevel, Notices, Overrides, Rum,
    TokenExpiration, TracingSettings, UserCreationMode, load, read_secret_file,
};

fn file(contents: &str) -> NamedTempFile {
    let mut file = NamedTempFile::new().unwrap();
    file.write_all(contents.as_bytes()).unwrap();
    file
}

fn load_with(args: Overrides, env: &[(&str, &str)]) -> Result<Config, ConfigError> {
    let env: HashMap<&str, &str> = env.iter().copied().collect();
    load(args, |key| env.get(key).map(|value| (*value).to_owned()))
}

fn args_for(path: &Path) -> Overrides {
    Overrides {
        config: Some(path.to_owned()),
        ..Overrides::default()
    }
}

#[test]
fn the_example_file_parses_to_the_defaults() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config.example.toml");
    let from_example = load_with(args_for(&example), &[]).unwrap();
    let defaults = load_with(Overrides::default(), &[]).unwrap();
    assert_eq!(from_example, defaults);
    assert_eq!(defaults.listen.to_string(), "127.0.0.1:5006");
    assert_eq!(defaults.data_dir, PathBuf::from("data"));
    assert_eq!(defaults.actual_version, "26.10.0");
    assert_eq!(defaults.ui_dir, None);
    assert!(!defaults.dev_mode);
    assert_eq!(defaults.default_budget, None);
    assert_eq!(defaults.timezone, chrono_tz::UTC);
    assert_eq!(defaults.log.format, LogFormat::Json);
    assert_eq!(defaults.log.level, LogLevel::Info);
    assert_eq!(defaults.public_url, None);
    assert_eq!(defaults.openid, None);
    assert_eq!(defaults.auth.token_expiration, TokenExpiration::Never);
    assert_eq!(defaults.auth.user_creation_mode, UserCreationMode::Manual);
}

#[test]
fn a_flag_wins_over_a_variable_which_wins_over_the_file() {
    let file = file(
        "listen = \"127.0.0.1:7001\"\ndata_dir = \"/file\"\nactual_version = \"25.1.0\"\n\
         [log]\nlevel = \"warn\"\n",
    );
    let args = Overrides {
        listen: Some("127.0.0.1:7003".parse().unwrap()),
        ..args_for(file.path())
    };
    let env = [
        ("FGBUDGET_LISTEN", "127.0.0.1:7002"),
        ("FGBUDGET_DATA_DIR", "/env"),
        ("FGBUDGET_LOG_FORMAT", "text"),
        // Exported but blank counts as unset.
        ("FGBUDGET_ACTUAL_VERSION", " "),
    ];
    let config = load_with(args, &env).unwrap();
    assert_eq!(config.listen.to_string(), "127.0.0.1:7003");
    assert_eq!(config.data_dir, PathBuf::from("/env"));
    assert_eq!(config.actual_version, "25.1.0");
    assert_eq!(config.log.format, LogFormat::Text);
    assert_eq!(config.log.level, LogLevel::Warn);
}

#[test]
fn a_bad_file_is_reported_by_line_and_never_by_value() {
    let file = file("listen = \"127.0.0.1:7001\"\nsecret_thing = \"hunter2\"\n");
    let error = load_with(args_for(file.path()), &[])
        .unwrap_err()
        .to_string();
    assert_eq!(
        error,
        "invalid config file at line 2: unknown key or bad value"
    );

    let missing = load_with(args_for(Path::new("/nonexistent/fgbudget.toml")), &[]);
    assert_eq!(
        missing.unwrap_err().to_string(),
        "could not read the config file"
    );
}

#[test]
fn the_advertised_version_must_read_as_an_actual_release() {
    for bad in [
        "26.10",
        "26.10.0-beta",
        "v26.10.0",
        "26..0",
        "26.10.0.1",
        "26.10.000000",
    ] {
        let error = load_with(Overrides::default(), &[("FGBUDGET_ACTUAL_VERSION", bad)]);
        assert!(error.is_err(), "{bad} was accepted");
    }
    let invalid = load_with(Overrides::default(), &[("FGBUDGET_LISTEN", "nowhere")]);
    assert_eq!(invalid.unwrap_err().to_string(), "invalid FGBUDGET_LISTEN");
}

#[test]
fn a_dotenv_file_supplies_only_fgbudget_settings_the_process_does_not_export() {
    let dotenv = file("FGBUDGET_LISTEN=127.0.0.1:7001\nFGBUDGET_DATA_DIR=/dotenv\nOTHER=1\n");
    let environment = Environment::from_path(dotenv.path()).unwrap();
    let process = |key: &str| (key == "FGBUDGET_LISTEN").then(|| "127.0.0.1:7002".to_owned());
    let get = |key: &str| environment.get_with(key, process);
    assert_eq!(get("FGBUDGET_LISTEN").as_deref(), Some("127.0.0.1:7002"));
    assert_eq!(get("FGBUDGET_DATA_DIR").as_deref(), Some("/dotenv"));
    assert_eq!(get("OTHER"), None);

    let absent = Environment::from_path(Path::new("/nonexistent/.env")).unwrap();
    assert_eq!(absent.get_with("FGBUDGET_LISTEN", |_| None), None);
    let broken = file("FGBUDGET_LISTEN=\"unterminated hunter2\n");
    let error = Environment::from_path(broken.path())
        .unwrap_err()
        .to_string();
    assert!(!error.contains("hunter2"), "{error}");
}

const OPENID: &str = "public_url = \"https://budget.example.test/\"\n\
    [auth]\ntoken_expiration = 3600\nuser_creation_mode = \"login\"\n\
    [openid]\nissuer = \"https://id.example.test/realms/home\"\nclient_id = \"fgbudget\"\n\
    client_secret_file = \"/run/secrets/openid\"\n";

#[test]
fn the_openid_settings_come_together_or_not_at_all() {
    let config = load_with(args_for(file(OPENID).path()), &[]).unwrap();
    assert_eq!(
        config.public_url.as_deref(),
        Some("https://budget.example.test")
    );
    assert_eq!(config.auth.token_expiration, TokenExpiration::Seconds(3600));
    assert_eq!(config.auth.user_creation_mode, UserCreationMode::Login);
    let openid = config.openid.unwrap();
    assert_eq!(openid.issuer, "https://id.example.test/realms/home");
    assert_eq!(openid.client_id, "fgbudget");
    assert_eq!(openid.ca_file, None);

    let error = |env: &[(&str, &str)]| {
        load_with(Overrides::default(), env)
            .unwrap_err()
            .to_string()
    };
    let issuer = ("FGBUDGET_OPENID_ISSUER", "https://id.example.test");
    let rest = [
        ("FGBUDGET_OPENID_CLIENT_ID", "fgbudget"),
        ("FGBUDGET_OPENID_CLIENT_SECRET_FILE", "/run/secrets/openid"),
    ];
    assert_eq!(
        error(&[issuer]),
        "openid needs issuer, client_id and client_secret_file together"
    );
    assert_eq!(
        error(&[issuer, rest[0], rest[1]]),
        "openid needs public_url"
    );
    // The provider is reached over TLS; plain HTTP only where no network carries it.
    let public = ("FGBUDGET_PUBLIC_URL", "http://127.0.0.1:5006");
    let plain = ("FGBUDGET_OPENID_ISSUER", "http://id.example.test");
    assert!(error(&[public, plain, rest[0], rest[1]]).starts_with("openid.issuer must be"));
    let local = ("FGBUDGET_OPENID_ISSUER", "http://127.0.0.1:9000/");
    assert!(load_with(Overrides::default(), &[public, local, rest[0], rest[1]]).is_ok());
}

#[test]
fn sign_in_settings_are_validated_and_a_secret_is_never_repeated() {
    let invalid = |key: &str, value: &str| load_with(Overrides::default(), &[(key, value)]);
    for bad in [
        "budget.example.test",
        "ftp://budget.example.test",
        "https://a.test/path",
    ] {
        assert!(invalid("FGBUDGET_PUBLIC_URL", bad).is_err(), "{bad}");
    }
    for bad in ["0", "soon", "-5", "99999999999"] {
        assert!(
            invalid("FGBUDGET_AUTH_TOKEN_EXPIRATION", bad).is_err(),
            "{bad}"
        );
    }
    let provider = invalid("FGBUDGET_AUTH_TOKEN_EXPIRATION", "openid-provider").unwrap();
    assert_eq!(
        provider.auth.token_expiration,
        TokenExpiration::OpenidProvider
    );
    assert!(invalid("FGBUDGET_AUTH_USER_CREATION_MODE", "open").is_err());
    assert!(invalid("FGBUDGET_CLIENT_ADDRESS_HEADER", "X Real IP").is_err());

    let secret = file("  hunter2\n");
    let read = read_secret_file("openid.client_secret_file", secret.path()).unwrap();
    assert_eq!(read.expose(), "hunter2");
    assert_eq!(format!("{read:?}"), "Secret(..)");
    let empty = file("\n");
    let error = read_secret_file("openid.client_secret_file", empty.path()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "openid.client_secret_file must hold one line: the secret"
    );
}

#[test]
fn dev_mode_is_set_only_by_the_file_and_only_on_loopback() {
    let on = file("dev_mode = true\n");
    assert!(load_with(args_for(on.path()), &[]).unwrap().dev_mode);
    // No variable turns it on, and none turns it off.
    let from_env = load_with(Overrides::default(), &[("FGBUDGET_DEV_MODE", "true")]).unwrap();
    assert!(!from_env.dev_mode);
    let exposed = load_with(args_for(on.path()), &[("FGBUDGET_LISTEN", "0.0.0.0:5006")]);
    assert_eq!(
        exposed.unwrap_err().to_string(),
        "dev_mode needs a loopback listen address"
    );
    let off = file("dev_mode = false\nlisten = \"0.0.0.0:5006\"\n");
    assert!(!load_with(args_for(off.path()), &[]).unwrap().dev_mode);
}

#[test]
fn the_worker_and_the_bridge_services_are_off_until_configured() {
    let bridge = load_with(Overrides::default(), &[]).unwrap().bridge;
    assert!(!bridge.worker.enabled);
    assert_eq!(bridge.worker.poll_interval_secs, 300);
    assert!(!bridge.bank_sync.enabled);
    assert_eq!(bridge.bank_sync.simplefin_setup_token_file, None);
    assert!(bridge.bank_sync.links.is_empty());
    assert_eq!(bridge.bank_sync.interval_secs, 21_600);
    assert!(bridge.bank_sync.include_pending);
    assert_eq!(bridge.categorizer, None);
    assert!(!bridge.inbox.auto_apply);
    assert_eq!(bridge.bulk.max_items, 500);
}

#[test]
fn settings_alone_switch_nothing_on() {
    // Everything a feature needs is set, and each stays off without its own switch.
    let env = [
        ("FGBUDGET_BANK_SYNC_KEY_FILE", "/run/secrets/bank"),
        ("FGBUDGET_CATEGORIZER_BASE_URL", "https://llm.example.com/"),
        ("FGBUDGET_CATEGORIZER_MODEL", "local-model"),
        ("FGBUDGET_INBOX_AUTO_CONFIDENCE", "95"),
    ];
    let bridge = load_with(Overrides::default(), &env).unwrap().bridge;
    assert!(!bridge.worker.enabled && !bridge.bank_sync.enabled && !bridge.inbox.auto_apply);
    assert_eq!(bridge.categorizer, None);

    let on = [("FGBUDGET_BANK_SYNC_ENABLED", "true")];
    let error = load_with(Overrides::default(), &on)
        .unwrap_err()
        .to_string();
    assert!(error.contains("key_file"), "{error}");
    let model = [env[1], env[2], ("FGBUDGET_CATEGORIZER_ENABLED", "true")];
    let bridge = load_with(Overrides::default(), &model).unwrap().bridge;
    let categorizer = bridge.categorizer.unwrap();
    assert_eq!((categorizer.reply_retries, categorizer.max_retries), (2, 2));
    let asked = (
        categorizer.suggest_max_items,
        categorizer.suggest_per_minute,
    );
    assert_eq!(asked, (20, 20));
    assert_eq!(
        (categorizer.thinking, categorizer.reasoning_tokens),
        (false, 1024)
    );
    let thinking = [
        model[0],
        model[1],
        model[2],
        ("FGBUDGET_CATEGORIZER_THINKING", "true"),
        ("FGBUDGET_CATEGORIZER_REASONING_TOKENS", "2048"),
    ];
    let bridge = load_with(Overrides::default(), &thinking).unwrap().bridge;
    let categorizer = bridge.categorizer.unwrap();
    assert_eq!(
        (categorizer.thinking, categorizer.reasoning_tokens),
        (true, 2048)
    );
    let starved = [
        model[0],
        model[1],
        model[2],
        ("FGBUDGET_CATEGORIZER_REASONING_TOKENS", "8"),
    ];
    let error = load_with(Overrides::default(), &starved)
        .unwrap_err()
        .to_string();
    assert!(error.contains("REASONING_TOKENS"), "{error}");
    let greedy = [
        model[0],
        model[1],
        model[2],
        ("FGBUDGET_CATEGORIZER_SUGGEST_MAX_ITEMS", "101"),
    ];
    let error = load_with(Overrides::default(), &greedy)
        .unwrap_err()
        .to_string();
    assert!(error.contains("SUGGEST_MAX_ITEMS"), "{error}");
    assert!(!bridge.bank_sync.enabled && !bridge.inbox.auto_apply);
}

#[test]
fn bank_sync_is_seeded_from_a_token_file_a_budget_and_links() {
    let file = file(
        "[bank_sync]
enabled = true
key_file = \"/run/secrets/bank\"
\
         simplefin_setup_token_file = \"/run/secrets/setup-token\"
\
         budget = \"invented-budget-1a2b3c4\"
\
         [bank_sync.links]
\"Everyday Checking\" = \"Checking\"
\"ACT-2\" = \"Savings\"
",
    );
    let sync = load_with(args_for(file.path()), &[])
        .unwrap()
        .bridge
        .bank_sync;
    assert!(sync.enabled);
    assert_eq!(
        sync.simplefin_setup_token_file,
        Some(PathBuf::from("/run/secrets/setup-token"))
    );
    assert_eq!(sync.budget.as_deref(), Some("invented-budget-1a2b3c4"));
    let pair = |bank: &str, budget: &str| (bank.to_owned(), budget.to_owned());
    assert_eq!(
        sync.links,
        [
            pair("ACT-2", "Savings"),
            pair("Everyday Checking", "Checking")
        ]
    );

    let env = [("FGBUDGET_BANK_SYNC_LINKS", "Card = Credit card; ACT-9=Cash")];
    let sync = load_with(Overrides::default(), &env)
        .unwrap()
        .bridge
        .bank_sync;
    assert_eq!(
        sync.links,
        [pair("ACT-9", "Cash"), pair("Card", "Credit card")]
    );
    for bad in [
        [("FGBUDGET_BANK_SYNC_LINKS", "no pair here")],
        [("FGBUDGET_BANK_SYNC_LINKS", "Card=")],
        [("FGBUDGET_BANK_SYNC_BUDGET", "../etc")],
    ] {
        assert!(load_with(Overrides::default(), &bad).is_err());
    }
}

#[test]
fn a_variable_wins_over_the_bridge_tables_of_the_file() {
    let file = file(
        "[worker]\nenabled = true\npoll_interval_secs = 600\n\
         [bank_sync]\nkey_file = \"/file/key\"\ninclude_pending = true\n\
         [categorizer]\nenabled = true\nbase_url = \"http://127.0.0.1:8080/\"\nmodel = \"file-model\"\n",
    );
    let env = [
        ("FGBUDGET_WORKER_POLL_INTERVAL_SECS", "900"),
        ("FGBUDGET_BANK_SYNC_KEY_FILE", "/env/key"),
        ("FGBUDGET_CATEGORIZER_MODEL", "env-model"),
    ];
    let bridge = load_with(args_for(file.path()), &env).unwrap().bridge;
    assert!(bridge.worker.enabled);
    assert_eq!(bridge.worker.poll_interval_secs, 900);
    assert_eq!(bridge.bank_sync.key_file, Some(PathBuf::from("/env/key")));
    assert!(bridge.bank_sync.include_pending);
    let categorizer = bridge.categorizer.unwrap();
    assert_eq!(categorizer.endpoint.model, "env-model");
    assert_eq!(categorizer.endpoint.base_url, "http://127.0.0.1:8080/");
}

#[test]
fn bridge_numbers_outside_their_range_are_refused_by_name_only() {
    for (key, value) in [
        ("FGBUDGET_WORKER_POLL_INTERVAL_SECS", "5"),
        ("FGBUDGET_BANK_SYNC_INTERVAL_SECS", "600"),
        ("FGBUDGET_BANK_SYNC_FIRST_SYNC_DAYS", "3000"),
        ("FGBUDGET_INBOX_SURE_CONFIDENCE", "101"),
        ("FGBUDGET_MERGE_AMOUNT_TOLERANCE_PERCENT", "101"),
        ("FGBUDGET_MERGE_WINDOW_DAYS", "61"),
        ("FGBUDGET_BULK_MAX_ITEMS", "5001"),
        ("FGBUDGET_BULK_MAX_ITEMS", "0"),
        ("FGBUDGET_INBOX_AUTO_CONFIDENCE", "50"),
        ("FGBUDGET_SIMPLEFIN_PROTOCOL_VERSION", "3"),
        ("FGBUDGET_WORKER_CONCURRENCY", "many"),
    ] {
        let error = load_with(Overrides::default(), &[(key, value)])
            .unwrap_err()
            .to_string();
        assert!(error.contains("FGBUDGET_"), "{key}: {error}");
        assert!(!error.contains("many"), "{key}: {error}");
    }
}

#[test]
fn a_model_endpoint_is_https_or_loopback_and_comes_with_its_model() {
    let on = ("FGBUDGET_CATEGORIZER_ENABLED", "true");
    let alone = [on, ("FGBUDGET_CATEGORIZER_MODEL", "local-model")];
    assert!(load_with(Overrides::default(), &alone).is_err());
    let plain = [
        on,
        ("FGBUDGET_CATEGORIZER_BASE_URL", "http://llm.example.com/"),
        ("FGBUDGET_CATEGORIZER_MODEL", "local-model"),
    ];
    let error = load_with(Overrides::default(), &plain)
        .unwrap_err()
        .to_string();
    assert!(!error.contains("llm.example.com"), "{error}");
    let secret = [
        on,
        (
            "FGBUDGET_CATEGORIZER_BASE_URL",
            "https://user:hunter2@llm.example.com/",
        ),
        ("FGBUDGET_CATEGORIZER_MODEL", "local-model"),
    ];
    let error = load_with(Overrides::default(), &secret)
        .unwrap_err()
        .to_string();
    assert!(!error.contains("hunter2"), "{error}");
}

#[test]
fn retired_receipt_settings_still_load_and_do_nothing() {
    let env = [
        ("FGBUDGET_RECEIPTS_ENABLED", "true"),
        ("FGBUDGET_RECEIPTS_S3_SECRET_KEY_FILE", "/run/CANARY/s3"),
        ("FGBUDGET_RECEIPTS_MAX_ATTEMPTS", "not a number"),
    ];
    let table = file("[receipts]\nenabled = false\ns3_prefix = \"inbound/\"\n");
    let config = load_with(args_for(table.path()), &env).unwrap();
    assert_eq!(
        config.retired,
        [
            "receipts.enabled",
            "receipts.max_attempts",
            "receipts.s3_prefix",
            "receipts.s3_secret_key_file"
        ]
    );
    assert!(!config.bridge.mail.enabled);
    let report = report_with(args_for(table.path()), &env);
    let retired = "(set, but retired: it does nothing)".to_owned();
    let of = |key: &str| line(&report, key);
    assert_eq!(
        of("FGBUDGET_RECEIPTS_ENABLED"),
        (retired.clone(), crate::Source::Env)
    );
    assert_eq!(
        of("FGBUDGET_RECEIPTS_S3_PREFIX"),
        (retired, crate::Source::File)
    );
    assert!(!report.to_string().contains("CANARY"));
    assert!(
        load_with(Overrides::default(), &[])
            .unwrap()
            .retired
            .is_empty()
    );

    // The table takes only the keys it had.
    let typo = file("[receipts]\ns3_bucket_name = \"inbound\"\n");
    let error = load_with(args_for(typo.path()), &[])
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("receipts.s3_bucket_name is not a setting"),
        "{error}"
    );
}

#[test]
fn the_default_budget_and_the_zone_are_validated() {
    let env = [
        ("FGBUDGET_DEFAULT_BUDGET", "invented-budget-1a2b3c4"),
        ("FGBUDGET_TIMEZONE", "America/Chicago"),
    ];
    let config = load_with(Overrides::default(), &env).unwrap();
    assert_eq!(
        config.default_budget.as_deref(),
        Some("invented-budget-1a2b3c4")
    );
    assert_eq!(config.timezone, chrono_tz::America::Chicago);
    for bad in [
        [("FGBUDGET_DEFAULT_BUDGET", "../etc")],
        [("FGBUDGET_TIMEZONE", "Mars/Olympus")],
    ] {
        assert!(load_with(Overrides::default(), &bad).is_err());
    }
}

#[test]
fn declared_budgets_are_a_directory_and_amounts_need_one() {
    let file = file("declared_dir = \"/file/declared\"\n");
    let env = [
        ("FGBUDGET_DECLARED_DIR", "/env/declared"),
        (
            "FGBUDGET_DECLARED_AMOUNTS_FILE",
            "/run/secrets/amounts.toml",
        ),
    ];
    let config = load_with(args_for(file.path()), &env).unwrap();
    assert_eq!(config.declared_dir, Some(PathBuf::from("/env/declared")));
    let amounts = PathBuf::from("/run/secrets/amounts.toml");
    assert_eq!(config.declared_amounts_file, Some(amounts));

    let alone = [(
        "FGBUDGET_DECLARED_AMOUNTS_FILE",
        "/run/secrets/amounts.toml",
    )];
    let error = load_with(Overrides::default(), &alone).unwrap_err();
    assert_eq!(
        error.to_string(),
        "declared_amounts_file needs declared_dir"
    );
    let defaults = load_with(Overrides::default(), &[]).unwrap();
    assert!(defaults.declared_dir.is_none() && defaults.declared_amounts_file.is_none());
}

#[test]
fn observing_is_modest_by_default_and_exports_nothing() {
    let defaults = load_with(Overrides::default(), &[]).unwrap();
    assert_eq!(defaults.log.slow_request_ms, 1_000);
    assert_eq!(defaults.log.slow_query_ms, 200);
    assert_eq!(defaults.log.slow_outbound_ms, 30_000);
    assert_eq!(defaults.log.buffer_events, 2_000);
    assert_eq!(defaults.log.buffer_bytes, 1024 * 1024);
    assert!(!defaults.log.store_enabled);
    assert_eq!(
        (defaults.log.store_days, defaults.log.store_bytes),
        (14, 256 * 1024 * 1024)
    );
    assert_eq!(defaults.notices, Notices::default());
    assert_eq!(
        (defaults.notices.max_age_days, defaults.notices.max_count),
        (30, 1_000)
    );
    assert_eq!(defaults.tracing, TracingSettings::default());
    assert!(!defaults.tracing.enabled);
    assert_eq!(defaults.tracing.describe(), "off");
    assert_eq!(defaults.rum, None);
    assert_eq!(Rum::describe(None), "off");
}

#[test]
fn the_log_and_notices_bounds_are_read_and_checked() {
    let file = file("[log]\nslow_request_ms = 250\nbuffer_events = 0\n[notices]\nmax_count = 5\n");
    let env = [
        ("FGBUDGET_LOG_SLOW_QUERY_MS", "0"),
        ("FGBUDGET_LOG_SLOW_OUTBOUND_MS", "5000"),
        ("FGBUDGET_LOG_BUFFER_BYTES", "4096"),
        ("FGBUDGET_LOG_STORE_ENABLED", "true"),
        ("FGBUDGET_LOG_STORE_DAYS", "30"),
        ("FGBUDGET_NOTICES_MAX_AGE_DAYS", "7"),
    ];
    let config = load_with(args_for(file.path()), &env).unwrap();
    assert_eq!(
        (config.log.slow_request_ms, config.log.slow_query_ms),
        (250, 0)
    );
    assert_eq!(config.log.slow_outbound_ms, 5_000);
    assert_eq!(
        (config.log.buffer_events, config.log.buffer_bytes),
        (0, 4096)
    );
    assert_eq!(
        (config.log.store_enabled, config.log.store_days),
        (true, 30)
    );
    assert_eq!(
        (config.notices.max_age_days, config.notices.max_count),
        (7, 5)
    );
    for (key, value) in [
        ("FGBUDGET_LOG_SLOW_REQUEST_MS", "600001"),
        ("FGBUDGET_LOG_SLOW_OUTBOUND_MS", "600001"),
        ("FGBUDGET_LOG_BUFFER_EVENTS", "100001"),
        ("FGBUDGET_LOG_BUFFER_BYTES", "100"),
        ("FGBUDGET_LOG_STORE_DAYS", "0"),
        ("FGBUDGET_LOG_STORE_BYTES", "1024"),
        ("FGBUDGET_NOTICES_MAX_AGE_DAYS", "0"),
        ("FGBUDGET_NOTICES_MAX_COUNT", "100001"),
        ("FGBUDGET_LOG_SLOW_QUERY_MS", "soon"),
    ] {
        assert!(
            load_with(Overrides::default(), &[(key, value)]).is_err(),
            "{key}"
        );
    }
}

#[test]
fn tracing_needs_a_credential_free_https_endpoint_only_when_it_is_on() {
    // Off: nothing else is judged, so a half-written table cannot stop the server.
    let off = [
        ("FGBUDGET_TRACING_ENDPOINT", "not a url"),
        ("FGBUDGET_TRACING_SAMPLE_RATE", "7"),
    ];
    assert!(
        !load_with(Overrides::default(), &off)
            .unwrap()
            .tracing
            .enabled
    );

    let file = file(
        "[telemetry.tracing]\nenabled = true\nendpoint = \"https://collector.example.com/v1/traces\"\n\
         headers_file = \"/run/secrets/fgbudget-otlp-headers.json\"\nsample_rate = 0.5\n",
    );
    let env = [("FGBUDGET_TRACING_ENVIRONMENT", "staging")];
    let on = load_with(args_for(file.path()), &env).unwrap().tracing;
    assert!(on.enabled);
    assert_eq!(on.endpoint, "https://collector.example.com/v1/traces");
    assert_eq!(
        on.headers_file,
        Some(PathBuf::from("/run/secrets/fgbudget-otlp-headers.json"))
    );
    assert_eq!(
        (on.sample_rate, on.service_name.as_str()),
        (0.5, "fgbudget")
    );
    assert_eq!(on.describe(), "on, service fgbudget, environment staging");

    let with = |key: &'static str, value: &'static str| {
        let env = [
            ("FGBUDGET_TRACING_ENABLED", "true"),
            (
                "FGBUDGET_TRACING_ENDPOINT",
                "https://collector.example.com/v1/traces",
            ),
            (key, value),
        ];
        load_with(Overrides::default(), &env)
    };
    assert!(with("FGBUDGET_TRACING_SAMPLE_RATE", "1").is_ok());
    for (key, value) in [
        (
            "FGBUDGET_TRACING_ENDPOINT",
            "http://collector.example.com/v1/traces",
        ),
        (
            "FGBUDGET_TRACING_ENDPOINT",
            "https://user:invented@collector.example.com/v1/traces",
        ),
        (
            "FGBUDGET_TRACING_ENDPOINT",
            "https://collector.example.com/v1/traces?token=invented",
        ),
        ("FGBUDGET_TRACING_SAMPLE_RATE", "1.5"),
        ("FGBUDGET_TRACING_SAMPLE_RATE", "NaN"),
        ("FGBUDGET_TRACING_SERVICE_NAME", "two words"),
        ("FGBUDGET_TRACING_ENVIRONMENT", ""),
    ] {
        let refused = with(key, value);
        // A blank variable is unset, so the default environment stands.
        if value.is_empty() {
            assert!(refused.is_ok(), "{key}");
            continue;
        }
        let message = refused.unwrap_err().to_string();
        assert!(
            message.starts_with("telemetry.tracing."),
            "{key}: {message}"
        );
        assert!(!message.contains("invented"), "{message}");
    }
}

#[test]
fn rum_is_off_unless_enabled_and_then_every_value_must_have_its_shape() {
    // Values without the switch enable nothing.
    let stray = [
        ("FGBUDGET_UI_RUM_ORGANIZATION", "example"),
        ("FGBUDGET_UI_RUM_CLIENT_TOKEN", "invented-public-token"),
        ("FGBUDGET_UI_RUM_SITE", "rum.example.com"),
    ];
    assert_eq!(load_with(Overrides::default(), &stray).unwrap().rum, None);

    let file = file(
        "[ui.rum]\nenabled = true\norganization = \"example\"\nclient_token = \"invented-public-token\"\n",
    );
    let rum = load_with(args_for(file.path()), &[]).unwrap().rum.unwrap();
    assert_eq!(
        (rum.site.as_str(), rum.service.as_str(), rum.env.as_str()),
        ("", "fgbudget", "production")
    );
    assert_eq!(rum.session_sample_rate, 100);
    assert_eq!(rum.connect_origin(), None);
    assert_eq!(
        Rum::describe(Some(&rum)),
        "on, site self, organization example"
    );
    assert!(!Rum::describe(Some(&rum)).contains("invented"));

    let env = [
        ("FGBUDGET_UI_RUM_SITE", "rum.example.com:8443"),
        ("FGBUDGET_UI_RUM_SESSION_SAMPLE_RATE", "25"),
    ];
    let rum = load_with(args_for(file.path()), &env).unwrap().rum.unwrap();
    assert_eq!(
        rum.connect_origin().as_deref(),
        Some("https://rum.example.com:8443")
    );
    assert_eq!(rum.session_sample_rate, 25);

    for (key, value) in [
        ("FGBUDGET_UI_RUM_ORGANIZATION", "two words"),
        ("FGBUDGET_UI_RUM_CLIENT_TOKEN", "has/slash"),
        ("FGBUDGET_UI_RUM_SITE", "https://rum.example.com"),
        ("FGBUDGET_UI_RUM_SITE", "rum.example.com/path"),
        ("FGBUDGET_UI_RUM_SERVICE", "Capital"),
        ("FGBUDGET_UI_RUM_ENV", "-leading"),
        ("FGBUDGET_UI_RUM_SESSION_SAMPLE_RATE", "101"),
    ] {
        let refused = load_with(args_for(file.path()), &[(key, value)]);
        assert!(refused.is_err(), "{key}={value}");
    }
    // Enabled with nothing else is refused: an organization and a token are required.
    assert!(load_with(Overrides::default(), &[("FGBUDGET_UI_RUM_ENABLED", "true")]).is_err());
}

#[test]
fn declared_people_are_a_file_that_needs_the_directory() {
    let env = [
        ("FGBUDGET_DECLARED_DIR", "/env/declared"),
        ("FGBUDGET_DECLARED_PEOPLE_FILE", "/run/secrets/people.toml"),
    ];
    let args = Overrides {
        declared_people_file: Some(PathBuf::from("/flag/people.toml")),
        ..Overrides::default()
    };
    let config = load_with(Overrides::default(), &env).unwrap();
    let people = PathBuf::from("/run/secrets/people.toml");
    assert_eq!(config.declared_people_file, Some(people));
    let config = load_with(args, &env).unwrap();
    let people = PathBuf::from("/flag/people.toml");
    assert_eq!(config.declared_people_file, Some(people));

    let alone = [("FGBUDGET_DECLARED_PEOPLE_FILE", "/run/secrets/people.toml")];
    let error = load_with(Overrides::default(), &alone).unwrap_err();
    assert_eq!(error.to_string(), "declared_people_file needs declared_dir");
    let defaults = load_with(Overrides::default(), &[]).unwrap();
    assert!(defaults.declared_people_file.is_none());
}

fn exported(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = |(name, value): &(&str, &str)| ((*name).to_owned(), (*value).to_owned());
    pairs.iter().map(owned).collect()
}

#[test]
fn an_unknown_fgbudget_variable_is_refused_with_the_nearest_setting() {
    let none = Environment::default();
    let typo = exported(&[("FGBUDGET_WORKER_ENABLE", "true"), ("PATH", "/bin")]);
    let error = none.ensure_known(&typo).unwrap_err().to_string();
    assert_eq!(
        error,
        "unknown variable FGBUDGET_WORKER_ENABLE in the environment: \
         did you mean FGBUDGET_WORKER_ENABLED?"
    );
    // Too far from every setting for a guess; the value is never repeated.
    let stranger = exported(&[("FGBUDGET_COLOUR_SCHEME", "hunter2")]);
    let error = none.ensure_known(&stranger).unwrap_err().to_string();
    assert!(error.ends_with("config.example.toml lists every setting"));
    assert!(!error.contains("hunter2"), "{error}");
}

#[test]
fn known_blank_and_tooling_variables_are_let_through() {
    let none = Environment::default();
    let fine = exported(&[
        ("FGBUDGET_WORKER_ENABLED", "true"),
        ("FGBUDGET_CONFIG", "config.toml"),
        // Blank counts as unset, a typo included.
        ("FGBUDGET_WORKER_ENABLE", " "),
        // What the journeys, the compatibility client and the build export.
        ("FGBUDGET_E2E_BINARY", "/tmp/fgbudget-server"),
        ("FGBUDGET_URL", "http://127.0.0.1:5006"),
        ("FGBUDGET_BUDGET_ID", "0000"),
        ("FGBUDGET_SOURCE_REVISION", "0123abc"),
        ("OTHER_WORKER_ENABLE", "1"),
    ]);
    assert!(none.ensure_known(&fine).is_ok());
}

#[test]
fn an_unknown_fgbudget_line_of_the_dotenv_file_is_refused_too() {
    let dotenv = file("FGBUDGET_LISTEN=127.0.0.1:7001\nFGBUDGET_DATADIR=/dotenv\nOTHER=1\n");
    let environment = Environment::from_path(dotenv.path()).unwrap();
    let error = environment.ensure_known(&[]).unwrap_err().to_string();
    assert_eq!(
        error,
        "unknown variable FGBUDGET_DATADIR in the .env file: did you mean FGBUDGET_DATA_DIR?"
    );
    let fine = file("FGBUDGET_LISTEN=127.0.0.1:7001\nOTHER=1\n");
    let environment = Environment::from_path(fine.path()).unwrap();
    assert!(environment.ensure_known(&[]).is_ok());
}

/// Every `"FGBUDGET_..."` literal in one source file that is a whole variable name.
fn variables_in(source: &str, found: &mut std::collections::BTreeSet<String>) {
    for piece in source.split("\"FGBUDGET_").skip(1) {
        let rest: String = piece
            .chars()
            .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
            .collect();
        // The bare prefix is how the names are recognized, not one of them.
        if !rest.is_empty() && piece[rest.len()..].starts_with('"') {
            found.insert(format!("FGBUDGET_{rest}"));
        }
    }
}

#[test]
fn the_known_variables_are_exactly_the_ones_the_source_reads() {
    let mut read = std::collections::BTreeSet::new();
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                folders.push(path);
            } else if name != "tests.rs" && name != "known.rs" {
                variables_in(&std::fs::read_to_string(&path).unwrap(), &mut read);
            }
        }
    }
    let known: std::collections::BTreeSet<String> = crate::known::VARIABLES
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    assert_eq!(known.len(), crate::known::VARIABLES.len(), "a name twice");
    assert_eq!(known, read);
}

#[test]
fn a_mail_store_endpoint_is_checked_with_the_settings_and_never_quoted() {
    let with = |endpoint: &'static str| {
        let env = [
            ("FGBUDGET_MAIL_ENABLED", "true"),
            ("FGBUDGET_MAIL_S3_BUCKET", "mail-inbound"),
            ("FGBUDGET_MAIL_S3_REGION", "us-east-1"),
            ("FGBUDGET_MAIL_S3_ACCESS_KEY_ID", "AKIAEXAMPLEEXAMPLE00"),
            ("FGBUDGET_MAIL_S3_SECRET_KEY_FILE", "/run/secrets/s3"),
            ("FGBUDGET_MAIL_ALLOWED_SENDERS", "robin@example.test"),
            ("FGBUDGET_MAIL_S3_ENDPOINT", endpoint),
        ];
        load_with(Overrides::default(), &env).map(|config| config.bridge.mail.inbound)
    };
    for good in [
        "https://s3.example.com",
        "https://s3.example.com:9000/",
        "http://127.0.0.1:3900",
        "http://[::1]:3900",
    ] {
        let intake = with(good).unwrap().unwrap();
        assert_eq!(intake.s3_endpoint.as_deref(), Some(good));
    }
    for bad in [
        "s3.example.com",
        "http://s3.example.com",
        "http://localhost:3900",
        "ftp://s3.example.com",
        "https://user:hunter2@s3.example.com",
        "https://s3.example.com/bucket",
        "https://s3.example.com/?x=1",
        "https://s3.example.com/#top",
    ] {
        let error = with(bad).unwrap_err().to_string();
        assert!(error.contains("FGBUDGET_MAIL_S3_ENDPOINT"), "{error}");
        assert!(!error.contains("hunter2") && !error.contains("example.com"));
    }
}

#[test]
fn old_records_are_kept_400_days_unless_the_worker_is_told_otherwise() {
    let worker = load_with(Overrides::default(), &[]).unwrap().bridge.worker;
    assert_eq!(worker.records_max_age_days, 400);
    let file = file("[worker]\nrecords_max_age_days = 90\n");
    let worker = load_with(args_for(file.path()), &[]).unwrap().bridge.worker;
    assert_eq!(worker.records_max_age_days, 90);
    let env = [("FGBUDGET_WORKER_RECORDS_MAX_AGE_DAYS", "29")];
    let error = load_with(Overrides::default(), &env).unwrap_err();
    let error = error.to_string();
    assert!(
        error.contains("FGBUDGET_WORKER_RECORDS_MAX_AGE_DAYS"),
        "{error}"
    );
}

#[test]
fn simplefin_accounts_timeout_defaults_to_15_seconds_and_stays_within_a_minute() {
    let simplefin = load_with(Overrides::default(), &[])
        .unwrap()
        .bridge
        .simplefin;
    assert_eq!(
        (
            simplefin.accounts_timeout_secs,
            simplefin.request_timeout_secs
        ),
        (15, 60)
    );
    let file = file("[simplefin]\naccounts_timeout_secs = 8\n");
    let from_file = load_with(args_for(file.path()), &[]).unwrap();
    assert_eq!(from_file.bridge.simplefin.accounts_timeout_secs, 8);
    let env = [("FGBUDGET_SIMPLEFIN_ACCOUNTS_TIMEOUT_SECS", "30")];
    let from_env = load_with(args_for(file.path()), &env).unwrap();
    assert_eq!(from_env.bridge.simplefin.accounts_timeout_secs, 30);
    for refused in ["0", "61"] {
        let env = [("FGBUDGET_SIMPLEFIN_ACCOUNTS_TIMEOUT_SECS", refused)];
        let error = load_with(Overrides::default(), &env).unwrap_err();
        let error = error.to_string();
        assert!(
            error.contains("FGBUDGET_SIMPLEFIN_ACCOUNTS_TIMEOUT_SECS"),
            "{error}"
        );
    }
}

#[test]
fn simplefin_daily_requests_default_to_20_and_never_fall_below_one_syncs_windows() {
    let simplefin = load_with(Overrides::default(), &[])
        .unwrap()
        .bridge
        .simplefin;
    assert_eq!(simplefin.max_daily_requests, 20);
    let set = [
        ("FGBUDGET_SIMPLEFIN_MAX_DAILY_REQUESTS", "6"),
        ("FGBUDGET_SIMPLEFIN_MAX_WINDOWS", "6"),
    ];
    let simplefin = load_with(Overrides::default(), &set)
        .unwrap()
        .bridge
        .simplefin;
    assert_eq!(simplefin.max_daily_requests, 6);
    for refused in [
        vec![("FGBUDGET_SIMPLEFIN_MAX_DAILY_REQUESTS", "0")],
        vec![("FGBUDGET_SIMPLEFIN_MAX_DAILY_REQUESTS", "25")],
        vec![("FGBUDGET_SIMPLEFIN_MAX_DAILY_REQUESTS", "7")],
        vec![("FGBUDGET_SIMPLEFIN_MAX_WINDOWS", "24")],
    ] {
        let error = load_with(Overrides::default(), &refused).unwrap_err();
        let error = error.to_string();
        assert!(error.contains("FGBUDGET_SIMPLEFIN_MAX_"), "{error}");
    }
}

#[test]
fn backups_are_off_daily_and_three_deep_until_configured() {
    let backup = load_with(Overrides::default(), &[]).unwrap().bridge.backup;
    assert_eq!(
        (backup.enabled, backup.interval_secs, backup.keep),
        (false, 86_400, 3)
    );
    let file = file(
        "[worker]\nenabled = true\n[backup]\nenabled = true\ninterval_secs = 7200\nkeep = 10\n",
    );
    let env = [("FGBUDGET_BACKUP_KEEP", "5")];
    let backup = load_with(args_for(file.path()), &env).unwrap().bridge;
    let backup = backup.backup;
    assert_eq!(
        (backup.enabled, backup.interval_secs, backup.keep),
        (true, 7200, 5)
    );
    for (key, value) in [
        ("FGBUDGET_BACKUP_INTERVAL_SECS", "60"),
        ("FGBUDGET_BACKUP_KEEP", "0"),
    ] {
        let error = load_with(Overrides::default(), &[(key, value)]).unwrap_err();
        assert!(error.to_string().contains(key), "{error}");
    }
    let unknown = file_with_unknown_backup_key();
    assert!(load_with(args_for(unknown.path()), &[]).is_err());
}

fn file_with_unknown_backup_key() -> NamedTempFile {
    file("[backup]\ndirectory = \"/elsewhere\"\n")
}

fn refusal(env: &[(&str, &str)]) -> String {
    load_with(Overrides::default(), env)
        .unwrap_err()
        .to_string()
}

#[test]
fn feature_worker_is_off_by_default_and_needs_nothing_else() {
    assert!(
        !load_with(Overrides::default(), &[])
            .unwrap()
            .bridge
            .worker
            .enabled
    );
    let on = [("FGBUDGET_WORKER_ENABLED", "true")];
    assert!(
        load_with(Overrides::default(), &on)
            .unwrap()
            .bridge
            .worker
            .enabled
    );
}

#[test]
fn feature_bank_sync_is_off_by_default_and_names_the_key_file_it_lacks() {
    assert!(
        !load_with(Overrides::default(), &[])
            .unwrap()
            .bridge
            .bank_sync
            .enabled
    );
    let error = refusal(&[("FGBUDGET_BANK_SYNC_ENABLED", "true")]);
    assert_eq!(error, "bank_sync.enabled needs key_file");
}

#[test]
fn bank_sync_asks_for_pending_rows_unless_the_environment_says_not_to() {
    let pending = |env: &[(&str, &str)]| {
        let config = load_with(Overrides::default(), env).unwrap();
        config.bridge.bank_sync.include_pending
    };
    assert!(pending(&[]));
    assert!(pending(&[("FGBUDGET_BANK_SYNC_INCLUDE_PENDING", "true")]));
    assert!(!pending(&[("FGBUDGET_BANK_SYNC_INCLUDE_PENDING", "false")]));
    let error = refusal(&[("FGBUDGET_BANK_SYNC_INCLUDE_PENDING", "sometimes")]);
    assert!(
        error.contains("FGBUDGET_BANK_SYNC_INCLUDE_PENDING"),
        "{error}"
    );
}

#[test]
fn feature_categorizer_is_off_by_default_and_names_the_keys_it_lacks() {
    assert_eq!(
        load_with(Overrides::default(), &[])
            .unwrap()
            .bridge
            .categorizer,
        None
    );
    let on = ("FGBUDGET_CATEGORIZER_ENABLED", "true");
    let url = (
        "FGBUDGET_CATEGORIZER_BASE_URL",
        "https://canary.example.test/v1",
    );
    for env in [vec![on], vec![on, url]] {
        let error = refusal(&env);
        assert_eq!(error, "categorizer.enabled needs base_url and model");
    }
}

#[test]
fn feature_inbox_auto_apply_is_off_by_default_and_needs_nothing_else() {
    assert!(
        !load_with(Overrides::default(), &[])
            .unwrap()
            .bridge
            .inbox
            .auto_apply
    );
    let on = [("FGBUDGET_INBOX_AUTO_APPLY", "true")];
    assert!(
        load_with(Overrides::default(), &on)
            .unwrap()
            .bridge
            .inbox
            .auto_apply
    );
}

#[test]
fn feature_backups_are_off_by_default_and_need_the_worker() {
    assert!(
        !load_with(Overrides::default(), &[])
            .unwrap()
            .bridge
            .backup
            .enabled
    );
    let on = ("FGBUDGET_BACKUP_ENABLED", "true");
    assert_eq!(refusal(&[on]), "backup.enabled needs worker.enabled");
    let both = [on, ("FGBUDGET_WORKER_ENABLED", "true")];
    assert!(
        load_with(Overrides::default(), &both)
            .unwrap()
            .bridge
            .backup
            .enabled
    );
}

#[test]
fn feature_tracing_is_off_by_default_and_names_the_endpoint_it_lacks() {
    assert!(
        !load_with(Overrides::default(), &[])
            .unwrap()
            .tracing
            .enabled
    );
    let error = refusal(&[("FGBUDGET_TRACING_ENABLED", "true")]);
    assert!(error.contains("telemetry.tracing.endpoint"), "{error}");
}

#[test]
fn feature_rum_is_off_by_default_and_names_the_key_it_lacks() {
    assert_eq!(load_with(Overrides::default(), &[]).unwrap().rum, None);
    let on = ("FGBUDGET_UI_RUM_ENABLED", "true");
    let error = refusal(&[on]);
    assert!(error.contains("ui.rum.organization"), "{error}");
    let error = refusal(&[on, ("FGBUDGET_UI_RUM_ORGANIZATION", "canary-org")]);
    assert!(error.contains("ui.rum.client_token"), "{error}");
    assert!(!error.contains("canary"), "{error}");
}

fn is_retired(name: &str) -> bool {
    crate::retired::RETIRED
        .iter()
        .any(|(_, variable)| *variable == name)
}

fn report_with(args: Overrides, env: &[(&str, &str)]) -> crate::Report {
    let env: HashMap<&str, &str> = env.iter().copied().collect();
    let lookup = |key: &str| env.get(key).map(|value| (*value).to_owned());
    crate::load_with_report(args, lookup).unwrap().1
}

fn line(report: &crate::Report, key: &str) -> (String, crate::Source) {
    let lines = report.lines();
    let found = lines.iter().find(|line| line.key == key);
    let found = found.unwrap_or_else(|| panic!("{key} is not in the report"));
    (found.value.clone(), found.source)
}

#[test]
fn report_names_the_source_of_each_value_default_file_env_and_flag() {
    use crate::Source;
    let file = file("data_dir = \"/file\"\ndev_mode = true\n[log]\nlevel = \"warn\"\n");
    let args = Overrides {
        actual_version: Some("26.11.0".to_owned()),
        ..args_for(file.path())
    };
    let env = [
        ("FGBUDGET_LOG_LEVEL", "debug"),
        ("FGBUDGET_TIMEZONE", "UTC"),
    ];
    let report = report_with(args, &env);
    let of = |key: &str| line(&report, key);
    assert_eq!(
        of("FGBUDGET_LISTEN"),
        ("127.0.0.1:5006".into(), Source::Default)
    );
    assert_eq!(of("FGBUDGET_DATA_DIR"), ("/file".into(), Source::File));
    assert_eq!(of("FGBUDGET_LOG_LEVEL"), ("debug".into(), Source::Env));
    assert_eq!(
        of("FGBUDGET_ACTUAL_VERSION"),
        ("26.11.0".into(), Source::Flag)
    );
    assert_eq!(of("dev_mode"), ("true".into(), Source::File));
    assert_eq!(of("FGBUDGET_CONFIG").1, Source::Flag);
    assert_eq!(
        of("FGBUDGET_PUBLIC_URL"),
        ("(unset)".into(), Source::Default)
    );
    assert_eq!(
        of("FGBUDGET_WORKER_ENABLED"),
        ("false".into(), Source::Default)
    );
    assert_eq!(
        of("FGBUDGET_LOCALE_CURRENCY"),
        ("USD".into(), Source::Default)
    );

    let text = report.to_string();
    let keys: Vec<&str> = text
        .lines()
        .filter_map(|line| line.split(" = ").next())
        .collect();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    assert_eq!(keys, sorted, "the report is sorted by key");
    assert!(
        text.contains("FGBUDGET_LOG_LEVEL = debug  (env)\n"),
        "{text}"
    );
    assert!(text.contains("dev_mode = true  (file)\n"), "{text}");
}

#[test]
fn report_says_a_variable_is_set_but_unread_while_its_feature_is_off() {
    let env = [("FGBUDGET_CATEGORIZER_MODEL", "local-small")];
    let report = report_with(Overrides::default(), &env);
    let (value, source) = line(&report, "FGBUDGET_CATEGORIZER_MODEL");
    assert!(value.contains("not read"), "{value}");
    assert_eq!(source, crate::Source::Env);
    assert!(!report.to_string().contains("local-small"));
}

/// Every feature on and every secret-bearing key set to a value holding `CANARY`.
const ALL_ON: &[(&str, &str)] = &[
    ("FGBUDGET_PUBLIC_URL", "https://budget.example.test"),
    ("FGBUDGET_OPENID_ISSUER", "https://id.example.test"),
    ("FGBUDGET_OPENID_CLIENT_ID", "fgbudget"),
    ("FGBUDGET_OPENID_CLIENT_SECRET_FILE", "/run/CANARY/openid"),
    ("FGBUDGET_MCP_CONSENT_CLI_ID", "budget-cli"),
    ("FGBUDGET_MCP_CONSENT_UPSTREAM_ID", "budget-consent"),
    (
        "FGBUDGET_MCP_CONSENT_UPSTREAM_SECRET_FILE",
        "/run/CANARY/consent",
    ),
    ("FGBUDGET_MCP_OAUTH_CLIENT_ID", "budget-api"),
    ("FGBUDGET_MCP_OAUTH_CLIENT_SECRET_FILE", "/run/CANARY/mcp"),
    ("FGBUDGET_OPENID_CA_FILE", "/etc/ca/openid.pem"),
    ("FGBUDGET_DECLARED_DIR", "/etc/declared"),
    (
        "FGBUDGET_DECLARED_AMOUNTS_FILE",
        "/etc/declared-amounts.toml",
    ),
    ("FGBUDGET_DECLARED_PEOPLE_FILE", "/etc/declared-people.toml"),
    ("FGBUDGET_WORKER_ENABLED", "true"),
    ("FGBUDGET_BACKUP_ENABLED", "true"),
    ("FGBUDGET_BANK_SYNC_ENABLED", "true"),
    ("FGBUDGET_BANK_SYNC_KEY_FILE", "/run/CANARY/bank"),
    (
        "FGBUDGET_BANK_SYNC_SIMPLEFIN_SETUP_TOKEN_FILE",
        "/run/CANARY/setup",
    ),
    ("FGBUDGET_CATEGORIZER_ENABLED", "true"),
    (
        "FGBUDGET_CATEGORIZER_BASE_URL",
        "https://llm.example.test/v1",
    ),
    ("FGBUDGET_CATEGORIZER_MODEL", "local-small"),
    ("FGBUDGET_CATEGORIZER_API_KEY_FILE", "/run/CANARY/llm"),
    ("FGBUDGET_MAIL_ENABLED", "true"),
    ("FGBUDGET_MAIL_S3_BUCKET", "mail"),
    ("FGBUDGET_MAIL_S3_REGION", "us-east-1"),
    ("FGBUDGET_MAIL_S3_ACCESS_KEY_ID", "CANARYMAILKEYID"),
    ("FGBUDGET_MAIL_S3_SECRET_KEY_FILE", "/run/CANARY/mail-s3"),
    ("FGBUDGET_MAIL_ALLOWED_SENDERS", "ada@example.test"),
    ("FGBUDGET_MAIL_AI_ENABLED", "true"),
    ("FGBUDGET_MAIL_AI_BASE_URL", "https://llm.example.test/v1"),
    ("FGBUDGET_MAIL_AI_MODEL", "local-small"),
    ("FGBUDGET_MAIL_AI_API_KEY_FILE", "/run/CANARY/mail-llm"),
    ("FGBUDGET_ASSISTANT_ENABLED", "true"),
    ("FGBUDGET_ASSISTANT_BASE_URL", "https://llm.example.test/v1"),
    ("FGBUDGET_ASSISTANT_MODEL", "local-large"),
    (
        "FGBUDGET_ASSISTANT_API_KEY_FILE",
        "/run/CANARY/assistant-llm",
    ),
    ("FGBUDGET_TRACING_ENABLED", "true"),
    (
        "FGBUDGET_TRACING_ENDPOINT",
        "https://otel.example.test/v1/traces",
    ),
    ("FGBUDGET_TRACING_HEADERS_FILE", "/run/CANARY/headers.json"),
    ("FGBUDGET_UI_RUM_ENABLED", "true"),
    ("FGBUDGET_UI_RUM_ORGANIZATION", "example"),
];

fn all_on() -> Vec<(&'static str, &'static str)> {
    let mut env = ALL_ON.to_vec();
    env.push(("FGBUDGET_UI_RUM_CLIENT_TOKEN", "CANARY-public-token"));
    env
}

#[test]
fn report_never_prints_a_secret_or_where_one_lies() {
    let report = report_with(Overrides::default(), &all_on());
    let text = report.to_string();
    assert!(
        !text.contains("CANARY"),
        "a secret reached the report:\n{text}"
    );
    for name in crate::SECRET_VARIABLES
        .iter()
        .filter(|name| !is_retired(name))
    {
        assert_eq!(line(&report, name).0, "<redacted>", "{name}");
    }
    assert_eq!(
        line(&report, "FGBUDGET_MAIL_S3_ACCESS_KEY_ID").0,
        "<redacted>"
    );
    // A path that leads to no secret is told: it is how a wrong mount is found.
    assert_eq!(
        line(&report, "FGBUDGET_OPENID_CA_FILE").0,
        "/etc/ca/openid.pem"
    );
}

#[test]
fn report_covers_every_known_variable_once_every_feature_is_on() {
    let report = report_with(Overrides::default(), &all_on());
    let lines = report.lines();
    for name in crate::known::VARIABLES
        .iter()
        .filter(|name| !is_retired(name))
    {
        let found = lines.iter().find(|line| line.key == *name);
        let found = found.unwrap_or_else(|| panic!("{name} is resolved outside Env"));
        assert!(!found.value.contains("not read"), "{name} was not read");
    }
}

#[test]
fn secrets_list_holds_every_variable_that_reads_as_a_credential_or_a_file() {
    use crate::secrets::{is_credential_name, is_secret_name};
    // Named for a credential without being one, and files that hold no secret.
    let plain = [
        "FGBUDGET_AUTH_TOKEN_EXPIRATION",
        "FGBUDGET_RECEIPTS_S3_ACCESS_KEY_ID",
        "FGBUDGET_ASSISTANT_CA_FILE",
        "FGBUDGET_CATEGORIZER_CA_FILE",
        "FGBUDGET_DECLARED_AMOUNTS_FILE",
        "FGBUDGET_DECLARED_PEOPLE_FILE",
        "FGBUDGET_MAIL_AI_CA_FILE",
        "FGBUDGET_MAIL_BUDGET_FILE",
        "FGBUDGET_MAIL_S3_ACCESS_KEY_ID",
        "FGBUDGET_MAIL_S3_CA_FILE",
        "FGBUDGET_OPENID_CA_FILE",
        "FGBUDGET_RECEIPTS_BUDGET_FILE",
        "FGBUDGET_RECEIPTS_MODEL_CA_FILE",
        "FGBUDGET_RECEIPTS_S3_CA_FILE",
        "FGBUDGET_SIMPLEFIN_CA_FILE",
    ];
    for name in crate::known::VARIABLES {
        let is_suspect = is_credential_name(name) || name.ends_with("_FILE");
        if is_suspect && !plain.contains(name) {
            let is_listed = crate::SECRET_VARIABLES.contains(name);
            assert!(is_listed, "{name}: list it in secrets.rs or as plain here");
        }
    }
    for name in crate::SECRET_VARIABLES {
        assert!(
            crate::known::VARIABLES.contains(name),
            "{name} is no setting"
        );
        assert!(is_secret_name(name) && !plain.contains(name), "{name}");
    }
    assert!(!is_secret_name("FGBUDGET_CATEGORIZER_MAX_TOKENS"));
    assert!(!is_secret_name("FGBUDGET_BACKUP_KEEP"));
}

#[test]
fn debug_of_the_settings_prints_no_secret_only_where_one_lies() {
    let dir = tempfile::tempdir().unwrap();
    let secret = dir.path().join("secret");
    std::fs::write(&secret, "CANARY-secret-value\n").unwrap();
    let path = secret.to_str().unwrap();
    let is_secret_file =
        |name: &str| name.ends_with("_FILE") && crate::SECRET_VARIABLES.contains(&name);
    let env: Vec<(&str, &str)> = all_on()
        .into_iter()
        .filter(|(name, _)| !name.contains("CLIENT_TOKEN") && !name.contains("ACCESS_KEY_ID"))
        .map(|(name, value)| (name, if is_secret_file(name) { path } else { value }))
        .chain([
            ("FGBUDGET_UI_RUM_CLIENT_TOKEN", "public-token"),
            ("FGBUDGET_MAIL_S3_ACCESS_KEY_ID", "key-id"),
        ])
        .collect();
    let config = load_with(Overrides::default(), &env).unwrap();
    let printed = format!("{config:?}");
    assert!(!printed.contains("CANARY"), "{printed}");
    let read = read_secret_file("bank_sync.key_file", &secret).unwrap();
    assert_eq!(format!("{read:?}"), "Secret(..)");
    assert_eq!(read.expose(), "CANARY-secret-value");
}

#[test]
fn locale_defaults_to_an_actual_clients_and_every_value_is_checked() {
    use crate::NumberFormat;
    let locale = load_with(Overrides::default(), &[]).unwrap().locale;
    assert_eq!(locale, crate::Locale::default());
    assert_eq!(
        (locale.currency.as_str(), locale.currency_symbol.as_str()),
        ("USD", "$")
    );
    assert_eq!((locale.decimal_places, locale.first_day_of_week), (2, 0));
    assert_eq!(locale.date_format, "MM/dd/yyyy");
    assert_eq!(locale.number_format, NumberFormat::CommaDot);

    let file = file(
        "[locale]\ncurrency = \"EUR\"\ncurrency_symbol = \"€\"\ndecimal_places = 2\n\
         number_format = \"dot-comma\"\nfirst_day_of_week = 1\ndate_format = \"dd.MM.yyyy\"\n",
    );
    let env = [("FGBUDGET_LOCALE_NUMBER_FORMAT", "space-comma")];
    let locale = load_with(args_for(file.path()), &env).unwrap().locale;
    assert_eq!(
        (locale.currency.as_str(), locale.currency_symbol.as_str()),
        ("EUR", "€")
    );
    assert_eq!(locale.number_format, NumberFormat::SpaceComma);
    assert_eq!(
        (
            locale.number_format.decimal_mark(),
            locale.first_day_of_week
        ),
        (',', 1)
    );
    assert_eq!(locale.date_format, "dd.MM.yyyy");

    for (key, value) in [
        ("FGBUDGET_LOCALE_CURRENCY", "usd"),
        ("FGBUDGET_LOCALE_CURRENCY", "EURO"),
        ("FGBUDGET_LOCALE_CURRENCY_SYMBOL", "123456789"),
        ("FGBUDGET_LOCALE_DECIMAL_PLACES", "5"),
        ("FGBUDGET_LOCALE_NUMBER_FORMAT", "dots"),
        ("FGBUDGET_LOCALE_FIRST_DAY_OF_WEEK", "7"),
        ("FGBUDGET_LOCALE_DATE_FORMAT", "YYYY/MM/DD"),
    ] {
        let error = refusal(&[(key, value)]);
        assert!(
            error.contains(key) && !error.contains(value),
            "{key}: {error}"
        );
    }
}

#[test]
fn a_budgets_preferences_win_over_the_server_locale_where_a_client_would_offer_them() {
    use crate::NumberFormat;
    let server = crate::Locale {
        currency_symbol: "€".to_owned(),
        first_day_of_week: 1,
        ..crate::Locale::default()
    };
    let own = server.with_preferences([
        ("numberFormat", "dot-comma"),
        ("dateFormat", "dd.MM.yyyy"),
        ("firstDayOfWeekIdx", "6"),
        ("hideFraction", "true"),
        ("defaultCurrencyCode", "JPY"),
        ("budgetType", "tracking"),
    ]);
    assert_eq!(own.number_format, NumberFormat::DotComma);
    assert_eq!(own.date_format, "dd.MM.yyyy");
    assert_eq!((own.first_day_of_week, own.hide_fraction), (6, true));
    // The currency is the server's: another one would change what a stored amount means.
    assert_eq!(
        (own.currency.as_str(), own.currency_symbol.as_str()),
        ("USD", "€")
    );
    assert_eq!(own.decimal_places, 2);

    let odd = server.with_preferences([
        ("numberFormat", "dots"),
        ("dateFormat", "YYYY/MM/DD"),
        ("firstDayOfWeekIdx", "7"),
        ("hideFraction", "yes"),
    ]);
    assert_eq!(odd, server);
    assert_eq!(server.with_preferences([]), server);
}

#[test]
fn tunables_default_to_what_was_built_in_and_are_refused_outside_their_range() {
    let config = load_with(Overrides::default(), &[]).unwrap();
    let views = config.views;
    assert_eq!(views, crate::Views::default());
    assert_eq!(
        (
            views.months_ahead,
            views.average_months,
            views.report_max_months
        ),
        (24, 6, 24)
    );
    assert_eq!(
        (
            config.auth.sign_in_max_failures,
            config.auth.sign_in_window_secs
        ),
        (5, 900)
    );
    assert_eq!(config.notices.retention_interval_secs, 3600);
    let bank = &config.bridge.bank_sync;
    assert_eq!((bank.accounts_cache_secs, bank.max_connections), (300, 20));

    let file = file(
        "[views]\nmonths_ahead = 36\naverage_months = 12\nreport_max_months = 60\n\
         [auth]\nsign_in_max_failures = 10\nsign_in_window_secs = 600\n\
         [notices]\nretention_interval_secs = 600\n\
         [bank_sync]\naccounts_cache_secs = 0\nmax_connections = 5\n",
    );
    let config = load_with(args_for(file.path()), &[]).unwrap();
    assert_eq!(config.views.months_ahead, 36);
    assert_eq!(
        (config.views.average_months, config.views.report_max_months),
        (12, 60)
    );
    assert_eq!(
        (
            config.auth.sign_in_max_failures,
            config.auth.sign_in_window_secs
        ),
        (10, 600)
    );
    assert_eq!(config.notices.retention_interval_secs, 600);
    let bank = &config.bridge.bank_sync;
    assert_eq!((bank.accounts_cache_secs, bank.max_connections), (0, 5));

    for (key, value) in [
        ("FGBUDGET_VIEWS_MONTHS_AHEAD", "0"),
        ("FGBUDGET_VIEWS_AVERAGE_MONTHS", "25"),
        ("FGBUDGET_VIEWS_REPORT_MAX_MONTHS", "121"),
        ("FGBUDGET_AUTH_SIGN_IN_MAX_FAILURES", "0"),
        ("FGBUDGET_AUTH_SIGN_IN_WINDOW_SECS", "59"),
        ("FGBUDGET_NOTICES_RETENTION_INTERVAL_SECS", "5"),
        ("FGBUDGET_BANK_SYNC_ACCOUNTS_CACHE_SECS", "3601"),
        ("FGBUDGET_BANK_SYNC_MAX_CONNECTIONS", "101"),
    ] {
        let error = refusal(&[(key, value)]);
        assert!(error.contains(key), "{key}: {error}");
    }
    let model = [
        ("FGBUDGET_CATEGORIZER_ENABLED", "true"),
        (
            "FGBUDGET_CATEGORIZER_BASE_URL",
            "https://llm.example.test/v1",
        ),
        ("FGBUDGET_CATEGORIZER_MODEL", "local-small"),
    ];
    let config = load_with(Overrides::default(), &model).unwrap();
    assert_eq!(config.bridge.categorizer.unwrap().retry_backoff_ms, 500);
    let slow = [
        model[0],
        model[1],
        model[2],
        ("FGBUDGET_CATEGORIZER_RETRY_BACKOFF_MS", "60001"),
    ];
    assert!(refusal(&slow).contains("FGBUDGET_CATEGORIZER_RETRY_BACKOFF_MS"));
}

#[test]
fn api_page_sizes_default_to_50_and_500_and_are_read_and_checked() {
    let defaults = load_with(Overrides::default(), &[]).unwrap();
    assert_eq!(defaults.api, Api::default());
    assert_eq!(
        (defaults.api.default_page_size, defaults.api.max_page_size),
        (50, 500)
    );
    let sized = file("[api]\ndefault_page_size = 25\nmax_page_size = 200\n");
    let config = load_with(args_for(sized.path()), &[]).unwrap();
    assert_eq!(
        (config.api.default_page_size, config.api.max_page_size),
        (25, 200)
    );
    let env = [("FGBUDGET_API_MAX_PAGE_SIZE", "5000")];
    let config = load_with(args_for(sized.path()), &env).unwrap();
    assert_eq!(
        (config.api.default_page_size, config.api.max_page_size),
        (25, 5000)
    );
    // A maximum below the built-in default takes the default down with it.
    let low = load_with(
        Overrides::default(),
        &[("FGBUDGET_API_MAX_PAGE_SIZE", "20")],
    )
    .unwrap();
    assert_eq!((low.api.default_page_size, low.api.max_page_size), (20, 20));
    for env in [
        [("FGBUDGET_API_MAX_PAGE_SIZE", "0")],
        [("FGBUDGET_API_MAX_PAGE_SIZE", "5001")],
        [("FGBUDGET_API_DEFAULT_PAGE_SIZE", "0")],
        [("FGBUDGET_API_DEFAULT_PAGE_SIZE", "501")],
        [("FGBUDGET_API_DEFAULT_PAGE_SIZE", "many")],
    ] {
        let error = load_with(Overrides::default(), &env)
            .unwrap_err()
            .to_string();
        assert!(error.contains(env[0].0), "{error}");
    }
    let unknown = file("[api]\npage_size = 5\n");
    assert!(load_with(args_for(unknown.path()), &[]).is_err());
}

#[test]
fn http_delivery_is_compressed_and_bounded_by_default_and_each_key_is_read() {
    let defaults = load_with(Overrides::default(), &[]).unwrap().http;
    assert_eq!(defaults, crate::Http::default());
    assert!(defaults.compression);
    assert_eq!(defaults.compression_min_bytes, 1024);
    assert_eq!(defaults.request_timeout_secs, 60);
    assert_eq!(defaults.long_request_timeout_secs, 300);
    assert_eq!(defaults.max_json_body_bytes, 1024 * 1024);
    assert_eq!(defaults.max_concurrent_requests, 256);
    assert_eq!(defaults.header_read_timeout_secs, 30);
    assert_eq!(defaults.keep_alive_timeout_secs, 75);
    assert_eq!(defaults.max_connections, 1024);

    let file = file(
        "[http]\ncompression = false\ncompression_min_bytes = 0\nrequest_timeout_secs = 5\n\
         long_request_timeout_secs = 30\nmax_json_body_bytes = 2048\nmax_concurrent_requests = 8\n\
         header_read_timeout_secs = 4\nkeep_alive_timeout_secs = 9\nmax_connections = 16\n",
    );
    let env = [("FGBUDGET_HTTP_REQUEST_TIMEOUT_SECS", "10")];
    let http = load_with(args_for(file.path()), &env).unwrap().http;
    assert!(!http.compression);
    assert_eq!(http.compression_min_bytes, 0);
    assert_eq!(http.request_timeout_secs, 10);
    assert_eq!(http.long_request_timeout_secs, 30);
    assert_eq!(http.max_json_body_bytes, 2048);
    assert_eq!(http.max_concurrent_requests, 8);
    assert_eq!(http.header_read_timeout_secs, 4);
    assert_eq!(http.keep_alive_timeout_secs, 9);
    assert_eq!(http.max_connections, 16);
}

#[test]
fn http_numbers_outside_their_range_are_refused_by_name_only() {
    for (key, value) in [
        ("FGBUDGET_HTTP_COMPRESSION", "sometimes"),
        ("FGBUDGET_HTTP_COMPRESSION_MIN_BYTES", "70000"),
        ("FGBUDGET_HTTP_REQUEST_TIMEOUT_SECS", "0"),
        ("FGBUDGET_HTTP_LONG_REQUEST_TIMEOUT_SECS", "3601"),
        // Below the request timeout's default of 60.
        ("FGBUDGET_HTTP_LONG_REQUEST_TIMEOUT_SECS", "30"),
        ("FGBUDGET_HTTP_MAX_JSON_BODY_BYTES", "100"),
        ("FGBUDGET_HTTP_MAX_CONCURRENT_REQUESTS", "0"),
        ("FGBUDGET_HTTP_HEADER_READ_TIMEOUT_SECS", "0"),
        ("FGBUDGET_HTTP_HEADER_READ_TIMEOUT_SECS", "601"),
        ("FGBUDGET_HTTP_KEEP_ALIVE_TIMEOUT_SECS", "0"),
        ("FGBUDGET_HTTP_MAX_CONNECTIONS", "0"),
        ("FGBUDGET_HTTP_MAX_CONNECTIONS", "65537"),
    ] {
        let error = load_with(Overrides::default(), &[(key, value)])
            .unwrap_err()
            .to_string();
        assert!(error.contains(key), "{key}: {error}");
        assert!(!error.contains("sometimes"), "{key}: {error}");
    }
}

#[test]
fn outbound_connect_timeouts_default_to_ten_seconds_and_are_bounded() {
    let model = [
        ("FGBUDGET_CATEGORIZER_ENABLED", "true"),
        ("FGBUDGET_CATEGORIZER_BASE_URL", "https://llm.example.com/"),
        ("FGBUDGET_CATEGORIZER_MODEL", "small"),
    ];
    let config = load_with(args_for(file(OPENID).path()), &model).unwrap();
    assert_eq!(config.bridge.simplefin.connect_timeout_secs, 10);
    let openid = config.openid.unwrap();
    assert_eq!(
        (openid.connect_timeout_secs, openid.request_timeout_secs),
        (10, 20)
    );
    let categorizer = config.bridge.categorizer.unwrap();
    assert_eq!(categorizer.endpoint.connect_timeout_secs, 10);

    let mut env = model.to_vec();
    env.extend([
        ("FGBUDGET_SIMPLEFIN_CONNECT_TIMEOUT_SECS", "3"),
        ("FGBUDGET_CATEGORIZER_CONNECT_TIMEOUT_SECS", "4"),
        ("FGBUDGET_OPENID_CONNECT_TIMEOUT_SECS", "5"),
        ("FGBUDGET_OPENID_REQUEST_TIMEOUT_SECS", "6"),
    ]);
    let config = load_with(args_for(file(OPENID).path()), &env).unwrap();
    assert_eq!(config.bridge.simplefin.connect_timeout_secs, 3);
    let categorizer = config.bridge.categorizer.unwrap();
    assert_eq!(categorizer.endpoint.connect_timeout_secs, 4);
    let openid = config.openid.unwrap();
    assert_eq!(
        (openid.connect_timeout_secs, openid.request_timeout_secs),
        (5, 6)
    );

    for key in [
        "FGBUDGET_SIMPLEFIN_CONNECT_TIMEOUT_SECS",
        "FGBUDGET_CATEGORIZER_CONNECT_TIMEOUT_SECS",
        "FGBUDGET_OPENID_CONNECT_TIMEOUT_SECS",
        "FGBUDGET_OPENID_REQUEST_TIMEOUT_SECS",
    ] {
        let mut env = model.to_vec();
        env.push((key, "0"));
        let outcome = load_with(args_for(file(OPENID).path()), &env);
        let error = outcome.unwrap_err().to_string();
        assert!(error.contains(key), "{key}: {error}");
    }
}

#[test]
fn the_categorizer_batches_eight_by_default_and_one_asks_about_each_alone() {
    let model = [
        ("FGBUDGET_CATEGORIZER_ENABLED", "true"),
        ("FGBUDGET_CATEGORIZER_BASE_URL", "https://llm.example.com/"),
        ("FGBUDGET_CATEGORIZER_MODEL", "small"),
    ];
    let categorizer = |extra: &[(&'static str, &'static str)]| {
        let mut env = model.to_vec();
        env.extend_from_slice(extra);
        load_with(Overrides::default(), &env).map(|config| config.bridge.categorizer.unwrap())
    };
    let defaults = categorizer(&[]).unwrap();
    assert_eq!((defaults.batch_size, defaults.batch_max_chars), (8, 6000));
    let alone = categorizer(&[
        ("FGBUDGET_CATEGORIZER_BATCH_SIZE", "1"),
        ("FGBUDGET_CATEGORIZER_BATCH_MAX_CHARS", "500"),
    ])
    .unwrap();
    assert_eq!((alone.batch_size, alone.batch_max_chars), (1, 500));
    for (key, value) in [
        ("FGBUDGET_CATEGORIZER_BATCH_SIZE", "0"),
        ("FGBUDGET_CATEGORIZER_BATCH_SIZE", "51"),
        ("FGBUDGET_CATEGORIZER_BATCH_MAX_CHARS", "499"),
        ("FGBUDGET_CATEGORIZER_BATCH_MAX_CHARS", "100001"),
    ] {
        let error = categorizer(&[(key, value)]).unwrap_err().to_string();
        assert!(error.contains(key), "{key}: {error}");
    }
}

#[test]
fn storage_is_durable_and_small_by_default_and_each_key_is_read_and_bounded() {
    let defaults = load_with(Overrides::default(), &[]).unwrap().storage;
    assert_eq!(defaults, crate::Storage::default());
    assert!(defaults.sync_every_commit);
    assert_eq!((defaults.cache_mib, defaults.mmap_mib), (8, 0));
    assert_eq!(defaults.busy_timeout_ms, 5_000);
    assert_eq!((defaults.open_budgets, defaults.idle_close_secs), (16, 900));

    let written = file(
        "[storage]\nsync_every_commit = false\ncache_mib = 64\nmmap_mib = 256\n\
         busy_timeout_ms = 250\nopen_budgets = 2\nidle_close_secs = 0\n",
    );
    let env = [("FGBUDGET_STORAGE_OPEN_BUDGETS", "4")];
    let storage = load_with(args_for(written.path()), &env).unwrap().storage;
    assert!(!storage.sync_every_commit);
    assert_eq!((storage.cache_mib, storage.mmap_mib), (64, 256));
    assert_eq!(storage.busy_timeout_ms, 250);
    assert_eq!((storage.open_budgets, storage.idle_close_secs), (4, 0));

    for (key, value) in [
        ("FGBUDGET_STORAGE_SYNC_EVERY_COMMIT", "sometimes"),
        ("FGBUDGET_STORAGE_CACHE_MIB", "0"),
        ("FGBUDGET_STORAGE_CACHE_MIB", "1025"),
        ("FGBUDGET_STORAGE_MMAP_MIB", "4097"),
        ("FGBUDGET_STORAGE_BUSY_TIMEOUT_MS", "99"),
        ("FGBUDGET_STORAGE_OPEN_BUDGETS", "0"),
        ("FGBUDGET_STORAGE_IDLE_CLOSE_SECS", "86401"),
    ] {
        let error = load_with(Overrides::default(), &[(key, value)])
            .unwrap_err()
            .to_string();
        assert!(error.contains(key), "{key}: {error}");
    }
    let unknown = file("[storage]\njournal = \"wal\"\n");
    assert!(load_with(args_for(unknown.path()), &[]).is_err());
}

#[test]
fn categorizer_timeout_above_the_long_route_deadline_is_refused_naming_both_keys() {
    let on = [
        ("FGBUDGET_CATEGORIZER_ENABLED", "true"),
        ("FGBUDGET_CATEGORIZER_BASE_URL", "https://model.test/v1"),
        ("FGBUDGET_CATEGORIZER_MODEL", "small"),
    ];
    let with = |extra: &[(&'static str, &'static str)]| {
        let env: Vec<(&str, &str)> = on.iter().chain(extra).copied().collect();
        load_with(Overrides::default(), &env)
    };
    // The defaults fit: 120 under 300. So does a model timeout equal to the deadline.
    assert!(with(&[]).is_ok());
    let model = "FGBUDGET_CATEGORIZER_REQUEST_TIMEOUT_SECS";
    let route = "FGBUDGET_HTTP_LONG_REQUEST_TIMEOUT_SECS";
    assert!(with(&[(model, "300")]).is_ok());
    assert!(with(&[(model, "600"), (route, "600")]).is_ok());

    for extra in [vec![(model, "301")], vec![(model, "120"), (route, "100")]] {
        let error = with(&extra).unwrap_err().to_string();
        for name in [
            model,
            route,
            "categorizer.request_timeout_secs",
            "http.long_request_timeout_secs",
        ] {
            assert!(error.contains(name), "{name}: {error}");
        }
    }
    // A categorizer that is off asks nothing, so its timeout is not judged.
    let off = [(model, "600")];
    assert!(load_with(Overrides::default(), &off).is_ok());
}

#[test]
fn simplefin_redirects_default_to_three_hops_with_sibling_hosts_and_both_can_be_set() {
    let simplefin = load_with(Overrides::default(), &[])
        .unwrap()
        .bridge
        .simplefin;
    assert_eq!(
        (simplefin.max_redirects, simplefin.redirect_sibling_hosts),
        (3, true)
    );
    let file = file("[simplefin]\nmax_redirects = 1\nredirect_sibling_hosts = false\n");
    let from_file = load_with(args_for(file.path()), &[])
        .unwrap()
        .bridge
        .simplefin;
    assert_eq!(
        (from_file.max_redirects, from_file.redirect_sibling_hosts),
        (1, false)
    );
    let env = [
        ("FGBUDGET_SIMPLEFIN_MAX_REDIRECTS", "0"),
        ("FGBUDGET_SIMPLEFIN_REDIRECT_SIBLING_HOSTS", "true"),
    ];
    let from_env = load_with(args_for(file.path()), &env)
        .unwrap()
        .bridge
        .simplefin;
    assert_eq!(
        (from_env.max_redirects, from_env.redirect_sibling_hosts),
        (0, true)
    );
    let env = [("FGBUDGET_SIMPLEFIN_MAX_REDIRECTS", "6")];
    assert!(load_with(Overrides::default(), &env).is_err());
}

#[test]
fn feature_proposals_are_off_by_default_and_every_bound_is_checked() {
    let defaults = load_with(Overrides::default(), &[]).unwrap();
    assert_eq!(defaults.proposals, crate::Proposals::default());
    assert!(!defaults.proposals.enabled && !defaults.proposals.api_keys_may_approve);
    assert_eq!(
        (
            defaults.proposals.expire_days,
            defaults.proposals.retention_days,
            defaults.proposals.max_pending,
            defaults.activity_log.retention_days,
        ),
        (14, 90, 200, 400)
    );
    // The numbers alone switch nothing on.
    let tuned = [
        ("FGBUDGET_PROPOSALS_EXPIRE_DAYS", "3"),
        ("FGBUDGET_PROPOSALS_API_KEYS_MAY_APPROVE", "true"),
    ];
    let config = load_with(Overrides::default(), &tuned).unwrap();
    assert!(!config.proposals.enabled && config.proposals.api_keys_may_approve);
    assert_eq!(config.proposals.expire_days, 3);
    let on = [("FGBUDGET_PROPOSALS_ENABLED", "true")];
    assert!(
        load_with(Overrides::default(), &on)
            .unwrap()
            .proposals
            .enabled
    );
    let from_file = file(
        "[proposals]\nenabled = true\nmax_pending = 7\n\n[activity_log]\nretention_days = 30\n",
    );
    let config = load_with(args_for(from_file.path()), &[]).unwrap();
    assert!(config.proposals.enabled);
    assert_eq!(
        (
            config.proposals.max_pending,
            config.activity_log.retention_days
        ),
        (7, 30)
    );
    for (name, value) in [
        ("FGBUDGET_PROPOSALS_EXPIRE_DAYS", "0"),
        ("FGBUDGET_PROPOSALS_EXPIRE_DAYS", "366"),
        ("FGBUDGET_PROPOSALS_RETENTION_DAYS", "0"),
        ("FGBUDGET_PROPOSALS_MAX_PENDING", "5001"),
        ("FGBUDGET_ACTIVITY_LOG_RETENTION_DAYS", "3651"),
    ] {
        let error = refusal(&[(name, value)]);
        assert!(error.starts_with(name), "{error}");
    }
    let unknown = file("[proposals]\nenable = true\n");
    assert!(load_with(args_for(unknown.path()), &[]).is_err());
}

#[test]
fn mail_is_off_by_default_and_its_bucket_and_model_are_checked() {
    let defaults = load_with(Overrides::default(), &[]).unwrap().bridge;
    assert!(!defaults.mail.enabled);
    assert_eq!(defaults.mail.inbound, None);
    assert_eq!(defaults.mail_ai, None);
    assert_eq!(
        (
            defaults.mail.match_window_days,
            defaults.mail.retention_days
        ),
        (7, 90)
    );
    let on = ("FGBUDGET_MAIL_ENABLED", "true");
    let pasted_only = load_with(Overrides::default(), &[on]).unwrap().bridge.mail;
    assert!(pasted_only.enabled && pasted_only.inbound.is_none());
    let bucket = [on, ("FGBUDGET_MAIL_S3_BUCKET", "mail-inbound")];
    let error = load_with(Overrides::default(), &bucket)
        .unwrap_err()
        .to_string();
    assert!(error.contains("mail.s3_bucket needs"), "{error}");
    let whole = [
        on,
        ("FGBUDGET_MAIL_S3_BUCKET", "inbound"),
        ("FGBUDGET_MAIL_S3_REGION", "us-east-1"),
        ("FGBUDGET_MAIL_S3_ACCESS_KEY_ID", "AKIAEXAMPLEEXAMPLE00"),
        ("FGBUDGET_MAIL_S3_SECRET_KEY_FILE", "/run/secrets/s3"),
        ("FGBUDGET_MAIL_ALLOWED_SENDERS", "robin@example.test"),
    ];
    let mail = load_with(Overrides::default(), &whole).unwrap().bridge.mail;
    assert_eq!(
        mail.inbound.map(|inbound| inbound.s3_prefix),
        Some("mail/".to_owned())
    );
    let model = [
        ("FGBUDGET_MAIL_AI_ENABLED", "true"),
        ("FGBUDGET_MAIL_AI_MODEL", "small"),
    ];
    let error = load_with(Overrides::default(), &model)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("mail_ai.enabled needs base_url and model"),
        "{error}"
    );
    let alone = [
        ("FGBUDGET_MAIL_AI_ENABLED", "true"),
        ("FGBUDGET_MAIL_AI_BASE_URL", "https://llm.example.com/"),
        ("FGBUDGET_MAIL_AI_MODEL", "small"),
    ];
    let error = load_with(Overrides::default(), &alone)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("mail_ai.enabled needs mail.enabled"),
        "{error}"
    );
    let mut with_mail = alone.to_vec();
    with_mail.push(on);
    let ai = load_with(Overrides::default(), &with_mail)
        .unwrap()
        .bridge
        .mail_ai
        .unwrap();
    assert!(!ai.thinking);
    assert_eq!((ai.max_tokens, ai.reply_retries), (1024, 2));
}

#[test]
fn reference_data_is_off_by_default_and_its_numbers_are_bounded() {
    let defaults = load_with(Overrides::default(), &[])
        .unwrap()
        .bridge
        .reference;
    assert_eq!(defaults, crate::ReferenceConfig::default());
    assert!(!defaults.enabled);
    assert_eq!(
        (defaults.context_chars, defaults.job_min_confidence),
        (1_500, 60)
    );
    let on = [
        ("FGBUDGET_REFERENCE_ENABLED", "true"),
        ("FGBUDGET_REFERENCE_CONTEXT_CHARS", "0"),
    ];
    let on = load_with(Overrides::default(), &on)
        .unwrap()
        .bridge
        .reference;
    assert!(on.enabled && !on.pdf_enabled && on.context_chars == 0);
    let pdf = load_with(
        Overrides::default(),
        &[("FGBUDGET_REFERENCE_PDF_ENABLED", "true")],
    )
    .unwrap()
    .bridge
    .reference;
    assert!(pdf.pdf_enabled && !pdf.enabled);
    for (key, value) in [
        ("FGBUDGET_REFERENCE_MAX_DOCUMENTS", "0"),
        ("FGBUDGET_REFERENCE_MAX_DOCUMENT_CHARS", "999"),
        ("FGBUDGET_REFERENCE_CONTEXT_CHARS", "8001"),
        ("FGBUDGET_REFERENCE_JOB_MIN_CONFIDENCE", "0"),
        ("FGBUDGET_REFERENCE_JOB_MAX_TRANSACTIONS", "5001"),
    ] {
        let error = load_with(Overrides::default(), &[(key, value)])
            .unwrap_err()
            .to_string();
        assert!(error.contains(key), "{value}: {error}");
    }
}

#[test]
fn the_assistant_is_off_by_default_and_its_turn_fits_the_long_route() {
    assert_eq!(
        load_with(Overrides::default(), &[]).unwrap().assistant,
        None
    );
    let on = [
        ("FGBUDGET_ASSISTANT_ENABLED", "true"),
        ("FGBUDGET_ASSISTANT_BASE_URL", "https://llm.example.com/"),
        ("FGBUDGET_ASSISTANT_MODEL", "local-large"),
    ];
    let error = load_with(Overrides::default(), &on[..2])
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("assistant.enabled needs base_url and model"),
        "{error}"
    );
    let assistant = load_with(Overrides::default(), &on)
        .unwrap()
        .assistant
        .unwrap();
    assert!(!assistant.allow_proposals && !assistant.thinking);
    assert_eq!(
        (
            assistant.turn_timeout_secs,
            assistant.endpoint.request_timeout_secs
        ),
        (240, 120)
    );
    assert_eq!((assistant.max_tool_calls, assistant.max_turns), (8, 40));
    assert_eq!((assistant.retention_days, assistant.daily_turns), (30, 200));
    let mut long = on.to_vec();
    long.push(("FGBUDGET_ASSISTANT_TURN_TIMEOUT_SECS", "400"));
    let error = load_with(Overrides::default(), &long)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("FGBUDGET_HTTP_LONG_REQUEST_TIMEOUT_SECS"),
        "{error}"
    );
    let mut slow = on.to_vec();
    slow.push(("FGBUDGET_ASSISTANT_TURN_TIMEOUT_SECS", "60"));
    let error = load_with(Overrides::default(), &slow)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("above FGBUDGET_ASSISTANT_TURN_TIMEOUT_SECS"),
        "{error}"
    );
    let mut wide = on.to_vec();
    wide.push(("FGBUDGET_ASSISTANT_MAX_TOOL_CALLS", "33"));
    let error = load_with(Overrides::default(), &wide)
        .unwrap_err()
        .to_string();
    assert_eq!(error, "FGBUDGET_ASSISTANT_MAX_TOOL_CALLS must be 1 to 32");
    let mut crowded = on.to_vec();
    crowded.push(("FGBUDGET_ASSISTANT_MAX_INPUT_CHARS", "5000"));
    crowded.push(("FGBUDGET_ASSISTANT_MAX_MESSAGE_CHARS", "3000"));
    let error = load_with(Overrides::default(), &crowded)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("above half of FGBUDGET_ASSISTANT_MAX_INPUT_CHARS"),
        "{error}"
    );
    let plain = [
        ("FGBUDGET_ASSISTANT_BASE_URL", "http://llm.example.com/"),
        on[0],
        on[2],
    ];
    assert!(load_with(Overrides::default(), &plain).is_err());
}

#[test]
fn feature_mcp_is_off_by_default_and_read_only_until_proposals_are_allowed() {
    let defaults = load_with(Overrides::default(), &[]).unwrap();
    assert_eq!(defaults.mcp, crate::Mcp::default());
    assert!(!defaults.mcp.enabled && !defaults.mcp.allow_proposals);
    assert_eq!(defaults.mcp.calls_per_minute, 120);
    let env = [
        ("FGBUDGET_MCP_ENABLED", "true"),
        ("FGBUDGET_MCP_CALLS_PER_MINUTE", "30"),
    ];
    let config = load_with(Overrides::default(), &env).unwrap();
    assert!(config.mcp.enabled && !config.mcp.allow_proposals);
    assert_eq!(config.mcp.calls_per_minute, 30);
    let from_file = file("[mcp]\nenabled = true\nallow_proposals = true\n");
    let config = load_with(args_for(from_file.path()), &[]).unwrap();
    assert!(config.mcp.enabled && config.mcp.allow_proposals);
    for value in ["0", "6001"] {
        let error = refusal(&[("FGBUDGET_MCP_CALLS_PER_MINUTE", value)]);
        assert!(
            error.starts_with("FGBUDGET_MCP_CALLS_PER_MINUTE"),
            "{error}"
        );
    }
    let unknown = file("[mcp]\nallow_proposal = true\n");
    assert!(load_with(args_for(unknown.path()), &[]).is_err());
}

#[test]
fn mail_analysis_is_review_first_and_requires_the_categorizer_for_categories() {
    let base = [
        ("FGBUDGET_MAIL_ENABLED", "true"),
        ("FGBUDGET_MAIL_AI_ENABLED", "true"),
        ("FGBUDGET_MAIL_AI_BASE_URL", "https://llm.example.test"),
        ("FGBUDGET_MAIL_AI_MODEL", "parser"),
    ];
    let config = load_with(Overrides::default(), &base).unwrap();
    let ai = config.bridge.mail_ai.unwrap();
    assert!(!ai.auto_apply && !ai.categorization_enabled);
    let mut enabled = base.to_vec();
    enabled.push(("FGBUDGET_MAIL_AI_CATEGORIZATION_ENABLED", "true"));
    assert!(
        load_with(Overrides::default(), &enabled)
            .unwrap_err()
            .to_string()
            .contains("needs categorizer.enabled")
    );
    enabled.extend([
        ("FGBUDGET_CATEGORIZER_ENABLED", "true"),
        ("FGBUDGET_CATEGORIZER_BASE_URL", "https://llm.example.test"),
        ("FGBUDGET_CATEGORIZER_MODEL", "categories"),
    ]);
    let config = load_with(Overrides::default(), &enabled).unwrap();
    assert_eq!(config.bridge.mail_ai.unwrap().endpoint.model, "parser");
    assert_eq!(
        config.bridge.categorizer.unwrap().endpoint.model,
        "categories"
    );
    let mut auto = base.to_vec();
    auto.push(("FGBUDGET_MAIL_AI_AUTO_APPLY", "true"));
    assert!(
        load_with(Overrides::default(), &auto)
            .unwrap_err()
            .to_string()
            .contains("needs mail_ai.categorization_enabled")
    );
}

#[test]
fn consent_https_clients_cannot_claim_existing_ids_or_ambiguous_callbacks() {
    for entry in [
        "budget-cli=https://client.example/cb",
        "budget-consent=https://client.example/cb",
        "budget-api=https://client.example/cb",
        "extra=http://client.example/cb",
        "extra=https://*.example/cb",
        "extra=https://client;other.example/cb",
        "extra=https://client.example/cb?x",
        "extra=https://user@client.example/cb",
        "extra=https://client.example/cb extra=https://client.example/other",
    ] {
        let mut vars = ALL_ON.to_vec();
        vars.push(("FGBUDGET_MCP_CONSENT_HTTPS_CLIENTS", entry));
        assert!(load_with(Overrides::default(), &vars).is_err(), "{entry}");
    }
}
