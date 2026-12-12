//! Verifies every named fixture scenario constructs deterministically with its intended state.
use crate::{FixtureBackend, SCENARIOS};
use fgbudget_webui_model::{
    AccountApi, ActivityFilter, AssistantApi, BackendError, Date, LogFilter, MonthApi, NoticeApi,
    PageApi, PageRequest, SessionApi, SettingsApi,
};

use super::{november, now};

#[test]
fn every_named_scenario_builds_with_fixed_clock() {
    let expected = Date::clamped(2026, 11, 16);
    for &name in SCENARIOS {
        let backend = FixtureBackend::named(name);
        assert_eq!(backend.clock().today, expected, "scenario {name}");
    }
}

#[test]
fn gate_and_error_scenarios_return_expected_errors() {
    assert_eq!(
        now(FixtureBackend::named("signed-out").session()),
        Err(BackendError::Unauthenticated)
    );
    assert!(matches!(
        now(FixtureBackend::named("unreachable").session()),
        Err(BackendError::Unavailable(_))
    ));

    let error_backend = FixtureBackend::named("error");
    assert!(now(error_backend.session()).is_ok());
    assert!(now(error_backend.locale()).is_ok());
    assert!(matches!(
        now(error_backend.budget_month(november())),
        Err(BackendError::Unavailable(_))
    ));
    assert!(matches!(
        now(error_backend.accounts()),
        Err(BackendError::Unavailable(_))
    ));
    assert!(matches!(
        now(error_backend.notices(false, 10)),
        Err(BackendError::Unavailable(_))
    ));
    assert!(matches!(
        now(error_backend.logs_page(LogFilter::default(), PageRequest::first(10))),
        Err(BackendError::Unavailable(_))
    ));
    assert!(matches!(
        now(error_backend.activity_page(ActivityFilter::default(), PageRequest::first(10))),
        Err(BackendError::Unavailable(_))
    ));
    assert!(matches!(
        now(error_backend.assistant()),
        Err(BackendError::Unavailable(_))
    ));
    assert!(matches!(
        now(error_backend.api_keys()),
        Err(BackendError::Unavailable(_))
    ));
}

#[test]
fn role_feature_and_budget_scenarios_expose_distinct_states() {
    let newcomer = now(FixtureBackend::named("newcomer").session()).unwrap();
    assert!(newcomer.budget.is_none());
    assert!(newcomer.can_write);

    let newcomer_reader = now(FixtureBackend::named("newcomer-reader").session()).unwrap();
    assert!(newcomer_reader.budget.is_none());
    assert!(!newcomer_reader.can_write);

    let empty = FixtureBackend::named("empty");
    assert!(now(empty.accounts()).unwrap().is_empty());
    assert!(
        now(empty.budget_month(november()))
            .unwrap()
            .groups
            .is_empty()
    );
    assert!(now(empty.notices(false, 10)).unwrap().items.is_empty());
    assert!(now(empty.api_keys()).unwrap().is_empty());
    assert!(
        now(empty.logs_page(LogFilter::default(), PageRequest::first(10)))
            .unwrap()
            .items
            .is_empty()
    );
    assert!(
        now(empty.activity_page(ActivityFilter::default(), PageRequest::first(10)))
            .unwrap()
            .items
            .is_empty()
    );
    assert!(
        now(empty.conversations_page(PageRequest::first(10)))
            .unwrap()
            .items
            .is_empty()
    );

    let spent = FixtureBackend::named("bridge-spent");
    assert!(now(spent.bank_accounts("conn-meridian")).unwrap().waiting);

    let reader = now(FixtureBackend::named("reader").session()).unwrap();
    assert!(!reader.can_write);

    let member = now(FixtureBackend::named("member").session()).unwrap();
    assert!(!member.is_admin());
    assert!(!member.is_manager());

    let basic = now(FixtureBackend::named("basic").about()).unwrap();
    assert!(!basic.features.bank_sync);
    assert!(!basic.features.recurring);
    assert!(!basic.features.mail);
    assert!(!basic.features.reference);

    let abroad = now(FixtureBackend::named("abroad").locale()).unwrap();
    assert_eq!(abroad.number_format, "dot-comma");
    assert_eq!(abroad.date_format, "dd.MM.yyyy");

    for name in ["default", "payments", "large", "failing"] {
        let backend = FixtureBackend::named(name);
        assert!(
            !now(backend.accounts()).unwrap().is_empty(),
            "scenario {name} should have accounts"
        );
        assert!(
            !now(backend.budget_month(november()))
                .unwrap()
                .groups
                .is_empty(),
            "scenario {name} should have budget groups"
        );
    }
}
