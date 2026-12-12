use chrono::{TimeZone, Utc};
use fgbudget_orm::file;

use super::{ScopeSettings, default_budget};

fn file(id: &str) -> file::Model {
    let at = Utc.timestamp_opt(1_794_000_000, 0).unwrap();
    file::Model {
        id: id.to_owned(),
        group_id: Some(format!("group-{id}")),
        sync_version: Some(2),
        encrypt_meta: None,
        name: "Household".to_owned(),
        owner_id: "owner".to_owned(),
        deleted: false,
        created_at: at,
        updated_at: at,
    }
}

#[test]
fn the_default_is_the_configured_file_or_the_only_one() {
    let (one, two) = (vec![file("a")], vec![file("a"), file("b")]);
    let id = |found: Option<&file::Model>| found.map(|file| file.id.clone());
    assert_eq!(id(default_budget(&one, None)), Some("a".to_owned()));
    assert_eq!(id(default_budget(&two, None)), None);
    assert_eq!(id(default_budget(&two, Some("b"))), Some("b".to_owned()));
    // A configured file the actor may not open falls back to the only one they may.
    assert_eq!(id(default_budget(&one, Some("z"))), Some("a".to_owned()));
    assert_eq!(id(default_budget(&two, Some("z"))), None);
    assert_eq!(id(default_budget(&[], Some("a"))), None);
}

#[test]
fn today_is_the_day_in_the_configured_zone() {
    // 03:30 UTC on the 16th is still the 15th in Chicago.
    let at = Utc.with_ymd_and_hms(2026, 11, 16, 3, 30, 0).unwrap();
    let utc = ScopeSettings::default();
    let chicago = ScopeSettings {
        timezone: chrono_tz::America::Chicago,
        ..ScopeSettings::default()
    };
    assert_eq!(utc.date_of(at).unwrap().to_string(), "2026-11-16");
    assert_eq!(chicago.date_of(at).unwrap().to_string(), "2026-11-15");
    let now = chicago.now_at(at).unwrap();
    assert_eq!(now.millis, 1_794_799_800_000);
    assert_eq!(now.today.to_string(), "2026-11-15");
}
