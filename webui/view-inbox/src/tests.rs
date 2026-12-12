use fgbudget_webui_component_inbox::{Clash, is_move};
use fgbudget_webui_model::{InboxApi, InboxKind, RuleApi};
use fgbudget_webui_model_fixture::FixtureBackend;

use fgbudget_webui_model::{
    InboxBulkAction, InboxBulkInput, InboxItem, InboxMovedRule, PageRequest, ProposalApi,
    ProposalBulkAction, ProposalBulkInput, ProposalSkip, ProposalSkipReason, ProposalState,
};

use crate::always::{is_lasting, seen, with_always};
use crate::confirm::{confirm_words, is_fit};
use crate::proposal_confirm::tick_row;
use crate::proposal_desk::failed_of;
use crate::proposal_words::{changes_words, decide_words, decided_words, merged};
use crate::sift::{empty_words, siblings, waiting_line};

fn sure_ids(items: &[InboxItem]) -> Vec<String> {
    let sure = items
        .iter()
        .filter(|item| is_fit(item, &InboxBulkAction::Accept { always: false }));
    sure.map(|item| item.id.clone()).collect()
}

fn block<T>(future: impl Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match future.as_mut().poll(&mut context) {
        std::task::Poll::Ready(value) => value,
        std::task::Poll::Pending => panic!("the fixture answers at once"),
    }
}

#[test]
fn only_sure_suggestions_are_batch_accepted_and_each_filter_shows_its_kind() {
    let backend = FixtureBackend::default();
    let inbox = block(backend.inbox()).unwrap();
    let sure = sure_ids(&inbox.items);
    assert!(!sure.is_empty() && sure.len() < inbox.counts.categorize as usize);
    use crate::feed::{Filter, Kind, Row};
    for item in &inbox.items {
        let is_receipt = matches!(item.kind, InboxKind::Receipt { .. });
        assert!(Filter::default().is_selected(Row::Item(item.clone()).kind()));
        assert_eq!(Row::Item(item.clone()).kind() == Kind::Receipts, is_receipt);
        assert!(!is_receipt || !sure.contains(&item.id));
    }
    let shown = |kind: Kind| {
        inbox
            .items
            .iter()
            .filter(|item| Row::Item((*item).clone()).kind() == kind)
            .count() as u32
    };
    assert_eq!(shown(Kind::Categorize), inbox.counts.categorize);
    assert_eq!(shown(Kind::Duplicates), inbox.counts.duplicates);

    let accepted = block(backend.accept_suggestions(sure.clone())).unwrap();
    assert_eq!(accepted.accepted as usize, sure.len());
    assert!(sure_ids(&block(backend.inbox()).unwrap().items).is_empty());
}

#[test]
fn inbox_an_empty_inbox_says_what_fills_it_or_that_nothing_does() {
    let off = block(FixtureBackend::without_features().inbox()).unwrap();
    assert!(off.items.is_empty() && !off.enabled);
    assert_eq!(empty_words(off.enabled).0, "The inbox is off");
    assert!(
        empty_words(off.enabled)
            .1
            .contains("server's configuration turns them on")
    );
    let (title, text) = empty_words(true);
    assert_eq!(title, "All caught up");
    for filler in ["bank transactions", "receipts", "duplicates"] {
        assert!(text.contains(filler), "{filler}");
    }
}

#[test]
fn inbox_confirm_lists_what_fits_and_always_asks_the_server_for_the_rules() {
    let backend = FixtureBackend::default();
    let items = block(backend.inbox()).unwrap().items;
    let dismiss = InboxBulkAction::Dismiss;
    assert!(items.iter().all(|item| is_fit(item, &dismiss)));
    let keep = InboxBulkAction::KeepBoth;
    let twins = items.iter().filter(|item| is_fit(item, &keep)).count();
    assert_eq!(
        twins,
        items
            .iter()
            .filter(|item| matches!(item.kind, InboxKind::Duplicate { .. }))
            .count()
    );
    let accept = InboxBulkAction::Accept { always: false };
    assert_eq!(confirm_words(&accept, 12), "File 12");
    assert_eq!(confirm_words(&dismiss, 3), "Dismiss 3");
    let open: Vec<_> = items
        .iter()
        .filter(|item| matches!(item.kind, InboxKind::Categorize { .. }))
        .cloned()
        .collect();
    assert_eq!(
        with_always(&accept),
        InboxBulkAction::Accept { always: true }
    );
    let pets = InboxBulkAction::Categorize {
        category_id: "cat-pets".into(),
        always: false,
    };
    let lasting = InboxBulkAction::Categorize {
        category_id: "cat-pets".into(),
        always: true,
    };
    assert_eq!(with_always(&pets), lasting);
    assert_eq!(with_always(&dismiss), dismiss);
    // An item is no sibling of itself, and one without a payee has none.
    assert!(
        siblings(&items, &open[0])
            .iter()
            .all(|item| item.id != open[0].id)
    );
}

#[test]
fn the_waiting_line_never_counts_fewer_than_it_shows() {
    assert_eq!(waiting_line(50, 80, true), "50 of 80");
    assert_eq!(waiting_line(50, 49, true), "50 of 50");
    // The last step landed: the line stays and says so.
    assert_eq!(waiting_line(80, 80, false), "All 80 shown");
}

#[test]
fn proposals_bulk_words_carry_the_count_and_say_why_some_were_skipped() {
    let (approve, reject) = (ProposalBulkAction::Approve, ProposalBulkAction::Reject);
    assert_eq!(decide_words(approve, 3), "Approve 3");
    assert_eq!(decide_words(reject, 1), "Reject 1");
    assert_eq!(decided_words(approve, 3, &[]), "Approved 3");
    let skip = |id: &str, reason| ProposalSkip {
        id: id.to_owned(),
        reason,
    };
    let skipped = [
        skip("a", ProposalSkipReason::Stale),
        skip("b", ProposalSkipReason::Failed),
        skip("c", ProposalSkipReason::Stale),
    ];
    assert_eq!(
        decided_words(approve, 2, &skipped),
        "Approved 2, skipped 3 (2 changed since, 1 could not be applied)"
    );
    let gone = [skip("d", ProposalSkipReason::NotPending)];
    assert_eq!(
        decided_words(reject, 0, &gone),
        "Rejected 0, skipped 1 (1 already decided)"
    );
}

#[test]
fn proposals_that_failed_stay_in_their_place_and_each_has_a_confirmation_row() {
    let backend = FixtureBackend::default();
    let page = PageRequest {
        size: None,
        after: None,
    };
    let waiting = block(backend.proposal_page(Some(ProposalState::Pending), page)).unwrap();
    let waiting = waiting.items;
    let mut failed = waiting[3].clone();
    failed.state = ProposalState::Failed;
    let rest: Vec<_> = waiting
        .iter()
        .filter(|proposal| proposal.id != failed.id)
        .cloned()
        .collect();
    let ids = |shown: &[fgbudget_webui_model::Proposal]| -> Vec<String> {
        shown.iter().map(|proposal| proposal.id.clone()).collect()
    };
    let shown = merged(&rest, std::slice::from_ref(&failed));
    assert_eq!(ids(&shown), ids(&waiting));
    assert_eq!(shown[3].state, ProposalState::Failed);
    // One already in the list is not listed twice.
    assert_eq!(
        merged(&waiting, std::slice::from_ref(&failed)).len(),
        waiting.len()
    );
    let row = tick_row(&waiting[0]);
    assert_eq!(row.id, waiting[0].id);
    assert_eq!(row.title, waiting[0].preview.summary);
    assert_eq!(row.figure, changes_words(waiting[0].preview.affected));
    assert_eq!(row.detail, "Assistant, for Sam");
}

#[test]
fn proposals_a_bulk_approval_keeps_each_one_that_failed_with_its_reason() {
    let backend = FixtureBackend::default();
    let page = PageRequest {
        size: None,
        after: None,
    };
    let waiting = block(backend.proposal_page(Some(ProposalState::Pending), page)).unwrap();
    let id_of = |summary: &str| {
        let found = waiting.items.iter().find(|p| p.preview.summary == summary);
        found.unwrap().id.clone()
    };
    let (garden, retired) = (
        id_of("Add a transaction to Checking"),
        id_of("Delete a rule"),
    );
    let input = ProposalBulkInput {
        ids: vec![garden, retired.clone()],
        action: ProposalBulkAction::Approve,
        revised_at: None,
    };
    let done = block(backend.decide_proposals(input)).unwrap();
    assert_eq!(done.applied, 1);
    let failed = block(failed_of(&backend, &done.skipped));
    assert_eq!(failed.len(), 1);
    assert_eq!(
        (&failed[0].id, failed[0].state),
        (&retired, ProposalState::Failed)
    );
    let reason = failed[0].reason.as_deref().unwrap_or_default();
    assert!(reason.contains("no longer there"), "{reason}");
    // Only a failure is read again: what was decided elsewhere has no card to keep.
    let elsewhere = ProposalSkip {
        id: retired,
        reason: ProposalSkipReason::NotPending,
    };
    assert!(block(failed_of(&backend, &[elsewhere])).is_empty());
}

#[test]
fn inbox_always_moves_a_payees_rule_and_makes_the_others_in_the_one_call() {
    let backend = FixtureBackend::default();
    let items = block(backend.inbox()).unwrap().items;
    let rules = block(backend.rules()).unwrap();
    let named = |name: &str| {
        let item = items
            .iter()
            .find(|item| item.transaction.payee_name == name);
        item.unwrap().clone()
    };
    let (quill, tidewater) = (named("Quill Stationers"), named("Tidewater Pharmacy"));
    let filed = vec![
        (quill.clone(), "cat-hobbies".to_owned()),
        (tidewater.clone(), "cat-hobbies".to_owned()),
    ];
    let rows = seen(&filed, &rules);
    let Clash::Other { rule, category_id } = &rows[0].2 else {
        panic!("Quill has a rule for another category: {:?}", rows[0].2);
    };
    assert_eq!(category_id, "cat-household");
    assert!(is_move(&rows[0].2) && rows[1].2 == Clash::New && is_lasting(&rows));
    let hobbies = InboxBulkAction::Categorize {
        category_id: "cat-hobbies".into(),
        always: false,
    };
    let call = InboxBulkInput {
        ids: vec![quill.id.clone(), tidewater.id.clone()],
        action: with_always(&hobbies),
    };
    let done = block(backend.bulk_inbox(call)).unwrap();
    assert_eq!(done.applied, 2);
    let moved = InboxMovedRule {
        id: rule.id.clone(),
        category_id: "cat-household".into(),
    };
    assert_eq!(done.rules.moved, [moved]);
    assert_eq!(done.rules.made.len(), 1);
    // A second look finds both payees filed so, by the rules the one call left.
    let after = block(backend.rules()).unwrap();
    assert_eq!(after.len(), rules.len() + 1);
    let again = seen(&filed, &after);
    assert!(again.iter().all(|(_, _, found)| *found == Clash::Same));
}

#[test]
fn always_requires_one_category_per_payee_before_planning_writes() {
    use crate::always::ensure_categories;
    let backend = FixtureBackend::default();
    let item = block(backend.inbox())
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.transaction.payee_id.is_some())
        .unwrap();
    let rows = vec![
        (item.clone(), "cat-household".into()),
        (item.clone(), "cat-gifts".into()),
    ];
    let rules = block(backend.rules()).unwrap();
    // Both an existing rule and a new rule must reject competing categories.
    for rules in [&rules[..], &[]] {
        let refused = ensure_categories(&seen(&rows, rules)).unwrap_err();
        assert!(refused.to_string().contains(&item.transaction.payee_name));
        assert!(ensure_categories(&seen(&rows[..1], rules)).is_ok());
        let same = vec![
            (item.clone(), "cat-gifts".into()),
            (item.clone(), "cat-gifts".into()),
        ];
        assert!(ensure_categories(&seen(&same, rules)).is_ok());
        let mut other = item.clone();
        other.transaction.payee_id = Some("another-payee".into());
        let different = vec![
            (item.clone(), "cat-gifts".into()),
            (other, "cat-household".into()),
        ];
        assert!(ensure_categories(&seen(&different, rules)).is_ok());
    }
}

#[test]
fn inbox_filters_combine_kinds_and_all_includes_proposals() {
    use crate::feed::{Feed, Filter, Kind, Row, Sort};
    let feed = block(Feed::load(&FixtureBackend::default())).unwrap();
    let all = feed.rows(Filter::default(), Sort::Date, true);
    assert!(all.iter().any(|row| matches!(row, Row::Proposal(_))));
    let mut filter = Filter::only(Kind::Categorize);
    filter.toggle(Kind::Proposals);
    let selected = feed.rows(filter, Sort::Date, true);
    assert!(selected.iter().any(|row| row.kind() == Kind::Categorize));
    assert!(selected.iter().any(|row| row.kind() == Kind::Proposals));
    assert!(
        selected
            .iter()
            .all(|row| matches!(row.kind(), Kind::Categorize | Kind::Proposals))
    );
    filter.toggle(Kind::Categorize);
    filter.toggle(Kind::Proposals);
    assert!(feed.rows(filter, Sort::Date, true).is_empty());
    assert_eq!(filter.label(true), "None");
    assert!(Filter::default().is_all(true));
}

#[test]
fn inbox_sorting_precedes_display_limit_and_keeps_ties_stable() {
    use crate::feed::{Feed, Filter, Kind, Sort};
    let mut feed = block(Feed::load(&FixtureBackend::default())).unwrap();
    let sample = feed
        .inbox
        .items
        .iter()
        .find(|item| matches!(item.kind, InboxKind::Categorize { .. }))
        .unwrap()
        .clone();
    feed.inbox.items = (0..60)
        .map(|index| {
            let mut item = sample.clone();
            item.id = format!("item-{index:02}");
            item.transaction.amount = index;
            item
        })
        .collect();
    let filter = Filter::only(Kind::Categorize);
    let rows = feed.rows(filter, Sort::Amount, true);
    assert_eq!(rows[0].id(), "item-59");
    assert_eq!(rows[49].id(), "item-10");
    let rows = feed.rows(filter, Sort::Amount, false);
    assert_eq!(rows[0].id(), "item-00");
    for descending in [true, false] {
        let rows = feed.rows(filter, Sort::Date, descending);
        assert_eq!(rows[0].id(), "item-00");
        assert_eq!(rows[59].id(), "item-59");
    }
}

#[test]
fn inbox_proposals_without_one_amount_stay_last_in_both_orders() {
    use crate::feed::{Feed, Filter, Row, Sort};
    let mut feed = block(Feed::load(&FixtureBackend::default())).unwrap();
    assert!(!feed.proposals.is_empty());
    feed.proposals.truncate(1);
    feed.proposals[0].preview.rows.clear();
    let id = feed.proposals[0].id.clone();
    for descending in [true, false] {
        let rows = feed.rows(Filter::default(), Sort::Amount, descending);
        assert!(matches!(rows.last(), Some(Row::Proposal(_))));
        assert_eq!(rows.last().unwrap().id(), id);
    }
}

#[test]
fn inbox_reads_a_window_of_proposals_and_counts_those_behind_it() {
    use crate::feed::{Feed, Filter, Kind};
    let backend = FixtureBackend::default();
    let two = block(fgbudget_webui_model::proposal_window(&backend, 2)).unwrap();
    assert_eq!((two.proposals.len(), two.has_more), (2, true));
    let mut feed = block(Feed::load(&backend)).unwrap();
    assert_eq!(feed.pending, feed.proposals.len());
    assert_eq!(feed.behind(Filter::default()), 0);
    // A count past the window says how many more wait, where proposals are shown.
    feed.pending = feed.proposals.len() + 3;
    assert_eq!(feed.count(Kind::Proposals), feed.pending);
    assert_eq!(feed.behind(Filter::default()), 3);
    assert_eq!(feed.behind(Filter::only(Kind::Categorize)), 0);
}
