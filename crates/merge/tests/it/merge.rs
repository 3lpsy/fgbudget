use std::task::{Context, Waker};

use crate::support::{
    WHEN, bank_row, bank_row_at, checking_row, client_writes, counts, incoming, link, merge,
    merge_at, offers, split, split_at, stored,
};
use fgbudget_bridge_fixtures::{ACCOUNT, FILE, FOOD, Home, PETS, at};
use fgbudget_changes::{StoredTransaction, new_id};
use fgbudget_file_store::FileId;
use fgbudget_merge::{DistinctPairs, Kind, MergeError, Refusal, bury_revived, prune_merges};
use fgbudget_queries::{standing_merges, sync_log};
use fgbudget_sync_values::Value;
use fgbudget_writes::{Tz, now_of};

#[tokio::test]
async fn merge_keeps_the_kept_id_and_split_apart_restores_both_rows_exactly() {
    let home = Home::new().await;
    let hand = home
        .enter("2026-03-01", -1200, Some("Lantern Cafe"), Some(FOOD))
        .await;
    let bank = checking_row(&home, "2026-03-03", -1250, "bank-1").await;
    let before = (stored(&home, &bank).await, stored(&home, &hand).await);
    assert_eq!(offers(&home, &bank).await[0].id, hand);

    let merged = merge(&home, &bank, &hand).await.unwrap();
    assert_eq!(
        (merged.kept_id.as_str(), merged.absorbed_id.as_str()),
        (bank.as_str(), hand.as_str())
    );
    let kept = home.transaction(&bank).await.unwrap();
    assert_eq!(
        (kept.amount, kept.date.to_string().as_str()),
        (-1250, "2026-03-03")
    );
    assert_eq!(kept.category.as_deref(), Some(FOOD));
    assert!(kept.payee.is_some() && kept.imported_id.as_deref() == Some("bank-1"));
    assert!(home.transaction(&hand).await.is_none());
    assert_eq!(counts(&home).await.count(&bank, None), 1);

    let apart = split(&home, &bank).await.unwrap();
    assert_eq!(apart.restored_id, hand);
    assert!(apart.is_kept_live);
    assert_eq!(
        (stored(&home, &bank).await, stored(&home, &hand).await),
        before
    );
    assert_eq!(counts(&home).await.count(&bank, None), 0);
    // The pair is remembered: it is never offered again, and there is nothing left to split.
    let distinct = DistinctPairs::load(&home.db, FILE).await.unwrap();
    assert!(distinct.is_distinct(&hand, &bank));
    assert!(offers(&home, &bank).await.is_empty());
    assert!(matches!(
        split(&home, &bank).await,
        Err(MergeError::NotFound("merge"))
    ));
}

#[tokio::test]
async fn merge_split_apart_keeps_later_edits_and_the_later_edit_wins_a_conflict() {
    let home = Home::new().await;
    let hand = home
        .enter("2026-03-01", -1250, Some("Lantern Cafe"), Some(FOOD))
        .await;
    let bank = checking_row(&home, "2026-03-03", -1250, "bank-1").await;
    let hand_before = stored(&home, &hand).await;
    merge(&home, &bank, &hand).await.unwrap();
    // The merge filed the kept row under Groceries; a person files it under Pets afterwards.
    home.categorize(&bank, Some(PETS), at("2026-03-11")).await;
    split_at(&home, &bank, at("2026-03-12")).await.unwrap();
    let kept = stored(&home, &bank).await.unwrap();
    assert_eq!(kept.category.as_deref(), Some(PETS), "the later edit stays");
    assert_eq!(
        kept.payee, None,
        "what the merge gave and nobody touched goes back"
    );
    assert_eq!(stored(&home, &hand).await, hand_before);
}

#[tokio::test]
async fn merge_split_apart_after_the_kept_row_was_deleted_frees_the_bank_row() {
    let home = Home::new().await;
    let hand = home
        .enter("2026-03-01", -1250, Some("Lantern Cafe"), Some(FOOD))
        .await;
    let bank = checking_row(&home, "2026-03-03", -1250, "bank-1").await;
    let bank_before = stored(&home, &bank).await;
    merge(&home, &hand, &bank).await.unwrap();
    assert_eq!(
        stored(&home, &hand).await.unwrap().imported_id.as_deref(),
        Some("bank-1")
    );
    home.delete(&hand, at("2026-03-11")).await;

    let apart = split_at(&home, &hand, at("2026-03-12")).await.unwrap();
    assert!(!apart.is_kept_live);
    assert_eq!(stored(&home, &bank).await, bank_before);
    let gone = stored(&home, &hand).await.unwrap();
    assert!(gone.tombstone && gone.imported_id.is_none());
    assert!(home.transaction(&hand).await.is_none());
}

#[tokio::test]
async fn merge_and_split_apart_are_refused_in_a_closed_account() {
    let home = Home::new().await;
    let hand = home
        .enter("2026-03-01", -1250, Some("Lantern Cafe"), Some(FOOD))
        .await;
    let bank = checking_row(&home, "2026-03-03", -1250, "bank-1").await;
    // Money in for the same amount, so the account closes at zero once the two are merged.
    checking_row(&home, "2026-03-04", 1250, "bank-2").await;
    merge(&home, &bank, &hand).await.unwrap();
    home.close_account(ACCOUNT, at("2026-03-11")).await;
    assert!(matches!(
        split(&home, &bank).await,
        Err(MergeError::Conflict(_))
    ));
    assert!(home.transaction(&hand).await.is_none());
    home.reopen_account(ACCOUNT, at("2026-03-12")).await;
    split_at(&home, &bank, at("2026-03-13")).await.unwrap();
    assert!(home.transaction(&hand).await.is_some());

    let other = home.enter("2026-03-14", -700, None, None).await;
    let twin = home.enter("2026-03-14", -700, None, None).await;
    home.enter("2026-03-14", 2650, None, None).await;
    home.close_account(ACCOUNT, at("2026-03-15")).await;
    assert!(matches!(
        merge(&home, &other, &twin).await,
        Err(MergeError::Conflict(_))
    ));
}

#[tokio::test]
async fn merge_refuses_a_reconciled_row_and_split_apart_one_reconciled_since() {
    let home = Home::new().await;
    let hand = home.enter("2026-03-01", -1250, None, Some(FOOD)).await;
    let bank = checking_row(&home, "2026-03-03", -1250, "bank-1").await;
    let locked = [("reconciled", Value::Number(1.0))];
    client_writes(&home, &bank, &locked).await;
    let refused = merge(&home, &hand, &bank).await;
    assert!(matches!(
        refused,
        Err(MergeError::Refused(Refusal::Reconciled))
    ));
    assert!(home.transaction(&bank).await.is_some());
    assert_eq!(
        counts(&home).await.count(&hand, None),
        0,
        "a refused merge leaves no record"
    );

    client_writes(&home, &bank, &[("reconciled", Value::Number(0.0))]).await;
    merge(&home, &hand, &bank).await.unwrap();
    client_writes(&home, &hand, &locked).await;
    let refused = split(&home, &hand).await;
    assert!(matches!(
        refused,
        Err(MergeError::Refused(Refusal::Reconciled))
    ));
    assert_eq!(counts(&home).await.count(&hand, None), 1);
}

#[tokio::test]
async fn merge_of_a_transfer_keeps_its_other_half_and_across_accounts_joins_that_half() {
    let home = Home::new().await;
    home.account("savings", "Savings", at("2026-03-01")).await;
    let moved = home.transfer("2026-03-02", -5000, "savings").await;
    let half = stored(&home, &moved).await.unwrap().transfer_id.unwrap();
    let bank = checking_row(&home, "2026-03-03", -5000, "bank-out").await;

    merge(&home, &bank, &moved).await.unwrap();
    let kept = home.transaction(&bank).await.unwrap();
    assert_eq!(kept.transfer_account.as_deref(), Some("savings"));
    assert_eq!(kept.transfer_id.as_deref(), Some(half.as_str()));
    let other = stored(&home, &half).await.unwrap();
    assert_eq!(other.transfer_id.as_deref(), Some(bank.as_str()));
    assert!(!other.tombstone && other.amount == 5000);

    // The bank's row on the savings side duplicates the other half: merged there.
    let late = ("2026-03-04", at("2026-03-11"));
    let arrived = bank_row_at(&home, "savings", late, 5000, "bank-in").await;
    let counterpart: Vec<_> = offers(&home, &bank).await;
    assert!(
        counterpart
            .iter()
            .any(|offer| offer.id == arrived && offer.is_counterpart)
    );
    let merged = merge_at(&home, &bank, &arrived, at("2026-03-11"))
        .await
        .unwrap();
    assert_eq!(merged.kept_id, half);
    let other = stored(&home, &half).await.unwrap();
    assert_eq!(other.imported_id.as_deref(), Some("bank-in"));
    assert!(other.cleared && other.transfer_id.as_deref() == Some(bank.as_str()));
    assert!(stored(&home, &arrived).await.unwrap().tombstone);
    assert_eq!(counts(&home).await.count(&bank, Some(&half)), 2);

    // Newest first: the savings side comes apart, then the checking side.
    let first = split_at(&home, &bank, at("2026-03-12")).await.unwrap();
    let second = split_at(&home, &bank, at("2026-03-12")).await.unwrap();
    assert_eq!(
        (first.restored_id, second.restored_id),
        (arrived.clone(), moved.clone())
    );
    let back = stored(&home, &moved).await.unwrap();
    assert_eq!(back.transfer_id.as_deref(), Some(half.as_str()));
    assert_eq!(
        stored(&home, &half).await.unwrap().transfer_id.as_deref(),
        Some(moved.as_str())
    );
    assert!(home.transaction(&bank).await.unwrap().transfer_id.is_none());

    // Two rows in two accounts that are no transfer's two sides are not one transaction.
    let stray = bank_row(&home, "savings", "2026-03-14", -900, "bank-stray").await;
    let here = home.enter("2026-03-14", -900, None, None).await;
    let refused = merge_at(&home, &here, &stray, at("2026-03-15")).await;
    assert!(matches!(
        refused,
        Err(MergeError::Refused(Refusal::DifferentAccounts))
    ));
}

/// Steps `work` one await at a time and drops it once `seen` holds, as a request that the
/// deadline or a hang-up drops between two awaits.
async fn cut_off<T>(work: impl Future<Output = T>, mut seen: impl AsyncFnMut() -> bool) {
    let mut work = Box::pin(work);
    let mut cx = Context::from_waker(Waker::noop());
    while !seen().await {
        if work.as_mut().poll(&mut cx).is_ready() {
            return;
        }
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn merge_cut_off_midway_keeps_its_record_with_its_change() {
    let home = Home::new().await;
    let hand = home.enter("2026-03-01", -1250, None, Some(FOOD)).await;
    let bank = checking_row(&home, "2026-03-03", -1250, "bank-1").await;
    let standing = async || standing_merges(&home.db, FILE).await.unwrap().len();
    cut_off(merge(&home, &bank, &hand), async || standing().await > 0).await;
    // A record without its change would have a later sync delete the live row.
    assert_eq!(standing().await, 1);
    assert!(home.transaction(&hand).await.is_none());
}

#[tokio::test]
async fn split_apart_cut_off_midway_keeps_its_record_with_its_change() {
    let home = Home::new().await;
    let hand = home.enter("2026-03-01", -1250, None, Some(FOOD)).await;
    let bank = checking_row(&home, "2026-03-03", -1250, "bank-1").await;
    merge(&home, &bank, &hand).await.unwrap();
    let group = home.file.group_id.as_deref().unwrap();
    let logged = async || sync_log(&home.db, group).await.unwrap().len();
    let before = logged().await;
    cut_off(split(&home, &bank), async || logged().await > before).await;
    // A restored row whose merge still stood would be buried by its next edit.
    assert!(standing_merges(&home.db, FILE).await.unwrap().is_empty());
    assert!(home.transaction(&hand).await.is_some());
}

#[tokio::test]
async fn merge_late_messages_for_an_absorbed_row_are_dropped_and_never_revive_it() {
    let home = Home::new().await;
    let hand = home.enter("2026-03-01", -1250, None, Some(FOOD)).await;
    let bank = checking_row(&home, "2026-03-03", -1250, "bank-1").await;
    merge(&home, &bank, &hand).await.unwrap();
    let now = now_of(Tz::UTC, at(WHEN)).unwrap();
    let id = FileId::parse(FILE).unwrap();
    let touched = [hand.clone()];

    // A phone that had not synced the merge files its own copy under Pets.
    client_writes(
        &home,
        &hand,
        &[("category", Value::String(PETS.to_owned()))],
    )
    .await;
    let mut lease = home.budgets.lock(&id).await;
    let buried = bury_revived(&home.db, &mut lease, &home.file, now, &touched).await;
    assert_eq!(buried.unwrap(), 0);
    drop(lease);
    assert_eq!(
        home.transaction(&bank).await.unwrap().category.as_deref(),
        Some(FOOD)
    );
    assert!(home.transaction(&hand).await.is_none());

    // And one that undoes the delete: the duplicate must not come back.
    client_writes(&home, &hand, &[("tombstone", Value::Number(0.0))]).await;
    assert!(home.transaction(&hand).await.is_some());
    let mut lease = home.budgets.lock(&id).await;
    let buried = bury_revived(&home.db, &mut lease, &home.file, now, &touched).await;
    assert_eq!(buried.unwrap(), 1);
    drop(lease);
    assert!(home.transaction(&hand).await.is_none());
    // A row that is no merge's absorbed row is left alone.
    let mut lease = home.budgets.lock(&id).await;
    let other = [bank.clone()];
    assert_eq!(
        bury_revived(&home.db, &mut lease, &home.file, now, &other)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn merge_of_an_incoming_bank_row_splits_apart_into_a_row_of_its_own() {
    let home = Home::new().await;
    let hand = home
        .enter("2026-03-01", -1200, Some("Lantern Cafe"), Some(FOOD))
        .await;
    let before = stored(&home, &hand).await;
    let row = StoredTransaction {
        id: new_id(),
        account: Some(ACCOUNT.to_owned()),
        date: Some(20_260_303),
        amount: -1250,
        cleared: true,
        imported_id: Some("bank-9".to_owned()),
        imported_payee: Some("LANTERN CAFE 0042".to_owned()),
        sort_order: Some(1_772_000_000_000.0),
        ..StoredTransaction::default()
    };
    let merged = incoming(&home, &hand, row.clone()).await.unwrap();
    assert_eq!(merged.absorbed_id, row.id);
    let kept = home.transaction(&hand).await.unwrap();
    assert_eq!((kept.amount, kept.cleared), (-1250, true));
    assert_eq!(kept.date.to_string(), "2026-03-03");
    assert_eq!(kept.imported_id.as_deref(), Some("bank-9"));
    assert_eq!(kept.category.as_deref(), Some(FOOD));
    assert!(stored(&home, &row.id).await.is_none());

    split(&home, &hand).await.unwrap();
    assert_eq!(stored(&home, &hand).await, before);
    let bank = home.transaction(&row.id).await.unwrap();
    assert_eq!(
        (bank.amount, bank.imported_id.as_deref()),
        (-1250, Some("bank-9"))
    );
}

#[tokio::test]
async fn merge_records_are_pruned_only_when_both_rows_are_gone() {
    let home = Home::new().await;
    let hand = home.enter("2026-03-01", -1250, None, Some(FOOD)).await;
    let other = home.enter("2026-03-01", -400, None, None).await;
    let twin = home.enter("2026-03-02", -400, None, None).await;
    let bank = checking_row(&home, "2026-03-03", -1250, "bank-1").await;
    merge_at(&home, &bank, &hand, at("2026-03-10"))
        .await
        .unwrap();
    merge_at(&home, &other, &twin, at("2026-03-10"))
        .await
        .unwrap();
    split(&home, &other).await.unwrap();
    let now = now_of(Tz::UTC, at("2026-06-01")).unwrap();
    let id = FileId::parse(FILE).unwrap();
    let prune = |older_than: &'static str| {
        let (home, id) = (&home, &id);
        async move {
            let mut lease = home.budgets.lock(id).await;
            prune_merges(&home.db, &mut lease, &home.file, now, at(older_than)).await
        }
    };
    // Old enough, but the kept row of one and both rows of the other still live.
    assert_eq!(prune("2026-06-01").await.unwrap(), 0);
    home.delete(&bank, at("2026-06-02")).await;
    home.delete(&other, at("2026-06-02")).await;
    assert_eq!(prune("2026-03-09").await.unwrap(), 0, "too young");
    assert_eq!(
        prune("2026-06-01").await.unwrap(),
        1,
        "the split pair keeps a live row"
    );
    assert!(matches!(
        split(&home, &bank).await,
        Err(MergeError::NotFound("merge"))
    ));
    let distinct = DistinctPairs::load(&home.db, FILE).await.unwrap();
    assert!(distinct.is_distinct(&other, &twin));
    home.delete(&twin, at("2026-06-03")).await;
    assert_eq!(prune("2026-06-01").await.unwrap(), 1);
    let distinct = DistinctPairs::load(&home.db, FILE).await.unwrap();
    assert!(!distinct.is_distinct(&other, &twin));
}

/// A card payment as two banks report it: money out of checking, filed by a rule, and the
/// same money into the card a day later.
async fn payment(home: &Home) -> (String, String) {
    home.account("card", "Card", at("2026-03-01")).await;
    let out = checking_row(home, "2026-03-03", -42_000, "bank-out").await;
    home.categorize(&out, Some(FOOD), at("2026-03-04")).await;
    let back = bank_row(home, "card", "2026-03-04", 42_000, "card-in").await;
    (out, back)
}

#[tokio::test]
async fn link_makes_one_transfer_of_two_bank_rows_and_split_apart_restores_both() {
    let home = Home::new().await;
    let (out, back) = payment(&home).await;
    let before = (stored(&home, &out).await, stored(&home, &back).await);
    let offered = offers(&home, &out).await;
    assert_eq!(offered.len(), 1, "{offered:?}");
    assert_eq!(
        (offered[0].id.as_str(), offered[0].link),
        (back.as_str(), Kind::Transfer)
    );
    assert!(!offered[0].is_counterpart);

    let linked = link(&home, &out, &back).await.unwrap();
    assert_eq!(
        (linked.kept_id.as_str(), linked.absorbed_id.as_str()),
        (out.as_str(), back.as_str())
    );
    let first = stored(&home, &out).await.unwrap();
    let second = stored(&home, &back).await.unwrap();
    assert_eq!(first.transfer_id.as_deref(), Some(back.as_str()));
    assert_eq!(second.transfer_id.as_deref(), Some(out.as_str()));
    assert_eq!((&first.category, &second.category), (&None, &None));
    // Each half keeps what its bank said.
    assert_eq!(first.imported_id.as_deref(), Some("bank-out"));
    assert_eq!(second.imported_id.as_deref(), Some("card-in"));
    assert_eq!((first.amount, first.date), (-42_000, Some(20_260_303)));
    assert_eq!((second.amount, second.date), (42_000, Some(20_260_304)));
    assert!(first.cleared && second.cleared && !first.tombstone && !second.tombstone);
    // The budget reads it as an Actual client's transfer.
    let shown = home.transaction(&out).await.unwrap();
    assert_eq!(shown.transfer_account.as_deref(), Some("card"));
    let shown = home.transaction(&back).await.unwrap();
    assert_eq!(shown.transfer_account.as_deref(), Some(ACCOUNT));
    let found = counts(&home).await;
    assert_eq!(found.count(&out, Some(&back)), 1);
    assert_eq!(found.count(&back, Some(&out)), 1);
    assert_eq!(found.kind(&out, Some(&back)), Some(Kind::Transfer));
    assert_eq!(found.kind(&back, Some(&out)), Some(Kind::Transfer));
    assert!(offers(&home, &out).await.is_empty());

    // Asked by the other half: both are the plain rows they were.
    let apart = split(&home, &back).await.unwrap();
    assert_eq!(
        (apart.kept_id.as_str(), apart.restored_id.as_str()),
        (out.as_str(), back.as_str())
    );
    assert!(apart.is_kept_live);
    assert_eq!(
        (stored(&home, &out).await, stored(&home, &back).await),
        before
    );
    assert_eq!(counts(&home).await.count(&out, None), 0);
    assert!(matches!(
        split(&home, &out).await,
        Err(MergeError::NotFound("merge"))
    ));
}

#[tokio::test]
async fn link_split_apart_keeps_an_edit_made_since_and_remembers_the_pair_as_distinct() {
    let home = Home::new().await;
    let (out, back) = payment(&home).await;
    let back_before = stored(&home, &back).await;
    link(&home, &out, &back).await.unwrap();
    let noted = [("notes", Value::String("paid in full".to_owned()))];
    client_writes(&home, &out, &noted).await;

    split(&home, &out).await.unwrap();
    let first = stored(&home, &out).await.unwrap();
    assert_eq!(
        first.notes.as_deref(),
        Some("paid in full"),
        "the edit stays"
    );
    assert_eq!(
        first.category.as_deref(),
        Some(FOOD),
        "the category is back"
    );
    assert!(first.transfer_id.is_none() && first.payee.is_none());
    assert_eq!(stored(&home, &back).await, back_before);

    // Never offered again; a person may still link the two, which forgets that.
    let distinct = DistinctPairs::load(&home.db, FILE).await.unwrap();
    assert!(distinct.is_distinct(&out, &back));
    assert!(offers(&home, &out).await.is_empty());
    assert!(offers(&home, &back).await.is_empty());
    link(&home, &back, &out).await.unwrap();
    let distinct = DistinctPairs::load(&home.db, FILE).await.unwrap();
    assert!(!distinct.is_distinct(&out, &back));
    assert_eq!(counts(&home).await.count(&back, None), 1);
}

#[tokio::test]
async fn link_refuses_one_account_a_transfer_a_reconciled_row_and_a_closed_account() {
    let home = Home::new().await;
    let (out, back) = payment(&home).await;
    let refused = |result: Result<_, MergeError>| match result {
        Err(MergeError::Refused(refusal)) => refusal,
        other => panic!("expected a refusal, got {other:?}"),
    };
    let same = checking_row(&home, "2026-03-04", 42_000, "bank-refund").await;
    let found = refused(link(&home, &out, &same).await);
    assert_eq!(found, Refusal::LinkSameAccount);
    assert_eq!(refused(link(&home, &out, &out).await), Refusal::SameRow);
    let far = bank_row(&home, "card", "2026-03-04", 60_000, "card-far").await;
    assert_eq!(refused(link(&home, &out, &far).await), Refusal::LinkAmount);
    let late = bank_row(&home, "card", "2026-03-09", 42_000, "card-late").await;
    assert_eq!(refused(link(&home, &out, &late).await), Refusal::LinkDate);
    assert!(matches!(
        link(&home, &out, "no-such-row").await,
        Err(MergeError::NotFound("transaction"))
    ));

    let locked = [("reconciled", Value::Number(1.0))];
    client_writes(&home, &back, &locked).await;
    assert_eq!(refused(link(&home, &out, &back).await), Refusal::Reconciled);
    client_writes(&home, &back, &[("reconciled", Value::Number(0.0))]).await;
    assert_eq!(counts(&home).await.count(&out, None), 0, "nothing recorded");

    link(&home, &out, &back).await.unwrap();
    let again = refused(link(&home, &out, &far).await);
    assert_eq!(again, Refusal::LinkTransfer);
    // A row a later sync names is left alone: neither half of a transfer is absorbed.
    let now = now_of(Tz::UTC, at(WHEN)).unwrap();
    let id = FileId::parse(FILE).unwrap();
    let mut lease = home.budgets.lock(&id).await;
    let touched = [out.clone(), back.clone()];
    let buried = bury_revived(&home.db, &mut lease, &home.file, now, &touched).await;
    assert_eq!(buried.unwrap(), 0);
    drop(lease);
    assert!(home.transaction(&back).await.is_some());
}

#[tokio::test]
async fn link_is_refused_into_a_closed_account() {
    let home = Home::new().await;
    home.account("card", "Card", at("2026-03-01")).await;
    let out = checking_row(&home, "2026-03-03", -42_000, "bank-out").await;
    let back = bank_row(&home, "card", "2026-03-04", 42_000, "card-in").await;
    // The card pays the money on, so its balance is zero and it can close.
    bank_row(&home, "card", "2026-03-05", -42_000, "card-out").await;
    home.close_account("card", at("2026-03-06")).await;
    assert!(matches!(
        link(&home, &out, &back).await,
        Err(MergeError::Conflict(_))
    ));
    assert!(
        offers(&home, &out).await.is_empty(),
        "nothing in a closed account"
    );
    assert!(stored(&home, &out).await.unwrap().transfer_id.is_none());
}

/// A message tied to `transaction`, as mail that matched or made it leaves it.
async fn mail_about(home: &Home, id: &str, transaction: &str) {
    use fgbudget_orm::mail_message::ActiveModel;
    use sea_orm::{ActiveModelTrait, ActiveValue::Set};
    let row = ActiveModel {
        id: Set(id.to_owned()),
        file_id: Set(FILE.to_owned()),
        received_at: Set(at("2026-03-02")),
        subject: Set("Your receipt".to_owned()),
        state: Set("created".to_owned()),
        transaction_id: Set(Some(transaction.to_owned())),
        pending_proposal: Set(false),
        pending_receipt: Set(false),
        attempts: Set(0),
        attachment_count: Set(0),
        created_at: Set(at("2026-03-02")),
        updated_at: Set(at("2026-03-02")),
        ..Default::default()
    };
    row.insert(&home.db).await.unwrap();
}

async fn mail_transaction(home: &Home, id: &str) -> Option<String> {
    use fgbudget_orm::mail_message::Entity;
    use sea_orm::EntityTrait;
    let row = Entity::find_by_id(id.to_owned()).one(&home.db).await;
    row.unwrap().unwrap().transaction_id
}

#[tokio::test]
async fn merge_moves_the_mail_of_the_row_that_went_to_the_row_that_stayed() {
    let home = Home::new().await;
    let made = home
        .enter("2026-03-01", -1200, Some("Lantern Cafe"), Some(FOOD))
        .await;
    let other = home.enter("2026-03-02", -700, None, None).await;
    let bank = checking_row(&home, "2026-03-03", -1250, "bank-1").await;
    mail_about(&home, "mail-1", &made).await;
    mail_about(&home, "mail-2", &other).await;

    merge(&home, &bank, &made).await.unwrap();
    assert_eq!(mail_transaction(&home, "mail-1").await, Some(bank.clone()));
    // Mail about another transaction is left where it is.
    assert_eq!(mail_transaction(&home, "mail-2").await, Some(other));
}
