//! PageApi: every list read a page at a time against the real server. Each walk takes pages
//! of two until `next` runs out and must come to the whole list, in its order, once each.

use std::future::Future;
use std::time::Duration;

use crate::common::{account, category_id, days_ago, entry, ledger};
use fgbudget_bridge_fixtures::{bank_account, bank_transaction};
use fgbudget_contract::Household;
use fgbudget_webui_model::{
    AccountApi, Action, ActionField, ApiKeyInput, BackendError, BankLinkInput, BankTokenInput,
    Condition, ConditionField, ConditionOp, InboxApi, InboxKindName, LogFilter, Match, NoticeApi,
    Page, PageApi, PageRequest, PayeeApi, PayeeInput, RuleApi, RuleInput, SettingsApi,
    TransactionApi, TransactionQuery,
};
use serde_json::json;

/// Reads pages of `size` until the last and answers them joined, with how many there were.
async fn walk<T, F: Future<Output = Result<Page<T>, BackendError>>>(
    size: u32,
    read: impl Fn(PageRequest) -> F,
) -> (Vec<T>, usize) {
    let (mut items, mut pages) = (Vec::new(), 0);
    let mut request = Some(PageRequest::first(size));
    while let Some(asked) = request {
        let page = read(asked.clone()).await.unwrap();
        assert!(
            page.items.len() <= usize::try_from(size).unwrap(),
            "a page of {size} at most"
        );
        assert!(pages < 50, "the walk never ended");
        request = asked.following(&page);
        items.extend(page.items);
        pages += 1;
    }
    (items, pages)
}

fn is_invalid<T: std::fmt::Debug>(answer: Result<T, BackendError>) -> bool {
    matches!(answer, Err(BackendError::Invalid(_)))
}

fn sized(size: u32) -> PageRequest {
    PageRequest::first(size)
}

fn after(cursor: &str) -> PageRequest {
    PageRequest {
        size: None,
        after: Some(cursor.to_owned()),
    }
}

#[tokio::test]
async fn contract_pages_of_transactions_payees_and_rules_come_to_the_whole_lists() {
    let (household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    let shops = [
        "lantern Cafe",
        "Alder Bakery",
        "Fernhill Market",
        "Pelican Grocery",
        "alder Books",
    ];
    for (day, shop) in (0_i64..).zip(shops) {
        let spend = entry(days_ago(&client, day % 2), &checking.id, shop, None, -500);
        client.create_transaction(spend).await.unwrap();
    }
    let all = TransactionQuery::default;
    let (paged, pages) = walk(2, |page| client.transactions_page(all(), page)).await;
    assert_eq!((paged, pages), (ledger(&client).await, 3));

    let whole = client.payees().await.unwrap();
    let (paged, pages) = walk(2, |page| client.payees_page("", page)).await;
    assert_eq!((&paged, pages), (&whole, 3));
    let (found, _) = walk(1, |page| client.payees_page(" ALDER ", page)).await;
    let names: Vec<&str> = found.iter().map(|payee| payee.name.as_str()).collect();
    assert_eq!(names, ["Alder Bakery", "alder Books"]);
    // A payee made between two reads is in neither twice, and hides none.
    let first = client.payees_page("", sized(2)).await.unwrap();
    let early = PayeeInput {
        name: "Aaron Hardware".to_owned(),
    };
    client.create_payee(early).await.unwrap();
    let rest = PageRequest::first(50).following(&first).unwrap();
    let rest = client.payees_page("", rest).await.unwrap();
    let seen: Vec<_> = first.items.iter().chain(&rest.items).collect();
    assert_eq!(seen, whole.iter().collect::<Vec<_>>());

    for payee in &whole[..3] {
        let rule = RuleInput {
            r#match: Match::All,
            conditions: vec![Condition {
                value_to: None,
                field: ConditionField::Payee,
                op: ConditionOp::Is,
                value: payee.id.clone(),
            }],
            actions: vec![Action {
                recurring: None,
                field: ActionField::Category,
                value: food.clone(),
            }],
        };
        client.create_rule(rule).await.unwrap();
    }
    let mut whole = client.rules().await.unwrap();
    whole.sort_by(|a, b| a.id.cmp(&b.id));
    let (paged, pages) = walk(2, |page| client.rules_page("", page)).await;
    assert_eq!((&paged, pages), (&whole, 2));
    let (found, _) = walk(2, |page| client.rules_page("alder bakery", page)).await;
    assert_eq!(found.len(), 1);
    assert!(found[0].summary.contains("Alder Bakery"), "{found:?}");

    // A size the server does not allow and a cursor it never gave are refused, not mended.
    assert!(is_invalid(client.payees_page("", sized(0)).await));
    assert!(is_invalid(client.payees_page("", sized(501)).await));
    assert!(is_invalid(client.rules_page("", sized(501)).await));
    assert!(is_invalid(
        client.payees_page("", after("not a cursor")).await
    ));
    assert!(is_invalid(
        client.transactions_page(all(), sized(501)).await
    ));
    let nobody = household.anonymous().payees_page("", sized(2)).await;
    assert_eq!(nobody.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_pages_of_notices_keys_and_the_log_come_to_the_whole_lists() {
    let (household, client, budget) = Household::with_budget().await;
    household.report_failed_sync(&budget.id).await;
    household.report_request_limit(&budget.id).await;
    household.report_failed_sync(&budget.id).await;
    let whole = client.notices(false, 10).await.unwrap().items;
    assert_eq!(whole.len(), 2);
    let (paged, pages) = walk(1, |page| client.notices_page(false, page)).await;
    assert_eq!((&paged, pages), (&whole, 2));
    client.mark_notice_read(whole[0].id).await.unwrap();
    let (unread, _) = walk(1, |page| client.notices_page(true, page)).await;
    assert_eq!(unread.len(), 1);
    assert_eq!(unread[0].id, whole[1].id);
    assert!(is_invalid(client.notices_page(false, after("12")).await));

    let signed_in = household.session("ada").await;
    for name in ["Dashboard", "Journey script", "Importer"] {
        let input = ApiKeyInput {
            name: name.to_owned(),
            read_only: true,
        };
        signed_in.create_api_key(input).await.unwrap();
    }
    let (keys, pages) = walk(2, |page| signed_in.api_keys_page(page)).await;
    let ids: Vec<i64> = keys.iter().map(|key| key.id).collect();
    let mut newest_first = ids.clone();
    newest_first.sort_by(|a, b| b.cmp(a));
    // Her own key and the three made here.
    assert_eq!((ids.len(), pages), (4, 2));
    assert_eq!(ids, newest_first);
    assert!(is_invalid(signed_in.api_keys_page(sized(0)).await));

    let everything = LogFilter::default;
    let (lines, _) = walk(2, |page| client.logs_page(everything(), page)).await;
    assert!(lines.windows(2).all(|pair| pair[0].seq > pair[1].seq));
    let unsaid = LogFilter {
        text: "no line says this".to_owned(),
        ..LogFilter::default()
    };
    let none = client.logs_page(unsaid, sized(2)).await.unwrap();
    assert!(none.items.is_empty() && none.next.is_none());
    let other = household.key("ben", false).await;
    let refused = other.logs_page(everything(), sized(2)).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
}

#[tokio::test]
async fn contract_pages_without_a_bridge_are_empty_and_say_bank_sync_is_off() {
    let (_household, client, _budget) = Household::with_budget().await;
    let inbox = client.inbox_page(None, sized(2)).await.unwrap();
    assert!(inbox.items.is_empty() && inbox.next.is_none());
    let banks = client.bank_connections_page(sized(2)).await.unwrap();
    assert!(banks.items.is_empty() && banks.next.is_none());
    let offered = client.bank_accounts_page("conn-1", sized(2)).await.unwrap();
    assert!(!offered.enabled && !offered.waiting && offered.items.is_empty());
}

#[tokio::test]
async fn contract_pages_of_banks_their_accounts_and_the_inbox_come_to_the_whole_lists() {
    let (_household, client, bank, model) = Household::with_bridge().await;
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    let unsure = json!({"category": food, "confidence": 40, "reason": "Looks like it"});
    model.reply("category_choice", unsure);
    let token = || BankTokenInput {
        setup_token: bank.token(),
    };
    let first = client.connect_bank(token()).await.unwrap();
    bank.renew_token();
    client.connect_bank(token()).await.unwrap();
    bank.renew_token();
    client.connect_bank(token()).await.unwrap();
    let whole = client.bank_connections().await.unwrap().connections;
    let (paged, pages) = walk(2, |page| client.bank_connections_page(page)).await;
    assert_eq!((&paged, pages), (&whole, 2));
    assert_eq!(paged[0], first);

    let day = days_ago(&client, 1).to_string();
    let bought = |n: u32| bank_transaction(&format!("T-{n}"), &day, "-9.00", &format!("Shop {n}"));
    bank.set_accounts(vec![
        bank_account("ACT-3", "savings", "10.00", vec![]),
        bank_account(
            "ACT-1",
            "Everyday Checking",
            "88.00",
            (1..=3).map(bought).collect(),
        ),
        bank_account("ACT-2", "Savings", "20.00", vec![]),
    ]);
    let (reader, connection) = (&client, first.id.as_str());
    let read = |page| async move {
        let offered = reader.bank_accounts_page(connection, page).await?;
        assert!(offered.enabled && !offered.waiting);
        Ok::<_, BackendError>(Page {
            items: offered.items,
            next: offered.next,
        })
    };
    let asked = bank.queries().len();
    let (offered, pages) = walk(2, read).await;
    let ids: Vec<&str> = offered.iter().map(|row| row.external_id.as_str()).collect();
    // By name without regard to case, and the bank's id between two of one name.
    assert_eq!((ids, pages), (vec!["ACT-1", "ACT-2", "ACT-3"], 2));
    let reads = bank.queries().len() - asked;
    assert!(
        reads <= 1,
        "the pages share one read of the bank, not {reads}"
    );

    let link = BankLinkInput {
        account_id: checking.id.clone(),
        external_name: "Everyday Checking".to_owned(),
        sync_start: Some(days_ago(&client, 7)),
    };
    let linked = client.link_bank_account(&first.id, "ACT-1", link);
    linked.await.unwrap();
    client.sync_bank().await.unwrap();
    for _ in 0..200 {
        if client.inbox_counts().await.unwrap().total == 3 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let whole = client.inbox().await.unwrap().items;
    assert_eq!(whole.len(), 3);
    let (paged, pages) = walk(2, |page| client.inbox_page(None, page)).await;
    assert_eq!((&paged, pages), (&whole, 2));
    let kind = Some(InboxKindName::Categorize);
    let (sorted, _) = walk(1, |page| client.inbox_page(kind, page)).await;
    assert_eq!(sorted, whole);
    let receipts = Some(InboxKindName::Receipt);
    let none = client.inbox_page(receipts, sized(2)).await.unwrap();
    assert!(none.items.is_empty() && none.next.is_none());
    assert!(is_invalid(client.inbox_page(None, sized(501)).await));
}
