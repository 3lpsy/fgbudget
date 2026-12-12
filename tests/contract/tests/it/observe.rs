//! NoticeApi and LogApi: what the server reports of itself, the notices a failure leaves and
//! the recent log, which only an admin may read.

use fgbudget_contract::Household;
use fgbudget_webui_model::{
    BackendError, LogApi, LogFilter, LogLevel, NoticeApi, NoticeSeverity, PageApi, PageRequest,
    SettingsApi,
};

#[tokio::test]
async fn contract_status_says_what_is_switched_on_and_lists_the_jobs() {
    let (_household, client, _budget) = Household::with_budget().await;
    let off = client.status().await.unwrap();
    assert!(!off.worker_enabled && !off.bank_sync_enabled);
    assert!(!off.ai_categorization_enabled && !off.tracing_enabled && !off.rum_enabled);
    assert_eq!(off.ai_model, None);
    assert!(
        off.jobs
            .iter()
            .any(|job| job.name == "bank-sync" && !job.enabled)
    );
    for upkeep in ["record-retention", "backup"] {
        assert!(off.jobs.iter().any(|job| job.name == upkeep), "{upkeep}");
    }

    let (_household, client, _bank, _model) = Household::with_bridge().await;
    let on = client.status().await.unwrap();
    assert!(on.bank_sync_enabled && on.ai_categorization_enabled && !on.worker_enabled);
    assert_eq!(on.ai_model.as_deref(), Some("invented-model"));
    // The deprecated switches repeat the one list `about` carries.
    let features = client.about().await.unwrap().features;
    assert_eq!(
        (features.bank_sync, features.categorizer, features.worker),
        (
            on.bank_sync_enabled,
            on.ai_categorization_enabled,
            on.worker_enabled
        )
    );
    assert_eq!(
        (features.tracing, features.rum),
        (on.tracing_enabled, on.rum_enabled)
    );
    assert!(on.open_budget_capacity >= 1 && on.open_budgets <= on.open_budget_capacity);
}

#[tokio::test]
async fn contract_status_lists_the_jobs_of_the_budget_the_caller_owns() {
    let (_household, client, _bank, _model) = Household::with_bridge().await;
    let status = client.status().await.unwrap();
    let [jobs] = status.budgets.as_slice() else {
        panic!("one budget, got {:?}", status.budgets);
    };
    assert!(!jobs.budget_id.is_empty());
    assert!(!jobs.running);
    let names: Vec<_> = jobs.jobs.iter().map(|job| job.name.as_str()).collect();
    assert!(
        names.contains(&"bank-sync") && names.contains(&"inbox"),
        "{names:?}"
    );
    assert!(jobs.jobs.iter().all(|job| job.last_ok.is_none()));
}

#[tokio::test]
async fn contract_about_carries_the_locale_and_view_bounds() {
    let (_household, client, _budget) = Household::with_budget().await;
    let about = client.about().await.unwrap();
    assert_eq!(about.locale, fgbudget_webui_model::Locale::default());
    assert_eq!(about.views, fgbudget_webui_model::Views::default());
    assert!(!about.features.backups && !about.features.tracing && !about.features.rum);
    // A budget no Actual client has formatted reads as the server says.
    assert_eq!(client.locale().await.unwrap(), about.locale);
}

#[tokio::test]
async fn contract_notices_start_empty_and_unknown_ones_are_not_found() {
    let (_household, client, _budget) = Household::with_budget().await;
    let listed = client.notices(false, 10).await.unwrap();
    assert!(listed.items.is_empty() && !listed.has_more);
    assert_eq!(client.unread_notices().await.unwrap().unread, 0);
    let read = client.mark_notice_read(404).await;
    assert_eq!(read.unwrap_err(), BackendError::NotFound);
    let dismissed = client.dismiss_notice(404).await;
    assert_eq!(dismissed.unwrap_err(), BackendError::NotFound);
}

#[tokio::test]
async fn contract_a_failed_sync_leaves_a_notice_that_is_read_and_then_dismissed() {
    let (household, client, budget) = Household::with_budget().await;
    household.report_failed_sync(&budget.id).await;
    assert_eq!(client.unread_notices().await.unwrap().unread, 1);
    let listed = client.notices(false, 10).await.unwrap();
    let [notice] = listed.items.as_slice() else {
        panic!("one notice, got {listed:?}");
    };
    assert_eq!(
        (notice.source.as_str(), notice.code.as_str()),
        ("bank-sync", "bank-sync-failed")
    );
    assert_eq!(
        (notice.severity, notice.is_read),
        (NoticeSeverity::Error, false)
    );
    assert_eq!(client.notices(true, 10).await.unwrap().items.len(), 1);

    client.mark_notice_read(notice.id).await.unwrap();
    assert_eq!(client.unread_notices().await.unwrap().unread, 0);
    assert!(client.notices(true, 10).await.unwrap().items.is_empty());
    assert!(client.notices(false, 10).await.unwrap().items[0].is_read);

    client.dismiss_notice(notice.id).await.unwrap();
    assert!(client.notices(false, 10).await.unwrap().items.is_empty());
    let again = client.dismiss_notice(notice.id).await;
    assert_eq!(again.unwrap_err(), BackendError::NotFound);
}

#[tokio::test]
async fn contract_a_bank_that_was_not_asked_leaves_a_notice_under_its_own_code() {
    let (household, client, budget) = Household::with_budget().await;
    household.report_request_limit(&budget.id).await;
    let listed = client.notices(false, 10).await.unwrap();
    let [notice] = listed.items.as_slice() else {
        panic!("one notice, got {listed:?}");
    };
    assert_eq!(
        (notice.source.as_str(), notice.code.as_str()),
        ("bank-sync", "bank-request-limit")
    );
    assert_eq!(notice.budget_id.as_deref(), Some(budget.id.as_str()));
}

#[tokio::test]
async fn contract_logs_answer_an_admin_and_refuse_anyone_else() {
    let (household, client, _budget) = Household::with_budget().await;
    let listed = client.logs(LogFilter::default(), 50).await.unwrap();
    assert!(listed.items.len() <= 50);
    let narrowed = LogFilter {
        text: "no line says this".to_owned(),
        ..LogFilter::default()
    };
    assert!(client.logs(narrowed, 50).await.unwrap().items.is_empty());
    let other = household.key("ben", false).await;
    let refused = other.logs(LogFilter::default(), 50).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
}

#[tokio::test]
async fn contract_kept_logs_read_in_either_order_inside_a_range_and_by_text() {
    let household = Household::start_with(|_| "[log]\nstore_enabled = true\n".to_owned()).await;
    let client = household.key("ada", false).await;
    household
        .store_log(1_000, false, "kept before a restart")
        .await;
    household.store_log(2_000, true, "a kept warning").await;
    household
        .store_log(3_000, false, "kept after a restart")
        .await;
    // Nothing feeds the file in a test process, so it holds these three and no line of the server's.
    let said = |items: &[fgbudget_webui_model::LogEntry]| -> Vec<String> {
        items.iter().map(|entry| entry.message.clone()).collect()
    };

    let newest = client.logs(LogFilter::default(), 50).await.unwrap();
    assert_eq!(
        said(&newest.items),
        [
            "kept after a restart",
            "a kept warning",
            "kept before a restart"
        ]
    );
    let oldest = LogFilter {
        oldest_first: true,
        ..LogFilter::default()
    };
    let first = PageRequest::first(2);
    let page = client
        .logs_page(oldest.clone(), first.clone())
        .await
        .unwrap();
    assert_eq!(
        said(&page.items),
        ["kept before a restart", "a kept warning"]
    );
    let rest = first.following(&page).unwrap();
    let last = client.logs_page(oldest, rest).await.unwrap();
    assert_eq!(said(&last.items), ["kept after a restart"]);
    assert_eq!(last.next, None);

    let ranged = LogFilter {
        since_ms: Some(2_000),
        until_ms: Some(3_000),
        ..LogFilter::default()
    };
    assert_eq!(client.logs(ranged, 50).await.unwrap().items.len(), 2);
    let found = LogFilter {
        text: "A RESTART".to_owned(),
        until_ms: Some(1_500),
        ..LogFilter::default()
    };
    let found = client
        .logs_page(found, PageRequest::first(5))
        .await
        .unwrap();
    assert_eq!(said(&found.items), ["kept before a restart"]);
    let loud = LogFilter {
        level: Some(LogLevel::Warn),
        ..LogFilter::default()
    };
    assert_eq!(
        said(&client.logs(loud, 50).await.unwrap().items),
        ["a kept warning"]
    );

    let other = household.key("ben", false).await;
    let refused = other.logs(LogFilter::default(), 50).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
}
