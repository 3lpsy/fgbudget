//! ProposalApi: a change is proposed with an API key, a person signed in decides it, and
//! what was applied is taken back by the ordinary call its answer names.

use std::collections::BTreeMap;

use crate::common::{UNKNOWN, account, category_id, entry, ledger, this_month, today};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    BackendError, BudgetApi, BudgetInput, CategoryApi, CategoryInput, MonthApi, MonthCategoryPatch,
    PageRequest, Proposal, ProposalAction, ProposalApi, ProposalBulkAction, ProposalBulkInput,
    ProposalInput, ProposalOrigin, ProposalSkip, ProposalSkipReason, ProposalState, ProposalUndo,
    SettingsApi, Transaction, TransactionApi, take_back,
};

/// A server with proposals on, and the id of the budget its owner's key made and opened.
async fn household() -> (Household, Client, String) {
    let household = Household::start_with(|_| "[proposals]\nenabled = true\n".to_owned()).await;
    let key = household.key("ada", false).await;
    let input = BudgetInput {
        name: "Home".to_owned(),
    };
    let budget = key.create_budget(input).await.unwrap();
    key.open_budget(&budget.id);
    (household, key, budget.id)
}

/// The key, which proposes, and the same person signed in, who decides.
async fn desk() -> (Household, Client, Client) {
    let (household, key, budget) = household().await;
    let person = household.session("ada").await;
    person.open_budget(&budget);
    (household, key, person)
}

fn noted(action: ProposalAction, note: &str) -> ProposalInput {
    ProposalInput {
        action,
        note: note.to_owned(),
    }
}

async fn first_group(client: &Client) -> String {
    let groups = client.category_groups().await.unwrap();
    groups
        .into_iter()
        .find(|group| !group.is_income)
        .unwrap()
        .id
}

/// Proposes a new category, the cheapest change that is always a change.
async fn proposed(client: &Client, name: &str) -> Proposal {
    let action = ProposalAction::CreateCategory {
        group_id: first_group(client).await,
        name: name.to_owned(),
    };
    client.propose(noted(action, "")).await.unwrap()
}

async fn has_category(client: &Client, name: &str) -> bool {
    let groups = client.category_groups().await.unwrap();
    let mut all = groups.iter().flat_map(|group| &group.categories);
    all.any(|category| category.name == name)
}

fn whole() -> PageRequest {
    PageRequest::first(50)
}

fn decided(ids: &[&str], action: ProposalBulkAction) -> ProposalBulkInput {
    ProposalBulkInput {
        ids: ids.iter().map(|id| (*id).to_owned()).collect(),
        action,
        revised_at: None,
    }
}

#[tokio::test]
async fn proposals_about_and_counts_say_whether_the_server_has_them() {
    let (_household, key, _person) = desk().await;
    assert!(key.about().await.unwrap().features.proposals);
    let counts = key.proposal_counts().await.unwrap();
    assert!(counts.enabled);
    assert_eq!(counts.pending, 0);
    proposed(&key, "Garden").await;
    assert_eq!(key.proposal_counts().await.unwrap().pending, 1);
}

#[tokio::test]
async fn proposals_propose_stores_the_change_and_touches_nothing() {
    let (_household, key, person) = desk().await;
    let made = proposed(&key, "Garden").await;
    assert_eq!(made.state, ProposalState::Pending);
    assert_eq!(made.kind, "create_category");
    assert_eq!(made.origin, ProposalOrigin::ApiKey);
    assert!(made.proposed_by.is_some());
    assert_eq!((made.preview.affected, made.preview.skipped), (1, 0));
    assert!(!made.preview.rows.is_empty());
    assert!(made.undo.is_none() && made.decided_at.is_none());
    assert!(made.expires_at > made.created_at);
    assert!(!has_category(&key, "Garden").await);
    assert_eq!(key.proposal(&made.id).await.unwrap(), made);
    // A person's own proposal says so.
    let action = ProposalAction::CreateCategory {
        group_id: first_group(&person).await,
        name: "Books".to_owned(),
    };
    let own = person
        .propose(noted(action, "For the reading group."))
        .await
        .unwrap();
    assert_eq!(own.origin, ProposalOrigin::Person);
    assert_eq!(own.note, "For the reading group.");
}

#[tokio::test]
async fn proposals_propose_is_refused_as_the_write_itself_would_be() {
    let (_household, key, _person) = desk().await;
    let food = category_id(&key, "Food").await;
    let rename = |category_id: &str, name: &str| ProposalAction::RenameCategory {
        category_id: category_id.to_owned(),
        name: name.to_owned(),
    };
    let same = key.propose(noted(rename(&food, "Food"), "")).await;
    assert!(matches!(same.unwrap_err(), BackendError::Conflict(_)));
    let gone = key.propose(noted(rename(UNKNOWN, "Meals"), "")).await;
    assert_eq!(gone.unwrap_err(), BackendError::NotFound);
    let long = key
        .propose(noted(rename(&food, "Meals"), &"n".repeat(501)))
        .await;
    assert!(matches!(long.unwrap_err(), BackendError::Invalid(_)));
    assert_eq!(key.proposal_counts().await.unwrap().pending, 0);
}

#[tokio::test]
async fn proposals_a_read_only_key_may_not_propose() {
    let (household, key, budget) = household().await;
    let reader = household.key("ada", true).await;
    reader.open_budget(&budget);
    let action = ProposalAction::CreateCategory {
        group_id: first_group(&key).await,
        name: "Garden".to_owned(),
    };
    let refused = reader.propose(noted(action, "")).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    // Reading stays open to it.
    assert_eq!(reader.proposal_counts().await.unwrap().pending, 0);
}

#[tokio::test]
async fn proposals_page_walks_by_cursor_and_narrows_by_state() {
    let (_household, key, person) = desk().await;
    let mut made = Vec::new();
    for name in ["Garden", "Books", "Bikes"] {
        made.push(proposed(&key, name).await.id);
    }
    let first = key
        .proposal_page(None, PageRequest::first(2))
        .await
        .unwrap();
    assert_eq!(first.items.len(), 2);
    let after = PageRequest::first(2).following(&first).unwrap();
    let second = key.proposal_page(None, after).await.unwrap();
    assert_eq!(second.items.len(), 1);
    assert!(second.next.is_none());
    let both = first.items.iter().chain(&second.items);
    let mut seen: Vec<String> = both.map(|proposal| proposal.id.clone()).collect();
    seen.sort();
    made.sort();
    assert_eq!(seen, made);
    person.reject_proposal(&made[0]).await.unwrap();
    let waiting = key
        .proposal_page(Some(ProposalState::Pending), whole())
        .await
        .unwrap();
    assert_eq!(waiting.items.len(), 2);
    assert!(waiting.items.iter().all(Proposal::is_pending));
    let rejected = key
        .proposal_page(Some(ProposalState::Rejected), whole())
        .await
        .unwrap();
    assert_eq!(rejected.items.len(), 1);
    assert_eq!(rejected.items[0].id, made[0]);
    assert_eq!(
        key.proposal_page(None, whole()).await.unwrap().items.len(),
        3
    );
    assert_eq!(
        key.proposal(UNKNOWN).await.unwrap_err(),
        BackendError::NotFound
    );
}

#[tokio::test]
async fn proposals_approve_applies_the_change_and_its_undo_takes_it_back() {
    let (_household, key, person) = desk().await;
    let checking = account(&key, "Checking", 0).await;
    let savings = account(&key, "Savings", 0).await;
    let food = category_id(&key, "Food").await;
    let cafe = entry(today(&key), &checking.id, "Lantern Cafe", None, -1250);
    let cafe = key.create_transaction(cafe).await.unwrap();
    let market = entry(today(&key), &checking.id, "Fernhill Market", None, -4300);
    let market = key.create_transaction(market).await.unwrap();
    let mut moved = entry(today(&key), &checking.id, "", None, -5000);
    moved.transfer_account_id = Some(savings.id.clone());
    let moved = key.create_transaction(moved).await.unwrap();
    let action = ProposalAction::SetCategory {
        transaction_ids: vec![cafe.id.clone(), market.id.clone(), moved.id.clone()],
        category_id: Some(food.clone()),
    };
    let made = key
        .propose(noted(action, "These look like food."))
        .await
        .unwrap();
    assert_eq!((made.preview.affected, made.preview.skipped), (2, 1));
    let skipped: Vec<_> = made
        .preview
        .rows
        .iter()
        .filter(|row| row.skipped.is_some())
        .collect();
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].skipped.as_deref(), Some("transfer"));
    let filed = |rows: &[Transaction]| {
        let in_food = rows
            .iter()
            .filter(|row| row.category_id.as_deref() == Some(&*food));
        in_food.count()
    };
    assert_eq!(filed(&ledger(&key).await), 0);

    let decision = person
        .approve_proposal(&made.id, made.revised_at)
        .await
        .unwrap();
    assert_eq!(decision.pending, 0);
    assert_eq!(decision.proposal.state, ProposalState::Applied);
    assert!(decision.proposal.decided_at.is_some() && decision.proposal.decided_by.is_some());
    assert_eq!(filed(&ledger(&key).await), 2);
    let undo = decision.proposal.undo.unwrap();
    assert!(matches!(&undo, ProposalUndo::RestoreTransactions { rows } if rows.len() == 2));
    take_back(&person, undo).await.unwrap();
    assert_eq!(filed(&ledger(&key).await), 0);
    // Decided once: neither answer is taken again.
    let again = person.approve_proposal(&made.id, made.revised_at).await;
    assert!(matches!(again.unwrap_err(), BackendError::Conflict(_)));
    let late = person.reject_proposal(&made.id).await;
    assert!(matches!(late.unwrap_err(), BackendError::Conflict(_)));
}

#[tokio::test]
async fn proposals_approve_of_a_stale_preview_replaces_it_and_then_applies() {
    let (_household, key, person) = desk().await;
    let food = category_id(&key, "Food").await;
    let month = this_month(&key);
    let action = ProposalAction::SetBudgeted {
        month,
        category_id: food.clone(),
        budgeted: 30_000,
    };
    let made = key.propose(noted(action, "")).await.unwrap();
    assert_eq!(made.preview.rows[0].before_amount, Some(0));
    assert_eq!(made.preview.rows[0].after_amount, Some(30_000));
    // The budget moves under the proposal.
    let patch = MonthCategoryPatch {
        budgeted: Some(5_000),
        carryover: None,
    };
    key.update_month_category(month, &food, patch)
        .await
        .unwrap();

    let refused = person.approve_proposal(&made.id, made.revised_at).await;
    assert!(matches!(refused.unwrap_err(), BackendError::Conflict(_)));
    let now = person.proposal(&made.id).await.unwrap();
    assert!(now.is_pending());
    assert!(now.revised_at.is_some());
    assert_eq!(now.preview.rows[0].before_amount, Some(5_000));
    assert_eq!(person.proposal_counts().await.unwrap().pending, 1);

    // A view still showing the first preview is told to look again, one or many at a time.
    let unseen = person.approve_proposal(&made.id, made.revised_at).await;
    assert!(matches!(unseen.unwrap_err(), BackendError::Conflict(_)));
    let mut bulk = decided(&[&*made.id], ProposalBulkAction::Approve);
    bulk.revised_at = Some(BTreeMap::new());
    let skipped = person.decide_proposals(bulk).await.unwrap().skipped;
    assert_eq!(skipped[0].reason, ProposalSkipReason::Stale);
    let still = person.proposal(&made.id).await.unwrap();
    assert_eq!(still.revised_at, now.revised_at, "no new revision");

    let decision = person
        .approve_proposal(&made.id, now.revised_at)
        .await
        .unwrap();
    assert_eq!(decision.proposal.state, ProposalState::Applied);
    let back = ProposalUndo::SetBudgeted {
        month,
        category_id: food,
        budgeted: 5_000,
    };
    assert_eq!(decision.proposal.undo, Some(back.clone()));
    take_back(&person, back).await.unwrap();
}

#[tokio::test]
async fn proposals_approve_of_what_can_no_longer_be_done_fails_with_the_reason() {
    let (_household, key, person) = desk().await;
    let input = CategoryInput {
        group_id: first_group(&key).await,
        name: "Hobbies".to_owned(),
    };
    let hobbies = key.create_category(input).await.unwrap();
    let action = ProposalAction::RenameCategory {
        category_id: hobbies.id.clone(),
        name: "Crafts".to_owned(),
    };
    let made = key.propose(noted(action, "")).await.unwrap();
    key.delete_category(&hobbies.id, None).await.unwrap();

    let refused = person.approve_proposal(&made.id, made.revised_at).await;
    assert!(matches!(refused.unwrap_err(), BackendError::Conflict(_)));
    let now = person.proposal(&made.id).await.unwrap();
    assert_eq!(now.state, ProposalState::Failed);
    assert!(now.reason.is_some_and(|reason| !reason.is_empty()));
    assert_eq!(person.proposal_counts().await.unwrap().pending, 0);
}

#[tokio::test]
async fn proposals_reject_ends_one_and_changes_nothing() {
    let (_household, key, person) = desk().await;
    let made = proposed(&key, "Garden").await;
    let kept = proposed(&key, "Books").await;
    let decision = person.reject_proposal(&made.id).await.unwrap();
    assert_eq!(decision.proposal.state, ProposalState::Rejected);
    assert!(decision.proposal.undo.is_none());
    assert_eq!(decision.pending, 1);
    assert!(!has_category(&key, "Garden").await);
    assert!(person.proposal(&kept.id).await.unwrap().is_pending());
    let again = person.reject_proposal(&made.id).await;
    assert!(matches!(again.unwrap_err(), BackendError::Conflict(_)));
    let gone = person.reject_proposal(UNKNOWN).await;
    assert_eq!(gone.unwrap_err(), BackendError::NotFound);
    let gone = person.approve_proposal(UNKNOWN, None).await;
    assert_eq!(gone.unwrap_err(), BackendError::NotFound);
}

#[tokio::test]
async fn proposals_bulk_decides_each_on_its_own_and_says_what_it_skipped() {
    let (_household, key, person) = desk().await;
    let garden = proposed(&key, "Garden").await;
    let books = proposed(&key, "Books").await;
    let bikes = proposed(&key, "Bikes").await;
    let tools = proposed(&key, "Tools").await;
    person.reject_proposal(&books.id).await.unwrap();

    // An id named twice is one proposal.
    let ids = [&*garden.id, &*books.id, UNKNOWN, &*garden.id, &*bikes.id];
    let done = person
        .decide_proposals(decided(&ids, ProposalBulkAction::Approve))
        .await
        .unwrap();
    assert_eq!(done.applied, 2);
    assert_eq!(done.undo.len(), 2);
    assert_eq!(done.pending, 1);
    let mut skipped = done.skipped.clone();
    skipped.sort_by(|a, b| a.id.cmp(&b.id));
    let mut expected = vec![
        ProposalSkip {
            id: books.id.clone(),
            reason: ProposalSkipReason::NotPending,
        },
        ProposalSkip {
            id: UNKNOWN.to_owned(),
            reason: ProposalSkipReason::NotFound,
        },
    ];
    expected.sort_by(|a, b| a.id.cmp(&b.id));
    assert_eq!(skipped, expected);
    assert!(has_category(&key, "Garden").await && has_category(&key, "Bikes").await);
    for undo in done.undo.into_iter().rev() {
        take_back(&person, undo).await.unwrap();
    }
    assert!(!has_category(&key, "Garden").await && !has_category(&key, "Bikes").await);

    let done = person
        .decide_proposals(decided(&[&*tools.id], ProposalBulkAction::Reject))
        .await
        .unwrap();
    assert_eq!((done.applied, done.pending), (1, 0));
    assert!(done.skipped.is_empty() && done.undo.is_empty());
    let none = person
        .decide_proposals(decided(&[], ProposalBulkAction::Approve))
        .await;
    assert!(none.is_err());
}

#[tokio::test]
async fn proposals_bulk_approve_skips_a_stale_one_which_still_waits() {
    let (_household, key, person) = desk().await;
    let food = category_id(&key, "Food").await;
    let month = this_month(&key);
    let action = ProposalAction::SetBudgeted {
        month,
        category_id: food.clone(),
        budgeted: 30_000,
    };
    let stale = key.propose(noted(action, "")).await.unwrap();
    let fine = proposed(&key, "Garden").await;
    let patch = MonthCategoryPatch {
        budgeted: Some(5_000),
        carryover: None,
    };
    key.update_month_category(month, &food, patch)
        .await
        .unwrap();
    let done = person
        .decide_proposals(decided(
            &[&*stale.id, &*fine.id],
            ProposalBulkAction::Approve,
        ))
        .await
        .unwrap();
    assert_eq!((done.applied, done.pending), (1, 1));
    let skip = ProposalSkip {
        id: stale.id.clone(),
        reason: ProposalSkipReason::Stale,
    };
    assert_eq!(done.skipped, [skip]);
    assert!(person.proposal(&stale.id).await.unwrap().is_pending());
}

#[tokio::test]
async fn proposals_an_api_key_may_propose_but_not_decide() {
    let (household, key, budget) = household().await;
    let person = household.session("ada").await;
    person.open_budget(&budget);
    let made = proposed(&key, "Garden").await;
    // A client for each: a refusal that reads as signed out makes a client drop its key,
    // so this one is 403 and never 401.
    let refused = BackendError::Forbidden;
    let decider = household.key("ada", false).await;
    decider.open_budget(&budget);
    let approval = decider.approve_proposal(&made.id, made.revised_at).await;
    assert_eq!(approval.unwrap_err(), refused);
    let decider = household.key("ada", false).await;
    decider.open_budget(&budget);
    let rejection = decider.reject_proposal(&made.id).await;
    assert_eq!(rejection.unwrap_err(), refused);
    let decider = household.key("ada", false).await;
    decider.open_budget(&budget);
    let bulk = decided(&[&*made.id], ProposalBulkAction::Approve);
    let decision = decider.decide_proposals(bulk).await;
    assert_eq!(decision.unwrap_err(), refused);
    assert!(person.proposal(&made.id).await.unwrap().is_pending());
    assert!(!has_category(&key, "Garden").await);
}

#[tokio::test]
async fn proposals_off_reads_are_empty_and_every_write_says_switched_off() {
    let household = Household::start().await;
    let key = household.key("ada", false).await;
    let input = BudgetInput {
        name: "Home".to_owned(),
    };
    let budget = key.create_budget(input).await.unwrap();
    let person = household.session("ada").await;
    person.open_budget(&budget.id);
    assert!(!person.about().await.unwrap().features.proposals);
    let counts = person.proposal_counts().await.unwrap();
    assert!(!counts.enabled);
    assert_eq!(counts.pending, 0);
    let page = person.proposal_page(None, whole()).await.unwrap();
    assert!(page.items.is_empty() && page.next.is_none());
    let off = BackendError::FeatureDisabled;
    assert_eq!(person.proposal(UNKNOWN).await.unwrap_err(), off);
    let action = ProposalAction::CreateCategory {
        group_id: first_group(&person).await,
        name: "Garden".to_owned(),
    };
    assert_eq!(person.propose(noted(action, "")).await.unwrap_err(), off);
    assert_eq!(
        person.approve_proposal(UNKNOWN, None).await.unwrap_err(),
        off
    );
    assert_eq!(person.reject_proposal(UNKNOWN).await.unwrap_err(), off);
    let bulk = decided(&[UNKNOWN], ProposalBulkAction::Reject);
    assert_eq!(person.decide_proposals(bulk).await.unwrap_err(), off);
}
