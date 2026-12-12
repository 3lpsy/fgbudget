use std::collections::BTreeMap;

use super::SavedConfig;
use crate::{Bounds, Kind, Overrides, Source, Unit, load};

fn args(directory: &std::path::Path) -> Overrides {
    Overrides {
        data_dir: Some(directory.to_owned()),
        ..Default::default()
    }
}

fn change(key: &str, value: Option<&str>) -> BTreeMap<String, Option<String>> {
    BTreeMap::from([(key.into(), value.map(str::to_owned))])
}

#[test]
fn saved_settings_survive_restart_with_environment_and_flag_precedence() {
    let directory = tempfile::tempdir().unwrap();
    let (_, service) = SavedConfig::open(args(directory.path()), |_| None).unwrap();
    let answer = service
        .update(0, change("FGBUDGET_INBOX_SURE_CONFIDENCE", Some("86")))
        .unwrap();
    let entry = answer
        .entries
        .iter()
        .find(|entry| entry.key == "FGBUDGET_INBOX_SURE_CONFIDENCE")
        .unwrap();
    assert_eq!(
        (&*entry.active, &*entry.next, entry.pending),
        ("80", "86", true)
    );
    assert_eq!(entry.source, Source::Saved);
    assert!(
        service
            .update(0, change("FGBUDGET_INBOX_SURE_CONFIDENCE", Some("85")))
            .is_err()
    );
    let reloaded = load(args(directory.path()), |_| None).unwrap();
    assert_eq!(reloaded.bridge.inbox.sure_confidence, 86);
    let reloaded = load(args(directory.path()), |key| {
        (key == "FGBUDGET_INBOX_SURE_CONFIDENCE").then(|| "89".into())
    })
    .unwrap();
    assert_eq!(reloaded.bridge.inbox.sure_confidence, 89);
    service
        .update(1, change("FGBUDGET_INBOX_SURE_CONFIDENCE", None))
        .unwrap();
    assert_eq!(
        load(args(directory.path()), |_| None)
            .unwrap()
            .bridge
            .inbox
            .sure_confidence,
        80
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(directory.path().join("settings.toml"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
}

#[test]
fn invalid_overridden_settings_are_rejected_without_changing_disk() {
    let directory = tempfile::tempdir().unwrap();
    let (_, service) = SavedConfig::open(args(directory.path()), |key| {
        (key == "FGBUDGET_INBOX_SURE_CONFIDENCE").then(|| "90".into())
    })
    .unwrap();
    assert!(
        service
            .update(0, change("FGBUDGET_INBOX_SURE_CONFIDENCE", Some("300")))
            .is_err()
    );
    assert!(!directory.path().join("settings.toml").exists());
    let snapshot = service
        .update(0, change("FGBUDGET_INBOX_SURE_CONFIDENCE", Some("82")))
        .unwrap();
    let entry = snapshot
        .entries
        .iter()
        .find(|entry| entry.key == "FGBUDGET_INBOX_SURE_CONFIDENCE")
        .unwrap();
    assert_eq!(
        (&*entry.next, entry.source, entry.pending),
        ("90", Source::Env, false)
    );
    assert_eq!(entry.saved.as_deref(), Some("82"));
    assert!(
        service
            .update(1, change("FGBUDGET_CONFIG", Some("other.toml")))
            .is_err()
    );
}

#[test]
fn bank_sync_pending_is_a_settings_row_that_is_on_until_saved_off() {
    let key = "FGBUDGET_BANK_SYNC_INCLUDE_PENDING";
    let directory = tempfile::tempdir().unwrap();
    let (config, service) = SavedConfig::open(args(directory.path()), |_| None).unwrap();
    assert!(config.bridge.bank_sync.include_pending);
    let shown = service.snapshot().unwrap();
    let row = shown.entries.iter().find(|entry| entry.key == key).unwrap();
    assert_eq!(
        (&*row.active, row.editable, row.pending),
        ("true", true, false)
    );

    let saved = service.update(0, change(key, Some("false"))).unwrap();
    let row = saved.entries.iter().find(|entry| entry.key == key).unwrap();
    assert_eq!(
        (&*row.next, row.pending, row.source),
        ("false", true, Source::Saved)
    );
    let restarted = load(args(directory.path()), |_| None).unwrap();
    assert!(!restarted.bridge.bank_sync.include_pending);
    // The environment still decides over what the page saved.
    let pinned = load(args(directory.path()), |name| {
        (name == key).then(|| "true".into())
    });
    assert!(pinned.unwrap().bridge.bank_sync.include_pending);
}

#[test]
fn credential_values_are_never_in_a_snapshot() {
    let directory = tempfile::tempdir().unwrap();
    let (_, service) = SavedConfig::open(args(directory.path()), |_| None).unwrap();
    let snapshot = service
        .update(
            0,
            change(
                "FGBUDGET_MAIL_AI_API_KEY_FILE",
                Some("/private/sensitive-token"),
            ),
        )
        .unwrap();
    let entry = snapshot
        .entries
        .iter()
        .find(|entry| entry.key == "FGBUDGET_MAIL_AI_API_KEY_FILE")
        .unwrap();
    assert!(entry.secret);
    assert_eq!(entry.saved.as_deref(), Some("set"));
    assert!(!format!("{snapshot:?}").contains("sensitive-token"));
}

#[test]
fn removing_a_credential_override_marks_the_file_fallback_pending() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("config.toml");
    std::fs::write(&file, "[mail_ai]\napi_key_file = '/private/base-key'\n").unwrap();
    let mut flags = args(directory.path());
    flags.config = Some(file);
    let (_, service) = SavedConfig::open(flags.clone(), |_| None).unwrap();
    service
        .update(
            0,
            change(
                "FGBUDGET_MAIL_AI_API_KEY_FILE",
                Some("/private/override-key"),
            ),
        )
        .unwrap();
    let (_, service) = SavedConfig::open(flags, |_| None).unwrap();
    let snapshot = service
        .update(1, change("FGBUDGET_MAIL_AI_API_KEY_FILE", None))
        .unwrap();
    let entry = snapshot
        .entries
        .iter()
        .find(|entry| entry.key == "FGBUDGET_MAIL_AI_API_KEY_FILE")
        .unwrap();
    assert_eq!(entry.active, "set");
    assert_eq!(entry.next, "set");
    assert_eq!(entry.source, Source::File);
    assert!(entry.pending);
}

#[test]
fn every_credential_setting_is_masked_in_active_next_and_saved_values() {
    for key in crate::known::VARIABLES
        .iter()
        .filter(|key| crate::secrets::is_secret_name(key))
    {
        if !super::view::is_editable(key) {
            continue;
        }
        let value = "private-credential-or-file-path".to_owned();
        for source in [
            crate::Source::Env,
            crate::Source::File,
            crate::Source::Saved,
        ] {
            let mut report = crate::Report::default();
            report.record(key, Some(&value), source);
            let saved = BTreeMap::from([((*key).to_owned(), value.clone())]);
            let snapshot = super::view::snapshot(1, &saved, &report, &report);
            let entry = snapshot
                .entries
                .iter()
                .find(|entry| entry.key == *key)
                .unwrap();
            assert_eq!(entry.active, "set", "{key}");
            assert_eq!(entry.next, "set", "{key}");
            assert_eq!(entry.saved.as_deref(), Some("set"), "{key}");
            assert!(!format!("{snapshot:?}").contains(&value), "{key}");
        }
    }
}

#[test]
fn command_line_flags_remain_above_saved_and_environment_values() {
    let directory = tempfile::tempdir().unwrap();
    let mut flags = args(directory.path());
    flags.listen = Some("127.0.0.1:1234".parse().unwrap());
    let (_, service) = SavedConfig::open(flags.clone(), |_| None).unwrap();
    assert!(
        service
            .update(0, change("FGBUDGET_LISTEN", Some("invalid")))
            .is_err()
    );
    service
        .update(0, change("FGBUDGET_LISTEN", Some("127.0.0.1:2345")))
        .unwrap();
    let config = load(flags, |key| {
        (key == "FGBUDGET_LISTEN").then(|| "127.0.0.1:3456".into())
    })
    .unwrap();
    assert_eq!(config.listen.port(), 1234);
}

#[test]
fn inactive_file_settings_are_reported_and_development_mode_stays_loopback_only() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("config.toml");
    let model = "model".repeat(120);
    std::fs::write(
        &file,
        format!("[mail_ai]\nenabled = false\nmodel = {model:?}\n"),
    )
    .unwrap();
    let mut flags = args(directory.path());
    flags.config = Some(file);
    let (_, service) = SavedConfig::open(flags, |_| None).unwrap();
    let entry = service
        .snapshot()
        .unwrap()
        .entries
        .into_iter()
        .find(|entry| entry.key == "FGBUDGET_MAIL_AI_MODEL")
        .unwrap();
    assert_eq!(entry.active, model);
    assert_eq!(entry.next, model);
    assert!(!entry.pending);
    assert_eq!(entry.source, Source::File);
    let updated = format!("{model}-updated");
    let snapshot = service
        .update(0, change("FGBUDGET_MAIL_AI_MODEL", Some(&updated)))
        .unwrap();
    let entry = snapshot
        .entries
        .iter()
        .find(|entry| entry.key == "FGBUDGET_MAIL_AI_MODEL")
        .unwrap();
    assert_eq!(entry.next, updated);
    assert!(entry.pending);
    let changes = BTreeMap::from([
        ("FGBUDGET_LISTEN".into(), Some("0.0.0.0:5006".into())),
        ("dev_mode".into(), Some("true".into())),
    ]);
    assert!(service.update(1, changes).is_err());
    service.update(1, change("dev_mode", Some("true"))).unwrap();
}

#[test]
fn settings_carry_the_kind_range_and_unit_they_are_parsed_with() {
    let directory = tempfile::tempdir().unwrap();
    let (_, service) = SavedConfig::open(args(directory.path()), |_| None).unwrap();
    let snapshot = service.snapshot().unwrap();
    let entry = |key: &str| {
        snapshot
            .entries
            .iter()
            .find(|entry| entry.key == key)
            .unwrap()
    };
    let days = entry("FGBUDGET_RECURRING_HISTORY_DAYS");
    assert_eq!((days.kind, days.unit), (Kind::Integer, Some(Unit::Days)));
    assert_eq!(
        days.bounds,
        Some(Bounds {
            low: "90".into(),
            high: "3650".into()
        })
    );
    let switch = entry("FGBUDGET_RECURRING_ENABLED");
    assert_eq!((switch.kind, switch.unit), (Kind::Switch, None));
    assert_eq!(entry("FGBUDGET_LISTEN").kind, Kind::Text);
    assert!(switch.editable && !entry("FGBUDGET_CONFIG").editable);
}

#[test]
fn a_refused_value_names_its_setting() {
    let directory = tempfile::tempdir().unwrap();
    let (_, service) = SavedConfig::open(args(directory.path()), |_| None).unwrap();
    let changes = BTreeMap::from([
        (
            "FGBUDGET_RECURRING_HISTORY_DAYS".to_owned(),
            Some("365".to_owned()),
        ),
        (
            "FGBUDGET_INBOX_AUTO_CONFIDENCE".to_owned(),
            Some("120".to_owned()),
        ),
    ]);
    let out_of_range = service.update(0, changes).unwrap_err();
    assert_eq!(out_of_range.key(), Some("FGBUDGET_INBOX_AUTO_CONFIDENCE"));
    let unparsable = service
        .update(0, change("FGBUDGET_RECURRING_ENABLED", Some("maybe")))
        .unwrap_err();
    assert_eq!(unparsable.key(), Some("FGBUDGET_RECURRING_ENABLED"));
    assert!(!directory.path().join("settings.toml").exists());
}
