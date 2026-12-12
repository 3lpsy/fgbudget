use crate::support::{TestApp, api::household};
use axum::http::{Method, StatusCode};
use chrono::Duration;
use fgbudget_handlers::{ProposalSettings, RecurringSettings};
use serde_json::json;

#[tokio::test]
async fn engine_settings_require_authentication_and_report_effective_values() {
    let mut app = TestApp::new().await;
    app.set_proposals(ProposalSettings {
        enabled: true,
        expire_after: Duration::days(6),
        retention: Duration::days(24),
        max_pending: 37,
        api_keys_may_approve: true,
    });
    app.set_recurring(RecurringSettings {
        enabled: true,
        history_days: 360,
        min_occurrences: 4,
        date_drift_days: 2,
        amount_tolerance_percent: 8,
        missed_grace_days: 3,
        max_suggestions: 40,
    });
    for path in ["/proposal-settings", "/recurring-settings"] {
        assert_eq!(
            app.api(Method::GET, path, None, None).await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    let token = household(&app).await;
    let reader = app.key(&token, true).await;
    assert_eq!(
        app.api_get("/proposal-settings", &reader).await,
        json!({
            "enabled": true, "expire_days": 6, "retention_days": 24, "max_pending": 37,
            "api_keys_may_approve": true,
        })
    );
    assert_eq!(
        app.api_get("/recurring-settings", &reader).await,
        json!({
            "enabled": true, "history_days": 360, "min_occurrences": 4, "date_drift_days": 2,
            "amount_tolerance_percent": 8, "missed_grace_days": 3, "max_suggestions": 40,
        })
    );
}
