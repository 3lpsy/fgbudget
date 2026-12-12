use fgbudget_webui_model::{ServerSettingData, SettingKind, SettingSource, SettingUnit};

use super::Group;
use super::words::{
    Changes, active_words, field_start, field_value, is_problem_seen, label, pending_words,
    problem, saved_words, source_mark, stage,
};

fn days(value: &str) -> ServerSettingData {
    ServerSettingData {
        key: "FGBUDGET_RECURRING_HISTORY_DAYS".into(),
        kind: SettingKind::Integer,
        min: Some("90".into()),
        max: Some("3650".into()),
        unit: Some(SettingUnit::Days),
        editable: true,
        active: Some(value.into()),
        next: Some(value.into()),
        ..Default::default()
    }
}

#[test]
fn every_setting_has_one_section_and_a_label_that_does_not_repeat_it() {
    let section = |key| Group::of(key).0;
    assert_eq!(section("FGBUDGET_MAIL_AI_MODEL"), Group::MailAnalysis);
    assert_eq!(section("FGBUDGET_MAIL_S3_BUCKET"), Group::Mail);
    assert_eq!(section("FGBUDGET_SIMPLEFIN_MAX_REDIRECTS"), Group::Banks);
    assert_eq!(section("FGBUDGET_LISTEN"), Group::General);
    assert_eq!(section("dev_mode"), Group::General);
    assert_eq!(label("FGBUDGET_RECURRING_HISTORY_DAYS"), "History days");
    assert_eq!(label("FGBUDGET_MAIL_S3_BUCKET"), "S3 bucket");
    // Two starts share the Mail section, so the second keeps its own in the label.
    assert_eq!(label("FGBUDGET_RECEIPTS_S3_BUCKET"), "Receipts S3 bucket");
    assert_eq!(label("FGBUDGET_OPENID_CA_FILE"), "OpenID CA file");
}

#[test]
fn a_row_shows_its_value_with_its_unit_and_what_waits_for_a_restart() {
    let mut entry = days("800");
    assert_eq!(active_words(&entry), "800 days");
    assert_eq!(pending_words(&entry), None);
    entry.next = Some("365".into());
    entry.pending = true;
    assert_eq!(
        pending_words(&entry).as_deref(),
        Some("365 days after restart")
    );
    let percent = ServerSettingData {
        unit: Some(SettingUnit::Percent),
        ..days("80")
    };
    assert_eq!(active_words(&percent), "80%");
    let switch = ServerSettingData {
        kind: SettingKind::Switch,
        active: Some("false".into()),
        ..Default::default()
    };
    assert_eq!(active_words(&switch), "Off");
    let secret = ServerSettingData {
        secret: true,
        active_set: Some(true),
        ..Default::default()
    };
    assert_eq!(active_words(&secret), "Set");
    assert_eq!(field_start(&secret), "");
}

#[test]
fn a_setting_the_environment_or_a_flag_decides_is_marked_and_locked() {
    let by = |source| ServerSettingData {
        source,
        ..days("800")
    };
    assert!(!by(SettingSource::Default).is_locked());
    assert!(!by(SettingSource::Saved).is_locked());
    assert_eq!(source_mark(&by(SettingSource::Saved)), None);
    for (source, mark) in [(SettingSource::Env, "Env"), (SettingSource::Flag, "Flag")] {
        assert!(by(source).is_locked());
        assert_eq!(source_mark(&by(source)), Some(mark));
    }
    let bootstrap = ServerSettingData {
        editable: false,
        ..days("800")
    };
    assert!(bootstrap.is_locked());
}

#[test]
fn a_number_outside_its_range_is_caught_before_it_is_sent() {
    let entry = days("800");
    assert_eq!(problem(&entry, "365"), None);
    assert_eq!(problem(&entry, "30").as_deref(), Some("Enter 90 to 3650"));
    assert_eq!(
        problem(&entry, "a year").as_deref(),
        Some("Enter a whole number")
    );
    let mut changes = Changes::new();
    stage(&mut changes, &entry, "30".into());
    assert!(is_problem_seen(&changes, std::slice::from_ref(&entry)));
}

#[test]
fn typing_stages_a_change_and_an_emptied_field_drops_the_saved_value() {
    let entry = days("800");
    let mut changes = Changes::new();
    stage(&mut changes, &entry, "365".into());
    assert_eq!(field_value(&changes, &entry), "365");
    assert_eq!(changes.get(&entry.key), Some(&Some("365".to_owned())));
    stage(&mut changes, &entry, " ".into());
    assert_eq!(changes.get(&entry.key), Some(&None));
    stage(&mut changes, &entry, "800".into());
    assert!(changes.is_empty());
}

#[test]
fn a_save_says_once_whether_a_restart_is_needed() {
    let mut entries = vec![days("800"), days("800")];
    assert_eq!(saved_words(&entries), "Saved.");
    entries[0].pending = true;
    entries[1].pending = true;
    assert_eq!(saved_words(&entries), "Saved. Restart the server to apply.");
}
