//! The optional features on a server that has none switched on, which is the default: what
//! reads answers calmly with `enabled` false, and what acts is refused as switched off.
use fgbudget_contract::Household;
use fgbudget_webui_model::{
    AccountApi, BackendError, BankLinkInput, BankRangeExportInput, BankRangeInput, BankTokenInput,
    Features, InboxApi, InboxCounts, Resolution, SettingsApi,
};

const OFF: BackendError = BackendError::FeatureDisabled;

fn token() -> BankTokenInput {
    BankTokenInput {
        setup_token: "invented-setup-token".to_owned(),
    }
}

#[tokio::test]
async fn contract_off_about_names_no_feature() {
    let household = Household::start().await;
    let about = household.anonymous().about().await.unwrap();
    assert_eq!(about.features, Features::default());
}

#[tokio::test]
async fn contract_off_bank_connections_reads_empty_and_disabled() {
    let (_household, client, _budget) = Household::with_budget().await;
    let listed = client.bank_connections().await.unwrap();
    assert!(!listed.enabled);
    assert!(listed.connections.is_empty());
}

#[tokio::test]
async fn contract_off_connect_reconnect_and_disconnect_bank_are_refused() {
    let (_household, client, _budget) = Household::with_budget().await;
    assert_eq!(client.connect_bank(token()).await.unwrap_err(), OFF);
    let again = client.reconnect_bank("connection-1", token()).await;
    assert_eq!(again.unwrap_err(), OFF);
    let gone = client.disconnect_bank("connection-1").await;
    assert_eq!(gone.unwrap_err(), OFF);
}

#[tokio::test]
async fn contract_off_bank_accounts_reads_empty_and_links_are_refused() {
    let (_household, client, _budget) = Household::with_budget().await;
    let offered = client.bank_accounts("connection-1").await.unwrap();
    assert!(!offered.enabled);
    assert!(offered.accounts.is_empty());
    let link = BankLinkInput {
        account_id: "account-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        sync_start: None,
    };
    let linked = client.link_bank_account("connection-1", "ACT-1", link);
    assert_eq!(linked.await.unwrap_err(), OFF);
    let unlinked = client.unlink_bank_account("connection-1", "ACT-1").await;
    assert_eq!(unlinked.unwrap_err(), OFF);
}

#[tokio::test]
async fn contract_off_sync_bank_is_refused() {
    let (_household, client, _budget) = Household::with_budget().await;
    assert_eq!(client.sync_bank().await.unwrap_err(), OFF);
}

#[tokio::test]
async fn contract_off_a_range_is_neither_synced_nor_exported() {
    let (_household, client, _budget) = Household::with_budget().await;
    let (from, to) = ("2026-03-05".parse().unwrap(), "2026-03-07".parse().unwrap());
    let range = BankRangeInput {
        from,
        to,
        account_ids: None,
    };
    let synced = client.sync_bank_range("connection-1", range).await;
    assert_eq!(synced.unwrap_err(), OFF);
    let range = BankRangeExportInput {
        from,
        to,
        account_ids: None,
        include_pending: None,
    };
    let export = client.export_bank_range("connection-1", range).await;
    assert_eq!(export.unwrap_err(), OFF);
}

#[tokio::test]
async fn contract_off_inbox_reads_empty_and_disabled() {
    let (_household, client, _budget) = Household::with_budget().await;
    let inbox = client.inbox().await.unwrap();
    assert!(!inbox.enabled);
    assert!(inbox.items.is_empty());
    assert_eq!(inbox.counts, InboxCounts::default());
    assert_eq!(client.inbox_counts().await.unwrap(), InboxCounts::default());
}

#[tokio::test]
async fn contract_off_inbox_answers_find_no_item() {
    let (_household, client, _budget) = Household::with_budget().await;
    let answered = client.resolve_inbox("inbox-1", Resolution::KeepBoth).await;
    assert_eq!(answered.unwrap_err(), BackendError::NotFound);
    let accepted = client.accept_suggestions(vec!["inbox-1".to_owned()]).await;
    assert_eq!(accepted.unwrap().accepted, 0);
}

#[tokio::test]
async fn contract_off_categorizer_reads_disabled() {
    let (_household, client, _budget) = Household::with_budget().await;
    let categorizer = client.categorizer().await.unwrap();
    assert!(!categorizer.enabled);
    assert_eq!(categorizer.model, None);
}
