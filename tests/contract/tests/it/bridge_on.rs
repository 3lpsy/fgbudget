//! Bank connections and the inbox with the features switched on, against a loopback bank and
//! model: connect, link, sync, answer what the sync brought, and take the bank away again.

use std::time::Duration;

use crate::common::{account, category_id, days_ago, ledger};
use fgbudget_bridge_fixtures::{FakeModel, bank_account, bank_account_at, bank_transaction};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    AccountApi, BackendError, BankConnection, BankLinkInput, BankRangeExportInput, BankRangeInput,
    BankTokenInput, Confidence, InboxApi, InboxCounts, InboxKind, Resolution, RuleApi, SettingsApi,
    SyncRequestState, SyncState,
};
use serde_json::json;

fn token(setup_token: String) -> BankTokenInput {
    BankTokenInput { setup_token }
}

/// A week back fits one request to the bank; the default 90 days would take two.
fn link(client: &Client, account_id: &str) -> BankLinkInput {
    BankLinkInput {
        account_id: account_id.to_owned(),
        external_name: "Everyday Checking".to_owned(),
        sync_start: Some(days_ago(client, 7)),
    }
}

fn says(model: &FakeModel, category: &str, confidence: u8) {
    let reply = json!({"category": category, "confidence": confidence, "reason": "Looks like it"});
    model.reply("category_choice", reply);
}

/// Asks for the counts until `total` items wait: a requested sync runs on in the background.
async fn waiting(client: &Client, total: u32) -> InboxCounts {
    for _ in 0..200 {
        let counts = client.inbox_counts().await.unwrap();
        if counts.total == total {
            return counts;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the inbox never held {total} items");
}

/// Asks for the connections until the first one has synced: a requested sync runs on in the
/// background.
async fn synced(client: &Client) -> BankConnection {
    for _ in 0..200 {
        let mut connections = client.bank_connections().await.unwrap().connections;
        let is_done = |c: &BankConnection| c.last_sync_at.is_some() && c.state == SyncState::Ok;
        if connections.first().is_some_and(is_done) {
            return connections.remove(0);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the bank never synced");
}

#[tokio::test]
async fn contract_on_about_names_what_is_switched_on() {
    let (household, client, _bank, _model) = Household::with_bridge().await;
    let features = household.anonymous().about().await.unwrap().features;
    assert!(features.bank_sync && features.categorizer);
    assert!(!features.worker && !features.mail && !features.auto_apply);
    let categorizer = client.categorizer().await.unwrap();
    assert!(categorizer.enabled);
    assert_eq!(categorizer.model.as_deref(), Some("invented-model"));
    assert!(client.inbox().await.unwrap().enabled);
}

#[tokio::test]
async fn contract_on_a_bank_is_connected_linked_and_synced_into_the_ledger_and_the_inbox() {
    let (_household, client, bank, model) = Household::with_bridge().await;
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    says(&model, &food, 40);

    let made = client.connect_bank(token(bank.token())).await.unwrap();
    assert_eq!((made.state, made.account_ids.len()), (SyncState::Ok, 0));
    let listed = client.bank_connections().await.unwrap();
    assert!(listed.enabled);
    assert_eq!(listed.connections, vec![made.clone()]);

    let day = days_ago(&client, 1).to_string();
    let purchase = bank_transaction("T-1", &day, "-12.34", "Pelican Grocery");
    let offered = bank_account("ACT-1", "Everyday Checking", "88.00", vec![purchase]);
    bank.set_accounts(vec![offered]);
    let offered = client.bank_accounts(&made.id).await.unwrap();
    assert!(offered.enabled && !offered.waiting && offered.retry_after_secs.is_none());
    let [one] = offered.accounts.as_slice() else {
        panic!("one account offered, got {offered:?}");
    };
    assert_eq!(
        (one.external_id.as_str(), one.balance),
        ("ACT-1", Some(8800))
    );
    assert_eq!((&one.account_id, one.sync_start), (&None, None));

    let linked = client.link_bank_account(&made.id, "ACT-1", link(&client, &checking.id));
    linked.await.unwrap();
    let offered = client.bank_accounts(&made.id).await.unwrap();
    assert_eq!(offered.accounts[0].account_id.as_ref(), Some(&checking.id));
    assert_eq!(offered.accounts[0].sync_start, Some(days_ago(&client, 7)));
    let accounts = client.accounts().await.unwrap();
    assert_eq!(accounts[0].sync.connection_id.as_ref(), Some(&made.id));

    let asked = client.sync_bank().await.unwrap();
    assert_eq!(
        (asked.state, asked.retry_after_secs),
        (SyncRequestState::Started, None)
    );
    let counts = waiting(&client, 1).await;
    assert_eq!(
        (counts.categorize, counts.receipts, counts.duplicates),
        (1, 0, 0)
    );
    // Under the purchase, the starting balance that brings Checking to the bank's 88.00.
    let [imported, starting] = ledger(&client).await.try_into().unwrap();
    assert_eq!(
        (starting.amount, starting.payee_name.as_str()),
        (10_034, "Starting Balance")
    );
    let synced = client.accounts().await.unwrap().remove(0);
    assert_eq!(
        (synced.cleared_balance, synced.sync.bank_balance),
        (8800, Some(8800))
    );
    assert_eq!(synced.sync.difference, Some(0));
    assert_eq!(
        (imported.amount, imported.payee_name.as_str()),
        (-1234, "Pelican Grocery")
    );
    assert!(imported.imported && imported.cleared && !imported.pending);

    // The model was unsure, so the suggestion is offered and a batch accept leaves it alone.
    let inbox = client.inbox().await.unwrap();
    let [item] = inbox.items.as_slice() else {
        panic!("one item, got {inbox:?}");
    };
    assert_eq!(item.transaction.id, imported.id);
    let InboxKind::Categorize {
        suggestion: Some(suggestion),
    } = &item.kind
    else {
        panic!("a suggestion, got {item:?}");
    };
    assert_eq!(
        (&suggestion.category_id, suggestion.confidence),
        (&food, Confidence::Low)
    );
    let rescanned = client.rescan_inbox(vec![item.id.clone()]).await.unwrap();
    assert_eq!(rescanned.refreshed, 1);
    assert!(rescanned.skipped.is_empty());
    assert_eq!(rescanned.counts.total, 1);
    let accepted = client
        .accept_suggestions(vec![item.id.clone()])
        .await
        .unwrap();
    assert_eq!((accepted.accepted, accepted.counts.total), (0, 1));

    let misfit = client.resolve_inbox(&item.id, Resolution::Merge).await;
    assert!(matches!(misfit.unwrap_err(), BackendError::Invalid(_)));
    let answer = Resolution::Categorize {
        category_id: food.clone(),
        always: true,
    };
    let counts = client
        .resolve_inbox(&item.id, answer.clone())
        .await
        .unwrap();
    assert_eq!(counts, InboxCounts::default());
    assert_eq!(ledger(&client).await[0].category_id.as_ref(), Some(&food));
    assert_eq!(client.rules().await.unwrap().len(), 1);
    let twice = client.resolve_inbox(&item.id, answer).await;
    assert_eq!(twice.unwrap_err(), BackendError::NotFound);
}

#[tokio::test]
async fn contract_on_a_sure_suggestion_is_accepted_and_a_second_sync_waits() {
    let (_household, client, bank, model) = Household::with_bridge().await;
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    says(&model, &food, 92);
    let made = client.connect_bank(token(bank.token())).await.unwrap();
    let day = days_ago(&client, 1).to_string();
    let purchase = bank_transaction("T-1", &day, "-22.00", "Fernhill Market");
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Everyday Checking",
        "50.00",
        vec![purchase],
    )]);
    let linked = client.link_bank_account(&made.id, "ACT-1", link(&client, &checking.id));
    linked.await.unwrap();
    client.sync_bank().await.unwrap();
    waiting(&client, 1).await;

    let item = client.inbox().await.unwrap().items.remove(0);
    assert!(item.sure_suggestion().is_some(), "{item:?}");
    let accepted = client.accept_suggestions(vec![item.id]).await.unwrap();
    assert_eq!((accepted.accepted, accepted.counts.total), (1, 0));
    assert_eq!(ledger(&client).await[0].category_id.as_ref(), Some(&food));

    // Inside the server's gap nothing starts, and the answer says when to ask again.
    let mut asked = client.sync_bank().await.unwrap();
    for _ in 0..100 {
        if asked.state != SyncRequestState::Running {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        asked = client.sync_bank().await.unwrap();
    }
    assert_eq!(asked.state, SyncRequestState::Waiting);
    assert!(
        asked
            .retry_after_secs
            .is_some_and(|secs| (1..=900).contains(&secs))
    );
}

#[tokio::test]
async fn contract_on_a_bank_is_unlinked_reconnected_and_disconnected() {
    let (household, client, bank, _model) = Household::with_bridge().await;
    let checking = account(&client, "Checking", 0).await;
    let made = client.connect_bank(token(bank.token())).await.unwrap();
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Everyday Checking",
        "50.00",
        vec![],
    )]);
    let linked = client.link_bank_account(&made.id, "ACT-1", link(&client, &checking.id));
    linked.await.unwrap();
    let elsewhere = client.link_bank_account(&made.id, "ACT-1", link(&client, "no-such-id"));
    assert_eq!(elsewhere.await.unwrap_err(), BackendError::NotFound);

    client.unlink_bank_account(&made.id, "ACT-1").await.unwrap();
    assert_eq!(
        client.bank_accounts(&made.id).await.unwrap().accounts[0].account_id,
        None
    );
    let twice = client.unlink_bank_account(&made.id, "ACT-1").await;
    assert_eq!(twice.unwrap_err(), BackendError::NotFound);

    // A setup token is good once: the used one is refused, a new one is taken.
    let used = client.reconnect_bank(&made.id, token(bank.token())).await;
    assert!(matches!(used.unwrap_err(), BackendError::Invalid(_)));
    bank.renew_token();
    client
        .reconnect_bank(&made.id, token(bank.token()))
        .await
        .unwrap();
    bank.renew_token();
    let unknown = client
        .reconnect_bank("no-such-id", token(bank.token()))
        .await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);

    // A key that may only read cannot take a bank away.
    let reader = household.key("ada", true).await;
    let refused = reader.disconnect_bank(&made.id).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    client.disconnect_bank(&made.id).await.unwrap();
    assert!(
        client
            .bank_connections()
            .await
            .unwrap()
            .connections
            .is_empty()
    );
    let gone = client.disconnect_bank(&made.id).await;
    assert_eq!(gone.unwrap_err(), BackendError::NotFound);
    let accounts = client.accounts().await.unwrap();
    assert_eq!(accounts[0].sync.state, SyncState::Manual);
}

#[tokio::test]
async fn contract_on_a_connection_out_of_requests_answers_waiting_and_when_to_ask_again() {
    let (household, client, bank, _model) = Household::with_bridge().await;
    let checking = account(&client, "Checking", 0).await;
    let made = client.connect_bank(token(bank.token())).await.unwrap();
    let offered = bank_account("ACT-1", "Everyday Checking", "88.00", Vec::new());
    bank.set_accounts(vec![offered]);
    let linked = client.link_bank_account(&made.id, "ACT-1", link(&client, &checking.id));
    linked.await.unwrap();

    household.spend_bank_requests(&made.id).await;
    // The connection says its day is used, and when its oldest request leaves it.
    let spent = client
        .bank_connections()
        .await
        .unwrap()
        .connections
        .remove(0);
    assert!(spent.requests_limit > 0, "{spent:?}");
    assert!(spent.requests_used >= spent.requests_limit, "{spent:?}");
    let frees = spent.request_frees_at.unwrap() - chrono::Utc::now().timestamp();
    assert!((86_300..=86_400).contains(&frees), "{frees}");
    let offered = client.bank_accounts(&made.id).await.unwrap();
    assert!(offered.enabled && offered.waiting && offered.accounts.is_empty());
    let wait = offered.retry_after_secs.unwrap();
    assert!((86_300..=86_400).contains(&wait), "{wait}");
    let asked = client.sync_bank().await.unwrap();
    assert_eq!(asked.state, SyncRequestState::Waiting);
    let wait = asked.retry_after_secs.unwrap();
    assert!((86_300..=86_400).contains(&wait), "{wait}");
}

#[tokio::test]
async fn contract_on_one_connection_names_the_two_institutions_its_accounts_belong_to() {
    let (_household, client, bank, _model) = Household::with_bridge().await;
    let checking = account(&client, "Checking", 0).await;
    let card = account(&client, "Card", 0).await;
    let made = client.connect_bank(token(bank.token())).await.unwrap();
    // Nothing is linked yet, so nothing is known of what the connection reaches.
    assert_eq!(made.institution, "SimpleFIN connection");
    assert!(made.institutions.is_empty());

    let (harbor, kestrel) = ("Harbor Credit Union", "Kestrel Card");
    bank.set_accounts(vec![
        bank_account("ACT-1", "Everyday Checking", "88.00", Vec::new()),
        bank_account_at(kestrel, None, "ACT-2", "Travel Card", "-40.00", Vec::new()),
    ]);
    let offered = client.bank_accounts(&made.id).await.unwrap().accounts;
    let named: Vec<_> = offered
        .iter()
        .map(|a| {
            let (institution, domain) = (a.institution.as_deref(), a.institution_domain.as_deref());
            (a.external_id.as_str(), institution, domain)
        })
        .collect();
    assert_eq!(
        named,
        [
            ("ACT-1", Some(harbor), Some("harbor.example.test")),
            ("ACT-2", Some(kestrel), None)
        ]
    );

    let links = [
        ("ACT-1", "Everyday Checking", &checking.id),
        ("ACT-2", "Travel Card", &card.id),
    ];
    for (external_id, name, account_id) in links {
        let input = BankLinkInput {
            external_name: name.to_owned(),
            ..link(&client, account_id)
        };
        let linked = client.link_bank_account(&made.id, external_id, input);
        linked.await.unwrap();
    }
    let asked = client.sync_bank().await.unwrap();
    assert_eq!(asked.state, SyncRequestState::Started);
    let connection = synced(&client).await;
    assert_eq!(connection.institution, "Harbor Credit Union, Kestrel Card");
    let held: Vec<_> = connection
        .institutions
        .iter()
        .map(|i| (i.name.as_str(), i.domain.as_deref(), i.account_count))
        .collect();
    assert_eq!(
        held,
        [(harbor, Some("harbor.example.test"), 1), (kestrel, None, 1)]
    );
    let accounts = client.accounts().await.unwrap();
    let institution = |id: &str| {
        let account = accounts.iter().find(|a| a.id == id).unwrap();
        account.sync.institution.clone()
    };
    assert_eq!(institution(&checking.id).as_deref(), Some(harbor));
    assert_eq!(institution(&card.id).as_deref(), Some(kestrel));
}

#[tokio::test]
async fn contract_on_a_range_is_exported_then_synced_and_leaves_the_schedule_alone() {
    let (household, client, bank, _model) = Household::with_bridge().await;
    let checking = account(&client, "Checking", 0).await;
    let made = client.connect_bank(token(bank.token())).await.unwrap();
    let day = days_ago(&client, 1);
    let purchase = bank_transaction("T-1", &day.to_string(), "-12.34", "Pelican Grocery");
    let offered = bank_account("ACT-1", "Everyday Checking", "88.00", vec![purchase]);
    bank.set_accounts(vec![offered]);
    let linked = client.link_bank_account(&made.id, "ACT-1", link(&client, &checking.id));
    linked.await.unwrap();
    let (from, to) = (days_ago(&client, 3), days_ago(&client, 0));

    // An export answers the bank's rows as a CSV and brings none into the ledger.
    let asked = BankRangeExportInput {
        from,
        to,
        account_ids: Some(vec![checking.id.clone()]),
        include_pending: Some(true),
    };
    let export = client.export_bank_range(&made.id, asked).await.unwrap();
    assert!(export.include_pending);
    assert_eq!(export.csv.lines().count(), 2, "{}", export.csv);
    let returned = &export.accounts[0];
    assert_eq!(
        (returned.account_id.as_str(), returned.posted),
        (checking.id.as_str(), 1)
    );
    assert_eq!((returned.oldest, returned.newest), (Some(day), Some(day)));
    assert!(ledger(&client).await.is_empty());

    let range = BankRangeInput {
        from,
        to,
        account_ids: None,
    };
    let synced = client
        .sync_bank_range(&made.id, range.clone())
        .await
        .unwrap();
    let [one] = synced.accounts.as_slice() else {
        panic!("one account synced, got {synced:?}");
    };
    assert_eq!((one.added, one.unchanged, one.imported), (1, 0, true));
    assert_eq!(one.returned, *returned);
    // The row alone: a range sync writes no starting balance.
    assert_eq!(ledger(&client).await.len(), 1);
    let again = client
        .sync_bank_range(&made.id, range.clone())
        .await
        .unwrap();
    assert_eq!(
        (again.accounts[0].added, again.accounts[0].unchanged),
        (0, 1)
    );
    let listed = client.bank_connections().await.unwrap().connections;
    assert_eq!(listed[0].last_sync_at, None);

    let backwards = BankRangeInput {
        from: to,
        to: from,
        account_ids: None,
    };
    let refused = client.sync_bank_range(&made.id, backwards).await;
    assert!(matches!(refused.unwrap_err(), BackendError::Invalid(_)));
    let unknown = client.sync_bank_range("no-such-id", range.clone()).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let reader = household.key("ada", true).await;
    let refused = reader.sync_bank_range(&made.id, range).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
}
