//! Bank connections, the optional features and the counts an inbox answer carries.
use super::now;
use crate::FixtureBackend;
use fgbudget_webui_model::{
    AccountApi, AccountInput, AccountKind, BackendError, BankLinkInput, BankRangeExportInput,
    BankRangeInput, BankTokenInput, Date, InboxApi, Resolution, Role, SessionApi, SettingsApi,
    SyncRequestState, SyncState, TransactionApi, TransactionQuery,
};

fn token(text: &str) -> BankTokenInput {
    BankTokenInput {
        setup_token: text.into(),
    }
}

fn link(account_id: &str, sync_start: Option<&str>) -> BankLinkInput {
    BankLinkInput {
        account_id: account_id.into(),
        external_name: "Daily Checking".into(),
        sync_start: sync_start.map(|date| date.parse().unwrap()),
    }
}

#[test]
fn bridge_a_setup_token_connects_a_bank_and_a_used_or_short_one_is_refused() {
    let backend = FixtureBackend::default();
    assert!(matches!(
        now(backend.connect_bank(token("short"))),
        Err(BackendError::Invalid(_))
    ));
    let refused = now(backend.connect_bank(token("token-used-once"))).unwrap_err();
    assert_eq!(
        refused,
        BackendError::invalid(
            "The bank bridge refused that setup token. It may have been used already."
        )
    );
    assert_eq!(
        now(backend.bank_connections()).unwrap().connections.len(),
        2
    );

    let made = now(backend.connect_bank(token("fresh-setup-token"))).unwrap();
    assert_eq!(
        (
            made.institution.as_str(),
            made.state,
            made.account_ids.len()
        ),
        ("Bank", SyncState::Ok, 0)
    );
    let listed = now(backend.bank_connections()).unwrap();
    assert!(listed.enabled);
    assert_eq!(listed.connections.last().unwrap().id, made.id);
    let offered = now(backend.bank_accounts(&made.id)).unwrap();
    assert!(offered.enabled);
    assert_eq!(offered.accounts.len(), 3);
    assert!(offered.accounts.iter().all(|a| a.account_id.is_none()));
    assert_eq!(
        now(backend.bank_accounts("conn-nowhere")),
        Err(BackendError::NotFound)
    );
}

#[test]
fn bridge_a_bank_account_links_to_a_budget_account_and_unlinks() {
    let backend = FixtureBackend::default();
    let made = now(backend.connect_bank(token("fresh-setup-token"))).unwrap();
    let account = now(backend.create_account(AccountInput {
        name: "Daily Checking".into(),
        kind: AccountKind::Checking,
        on_budget: true,
        starting_balance: 0,
    }))
    .unwrap();
    assert_eq!(account.sync.state, SyncState::Manual);
    // A start in the future, a closed or unknown account and an unknown bank account are refused.
    assert!(matches!(
        now(backend.link_bank_account(&made.id, "LARK-1", link(&account.id, Some("2026-12-01")))),
        Err(BackendError::Invalid(_))
    ));
    assert_eq!(
        now(backend.link_bank_account(&made.id, "LARK-1", link("acct-nowhere", None))),
        Err(BackendError::NotFound)
    );
    assert_eq!(
        now(backend.link_bank_account(&made.id, "LARK-9", link(&account.id, None))),
        Err(BackendError::NotFound)
    );

    now(backend.link_bank_account(&made.id, "LARK-1", link(&account.id, None))).unwrap();
    let offered = now(backend.bank_accounts(&made.id)).unwrap().accounts;
    assert_eq!(offered[0].account_id.as_deref(), Some(account.id.as_str()));
    // Without a date the link starts 90 days before the fixture's 16 November.
    assert_eq!(offered[0].sync_start, Some(Date::clamped(2026, 8, 18)));
    let linked = |id: &str| {
        now(backend.accounts())
            .unwrap()
            .into_iter()
            .find(|a| a.id == id)
            .unwrap()
            .sync
    };
    assert_eq!(
        linked(&account.id).connection_id.as_deref(),
        Some(made.id.as_str())
    );
    // One budget account is fed by one account of a bank.
    assert!(matches!(
        now(backend.link_bank_account(&made.id, "LARK-2", link(&account.id, None))),
        Err(BackendError::Invalid(_))
    ));
    now(backend.link_bank_account(
        &made.id,
        "LARK-2",
        link("acct-retirement", Some("2026-10-01")),
    ))
    .unwrap();
    let connection = now(backend.bank_connections())
        .unwrap()
        .connections
        .into_iter()
        .find(|c| c.id == made.id)
        .unwrap();
    assert_eq!(connection.account_ids.len(), 2);

    now(backend.unlink_bank_account(&made.id, "LARK-1")).unwrap();
    assert_eq!(linked(&account.id).state, SyncState::Manual);
    assert_eq!(
        now(backend.unlink_bank_account(&made.id, "LARK-1")),
        Err(BackendError::NotFound)
    );
}

#[test]
fn bridge_a_connection_names_the_institutions_its_linked_accounts_belong_to() {
    let backend = FixtureBackend::default();
    let banks = now(backend.bank_connections()).unwrap().connections;
    let meridian = banks.iter().find(|c| c.id == "conn-meridian").unwrap();
    // One connection reaches a bank and a card issuer: it is named by both, by name.
    assert_eq!(meridian.institution, "Kestrel Card, Meridian Bank");
    let held: Vec<_> = meridian
        .institutions
        .iter()
        .map(|i| (i.name.as_str(), i.domain.as_deref(), i.account_count))
        .collect();
    assert_eq!(
        held,
        [
            ("Kestrel Card", None, 1),
            ("Meridian Bank", Some("meridian.example.test"), 1)
        ]
    );
    let accounts = now(backend.accounts()).unwrap();
    let institution = |id: &str| {
        let account = accounts.iter().find(|a| a.id == id).unwrap();
        account.sync.institution.clone()
    };
    assert_eq!(
        institution("acct-checking").as_deref(),
        Some("Meridian Bank")
    );
    assert_eq!(institution("acct-credit").as_deref(), Some("Kestrel Card"));
    assert_eq!(
        institution("acct-savings").as_deref(),
        Some("Harborview Savings")
    );
    assert_eq!(institution("acct-retirement"), None);
    // An offered account carries its own institution; one nobody linked is not counted.
    let offered = now(backend.bank_accounts("conn-meridian"))
        .unwrap()
        .accounts;
    let named: Vec<_> = offered
        .iter()
        .map(|a| (a.institution.as_deref(), a.institution_domain.as_deref()))
        .collect();
    assert_eq!(
        named,
        [
            (Some("Meridian Bank"), Some("meridian.example.test")),
            (Some("Kestrel Card"), None),
            (Some("Meridian Bank"), Some("meridian.example.test"))
        ]
    );

    // A new connection keeps its own name until a link says what it reaches.
    let made = now(backend.connect_bank(token("fresh-setup-token"))).unwrap();
    assert!(made.institutions.is_empty());
    now(backend.link_bank_account(&made.id, "LARK-1", link("acct-car-loan", None))).unwrap();
    let banks = now(backend.bank_connections()).unwrap().connections;
    let made = banks.iter().find(|c| c.id == made.id).unwrap();
    assert_eq!(made.institution, "Larkspur Credit Union");
    assert_eq!(made.institutions[0].account_count, 1);
}

#[test]
fn bridge_a_sync_runs_for_a_few_looks_then_brings_a_purchase_and_a_second_one_waits() {
    let backend = FixtureBackend::default();
    let made = now(backend.connect_bank(token("fresh-setup-token"))).unwrap();
    let inbox_before = now(backend.inbox_counts()).unwrap().total;
    let first = now(backend.sync_bank()).unwrap();
    assert_eq!(
        (first.state, first.retry_after_secs),
        (SyncRequestState::Started, None)
    );
    let second = now(backend.sync_bank()).unwrap();
    assert_eq!(
        (second.state, second.retry_after_secs),
        (SyncRequestState::Waiting, Some(900))
    );
    let state_of = |id: &str| {
        let connections = now(backend.bank_connections()).unwrap().connections;
        let found = connections.into_iter().find(|c| c.id == id).unwrap();
        (found.state, found.institution)
    };
    // Reading the banks passes no time; a bank that needs a new sign-in is not asked.
    assert_eq!(state_of(&made.id), (SyncState::Syncing, "Bank".to_owned()));
    assert_eq!(state_of("conn-harborview").0, SyncState::NeedsReconnect);
    // Five looks at the accounts leave it under way; the sixth ends it.
    for _ in 0..5 {
        let accounts = now(backend.accounts()).unwrap();
        assert!(accounts.iter().any(|a| a.sync.state == SyncState::Syncing));
    }
    assert_eq!(now(backend.inbox_counts()).unwrap().total, inbox_before);
    let accounts = now(backend.accounts()).unwrap();
    assert!(accounts.iter().all(|a| a.sync.state != SyncState::Syncing));
    // The sync read the new bank's own name and brought one purchase to sort.
    assert_eq!(
        state_of(&made.id),
        (SyncState::Ok, "Larkspur Credit Union".to_owned())
    );
    assert_eq!(now(backend.inbox_counts()).unwrap().total, inbox_before + 1);
    let brought = now(backend.inbox()).unwrap().items;
    let brought = brought.last().unwrap();
    assert_eq!(brought.transaction.payee_name, "Bramble Bakery");
    assert!(brought.transaction.imported);
    // Later looks bring nothing more.
    now(backend.accounts()).unwrap();
    assert_eq!(now(backend.inbox_counts()).unwrap().total, inbox_before + 1);
}

#[test]
fn bridge_a_bridge_out_of_requests_lists_nothing_and_starts_no_sync() {
    let backend = FixtureBackend::default();
    let made = now(backend.connect_bank(token("busy-setup-token"))).unwrap();
    let offered = now(backend.bank_accounts(&made.id)).unwrap();
    assert!(offered.enabled && offered.waiting && offered.accounts.is_empty());
    assert_eq!(offered.retry_after_secs, Some(10_800));
    let asked = now(backend.sync_bank()).unwrap();
    assert_eq!(
        (asked.state, asked.retry_after_secs),
        (SyncRequestState::Waiting, Some(10_800))
    );
    let connections = now(backend.bank_connections()).unwrap().connections;
    assert!(connections.iter().all(|c| c.state != SyncState::Syncing));
}

#[test]
fn bridge_a_member_may_sync_and_is_refused_every_bank_change() {
    let backend = FixtureBackend::member();
    let session = now(backend.session()).unwrap();
    assert_eq!(session.user.display_name, "Alex");
    assert!(session.can_write && !session.is_manager() && !session.is_admin());
    let members = now(backend.members()).unwrap();
    let owner = members.iter().find(|m| m.role == Role::Owner).unwrap();
    assert_eq!((owner.display_name.as_str(), owner.is_you), ("Sam", false));
    assert!(members.iter().any(|m| m.is_you && m.role == Role::Member));

    let refused = Err(BackendError::Forbidden);
    assert_eq!(
        now(backend.connect_bank(token("fresh-setup-token"))).map(drop),
        refused
    );
    assert_eq!(
        now(backend.reconnect_bank("conn-harborview", token("fresh-setup-token"))),
        refused
    );
    assert_eq!(now(backend.disconnect_bank("conn-meridian")), refused);
    assert_eq!(
        now(backend.bank_accounts("conn-meridian")).map(drop),
        refused
    );
    assert_eq!(
        now(backend.link_bank_account("conn-meridian", "MER-3", link("acct-car-loan", None))),
        refused
    );
    assert_eq!(
        now(backend.unlink_bank_account("conn-meridian", "MER-1")),
        refused
    );
    // Asking the banks for news is any writer's, and so is the rest of the budget.
    assert_eq!(
        now(backend.sync_bank()).unwrap().state,
        SyncRequestState::Started
    );
    assert_eq!(
        now(backend.bank_connections()).unwrap().connections.len(),
        2
    );
    // The owner's own sign-in still manages.
    assert!(
        now(FixtureBackend::default().session())
            .unwrap()
            .is_manager()
    );
}

#[test]
fn bridge_disconnecting_a_bank_leaves_its_accounts_manual() {
    let backend = FixtureBackend::default();
    now(backend.disconnect_bank("conn-meridian")).unwrap();
    let accounts = now(backend.accounts()).unwrap();
    let state = |id: &str| accounts.iter().find(|a| a.id == id).unwrap().sync.state;
    assert_eq!(state("acct-checking"), SyncState::Manual);
    assert_eq!(state("acct-credit"), SyncState::Manual);
    assert_eq!(state("acct-savings"), SyncState::NeedsReconnect);
    assert_eq!(
        now(backend.bank_connections()).unwrap().connections.len(),
        1
    );
    assert_eq!(
        now(backend.disconnect_bank("conn-meridian")),
        Err(BackendError::NotFound)
    );
}

#[test]
fn bridge_a_server_without_features_reads_disabled_and_refuses_to_act() {
    let backend = FixtureBackend::without_features();
    let banks = now(backend.bank_connections()).unwrap();
    assert!(!banks.enabled && banks.connections.is_empty());
    let accounts = now(backend.accounts()).unwrap();
    assert_eq!(accounts.len(), 5);
    assert!(accounts.iter().all(|a| a.sync.state == SyncState::Manual));
    assert!(accounts.iter().all(|a| a.pending_count == 0));
    let offered = now(backend.bank_accounts("conn-meridian")).unwrap();
    assert!(!offered.enabled && offered.accounts.is_empty());
    let inbox = now(backend.inbox()).unwrap();
    assert!(!inbox.enabled && inbox.items.is_empty());
    assert_eq!(now(backend.inbox_counts()).unwrap().total, 0);
    let categorizer = now(backend.categorizer()).unwrap();
    assert!(!categorizer.enabled && categorizer.model.is_none());
    let features = now(backend.about()).unwrap().features;
    assert!(!features.worker && !features.bank_sync && !features.categorizer);
    assert!(!features.auto_apply && !features.mail);

    let off = Err(BackendError::FeatureDisabled);
    assert_eq!(now(backend.sync_bank()).map(drop), off);
    assert_eq!(
        now(backend.connect_bank(token("fresh-setup-token"))).map(drop),
        off
    );
    assert_eq!(now(backend.disconnect_bank("conn-meridian")), off);
    assert_eq!(
        now(backend.reconnect_bank("conn-meridian", token("fresh-setup-token"))),
        off
    );
    assert_eq!(
        now(backend.link_bank_account("conn-meridian", "MER-3", link("acct-car-loan", None))),
        off
    );
    assert_eq!(
        now(backend.unlink_bank_account("conn-meridian", "MER-1")),
        off
    );
}

#[test]
fn bridge_the_default_server_has_its_features_on() {
    let backend = FixtureBackend::default();
    let features = now(backend.about()).unwrap().features;
    assert!(features.worker && features.bank_sync && features.categorizer && features.mail);
    let categorizer = now(backend.categorizer()).unwrap();
    assert_eq!(categorizer.model.as_deref(), Some("local-small"));
    assert!(now(backend.inbox()).unwrap().enabled);
}

#[test]
fn bridge_an_inbox_answer_carries_the_counts_after_it() {
    let backend = FixtureBackend::default();
    let answer = Resolution::Categorize {
        category_id: "cat-household".into(),
        always: false,
    };
    let counts = now(backend.resolve_inbox("inbox-1", answer)).unwrap();
    assert_eq!((counts.total, counts.categorize), (6, 3));
    let kept = now(backend.resolve_inbox("inbox-3", Resolution::KeepBoth)).unwrap();
    assert_eq!((kept.total, kept.duplicates), (5, 0));
    let accepted = now(backend.accept_suggestions(vec!["inbox-5".into()])).unwrap();
    assert_eq!((accepted.accepted, accepted.counts.total), (1, 4));
    assert_eq!(now(backend.inbox_counts()).unwrap(), accepted.counts);
}

#[test]
fn bridge_a_pending_transaction_is_imported_and_not_cleared() {
    let backend = FixtureBackend::default();
    let all = now(backend.transactions(TransactionQuery::default(), 1_000))
        .unwrap()
        .items;
    assert!(all.iter().any(|t| t.pending));
    assert!(
        all.iter()
            .filter(|t| t.pending)
            .all(|t| t.imported && !t.cleared)
    );
    assert!(all.iter().any(|t| t.imported && t.cleared));
    assert!(all.iter().any(|t| !t.imported));
}

#[test]
fn bridge_a_sync_counts_against_the_days_requests() {
    let backend = FixtureBackend::default();
    let left = |backend: &FixtureBackend| {
        now(backend.bank_connections()).unwrap().connections[0].requests_left()
    };
    assert_eq!(left(&backend), Some(16));
    now(backend.sync_bank()).unwrap();
    assert_eq!(left(&backend), Some(15));
}

#[test]
fn bridge_a_failing_household_has_a_bank_that_stopped_answering_with_few_requests_left() {
    let backend = FixtureBackend::failing();
    let banks = now(backend.bank_connections()).unwrap();
    let first = &banks.connections[0];
    assert_eq!(first.state, SyncState::Failed);
    let said = first.message.as_deref();
    assert_eq!(said, Some("SimpleFIN did not answer in time"));
    assert_eq!(first.requests_left(), Some(2));
    assert!(first.request_frees_at.is_some());
    let accounts = now(backend.accounts()).unwrap();
    let fed: Vec<_> = accounts
        .iter()
        .filter(|a| a.sync.connection_id.as_deref() == Some(first.id.as_str()))
        .collect();
    assert!(!fed.is_empty() && fed.iter().all(|a| a.sync.state == SyncState::Failed));
}

fn range(account_ids: Option<Vec<String>>) -> BankRangeInput {
    BankRangeInput {
        from: Date::clamped(2026, 11, 10),
        to: Date::clamped(2026, 11, 15),
        account_ids,
    }
}

fn export(account_ids: Option<Vec<String>>, include_pending: Option<bool>) -> BankRangeExportInput {
    BankRangeExportInput {
        from: Date::clamped(2026, 11, 10),
        to: Date::clamped(2026, 11, 15),
        account_ids,
        include_pending,
    }
}

#[test]
fn bridge_a_range_sync_adds_its_missing_row_once_and_an_export_imports_nothing() {
    let backend = FixtureBackend::default();
    let used = || {
        let banks = now(backend.bank_connections()).unwrap().connections;
        let meridian = banks.into_iter().find(|c| c.id == "conn-meridian").unwrap();
        meridian.requests_used
    };
    let before = used();

    let first = now(backend.sync_bank_range("conn-meridian", range(None))).unwrap();
    assert!(!first.accounts.is_empty());
    for account in &first.accounts {
        assert_eq!(
            (account.added, account.unchanged, account.skipped),
            (1, 2, 1)
        );
        assert_eq!(account.skipped_reasons[0].reason, "pending");
    }
    let again = now(backend.sync_bank_range("conn-meridian", range(None))).unwrap();
    assert!(
        again
            .accounts
            .iter()
            .all(|a| (a.added, a.unchanged) == (0, 3))
    );

    // An export is its header and three rows an account, and the hold when pending is asked.
    let one = Some(vec![first.accounts[0].returned.account_id.clone()]);
    let plain = now(backend.export_bank_range("conn-meridian", export(one.clone(), None)));
    let plain = plain.unwrap();
    assert_eq!(
        (plain.include_pending, plain.csv.lines().count()),
        (false, 4)
    );
    let held = now(backend.export_bank_range("conn-meridian", export(one, Some(true))));
    let held = held.unwrap();
    assert_eq!((held.accounts[0].pending, held.csv.lines().count()), (1, 5));
    assert_eq!(held.file_name, "simplefin-2026-11-10-to-2026-11-15.csv");
    // Every read was one request of the connection's day.
    assert_eq!(used(), before + 4);
}

#[test]
fn bridge_a_range_is_refused_for_bad_input_a_member_and_a_server_without_banks() {
    let backend = FixtureBackend::default();
    let backwards = BankRangeInput {
        from: Date::clamped(2026, 11, 15),
        to: Date::clamped(2026, 11, 10),
        account_ids: None,
    };
    assert!(matches!(
        now(backend.sync_bank_range("conn-meridian", backwards)),
        Err(BackendError::Invalid(_))
    ));
    let long = BankRangeInput {
        from: Date::clamped(2024, 11, 10),
        ..range(None)
    };
    assert!(matches!(
        now(backend.sync_bank_range("conn-meridian", long)),
        Err(BackendError::Invalid(_))
    ));
    let stranger = Some(vec!["acct-nowhere".to_owned()]);
    assert!(matches!(
        now(backend.export_bank_range("conn-meridian", export(stranger, None))),
        Err(BackendError::Invalid(_))
    ));
    assert_eq!(
        now(backend.sync_bank_range("conn-nowhere", range(None))).map(drop),
        Err(BackendError::NotFound)
    );
    let member = FixtureBackend::member();
    assert_eq!(
        now(member.sync_bank_range("conn-meridian", range(None))).map(drop),
        Err(BackendError::Forbidden)
    );
    assert_eq!(
        now(member.export_bank_range("conn-meridian", export(None, None))).map(drop),
        Err(BackendError::Forbidden)
    );
    let off = FixtureBackend::without_features();
    assert_eq!(
        now(off.sync_bank_range("conn-meridian", range(None))).map(drop),
        Err(BackendError::FeatureDisabled)
    );
}
