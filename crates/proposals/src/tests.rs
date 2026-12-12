use std::sync::Arc;

use chrono::{Duration, Utc};
use fgbudget_orm::DbConnection;
use fgbudget_orm::user::Role;
use fgbudget_queries::{NewFile, NewUser, insert_file, insert_user};
use tokio::sync::Barrier;

use crate::{
    Basis, Draft, Origin, ProposalError, ProposalPage, ProposalSettings, Proposals, State,
};

const HOME: &str = "budget-harbor";
const OTHER: &str = "budget-meadow";

async fn database() -> (tempfile::TempDir, DbConnection, String) {
    let dir = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&dir.path().join("server.db"))
        .await
        .unwrap();
    let owner = NewUser {
        user_name: "invented-owner".to_owned(),
        display_name: None,
        role: Role::Admin,
        enabled: true,
        is_owner: true,
    };
    let owner = insert_user(&db, owner).await.unwrap();
    for id in [HOME, OTHER] {
        let file = NewFile {
            id: id.to_owned(),
            group_id: format!("group-{id}"),
            sync_version: Some(2),
            name: "Invented".to_owned(),
            owner_id: owner.id.clone(),
        };
        insert_file(&db, file).await.unwrap();
    }
    (dir, db, owner.id)
}

fn basis_of(facts: &[&str]) -> String {
    let mut basis = Basis::new();
    facts.iter().for_each(|fact| basis.add(fact));
    basis.finish()
}

fn draft(file_id: &str, user: &str) -> Draft {
    Draft {
        file_id: file_id.to_owned(),
        origin: Origin::Mcp,
        origin_ref: Some("invented-client".to_owned()),
        user_id: Some(user.to_owned()),
        kind: "set_category".to_owned(),
        action: r#"{"type":"set_category"}"#.to_owned(),
        preview: r#"{"summary":"x"}"#.to_owned(),
        basis: basis_of(&["a"]),
        note: "  seen on\u{7} a receipt \n".to_owned(),
    }
}

fn service(db: &DbConnection, max_pending: u32) -> Proposals {
    let settings = ProposalSettings {
        enabled: true,
        max_pending,
        ..ProposalSettings::default()
    };
    Proposals::new(db.clone(), settings)
}

#[test]
fn proposals_a_basis_tells_facts_apart_by_their_framing() {
    assert_eq!(basis_of(&["ab", "c"]), basis_of(&["ab", "c"]));
    assert_ne!(basis_of(&["ab", "c"]), basis_of(&["a", "bc"]));
    assert_ne!(basis_of(&["abc"]), basis_of(&["ab", "c"]));
    let (mut absent, mut empty) = (Basis::new(), Basis::new());
    absent.add_some(None);
    empty.add_some(Some(""));
    assert_ne!(absent.finish(), empty.finish());
    assert_eq!(basis_of(&[]).len(), 64);
}

#[tokio::test]
async fn proposals_a_created_one_waits_with_a_cleaned_note_and_only_in_its_budget() {
    let (_dir, db, owner) = database().await;
    let proposals = service(&db, 5);
    let now = Utc::now();
    let made = proposals.create(draft(HOME, &owner), now).await.unwrap();
    assert_eq!(made.state, "pending");
    assert_eq!(made.note, "seen on a receipt");
    assert_eq!(made.origin, "mcp");
    assert_eq!(made.expires_at, now + Duration::days(14));
    assert_eq!(proposals.pending(HOME, now).await.unwrap(), 1);
    assert_eq!(proposals.pending(OTHER, now).await.unwrap(), 0);
    // Another budget's id names nothing here, and neither does a malformed one.
    assert!(proposals.find(OTHER, &made.id).await.unwrap().is_none());
    assert!(proposals.find(HOME, "no such id").await.unwrap().is_none());
    assert!(
        proposals
            .claim(OTHER, &made.id, &owner, now)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        !proposals
            .reject(OTHER, &made.id, &owner, now)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn proposals_a_budget_holds_no_more_pending_than_it_may() {
    let (_dir, db, owner) = database().await;
    let proposals = service(&db, 2);
    let now = Utc::now();
    proposals.create(draft(HOME, &owner), now).await.unwrap();
    let second = proposals.create(draft(HOME, &owner), now).await.unwrap();
    let refused = proposals.create(draft(HOME, &owner), now).await;
    assert!(matches!(refused, Err(ProposalError::TooMany(2))));
    // The other budget has its own allowance, and a decided one frees a place.
    proposals.create(draft(OTHER, &owner), now).await.unwrap();
    assert!(
        proposals
            .reject(HOME, &second.id, &owner, now)
            .await
            .unwrap()
    );
    proposals.create(draft(HOME, &owner), now).await.unwrap();
}

/// Twelve creates let go at once against a bound of three, on the server's four connections:
/// whatever order SQLite runs them in, three are stored and nine refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn proposals_creates_racing_at_the_bound_store_exactly_as_many_as_it_allows() {
    const RACERS: usize = 12;
    let (_dir, db, owner) = database().await;
    let proposals = service(&db, 3);
    let now = Utc::now();
    let start = Arc::new(Barrier::new(RACERS));
    let racers: Vec<_> = (0..RACERS)
        .map(|_| {
            let (proposals, start, owner) = (proposals.clone(), start.clone(), owner.clone());
            tokio::spawn(async move {
                start.wait().await;
                proposals.create(draft(HOME, &owner), now).await
            })
        })
        .collect();
    let mut stored = 0;
    for racer in racers {
        match racer.await.unwrap() {
            Ok(_) => stored += 1,
            Err(ProposalError::TooMany(3)) => {}
            Err(error) => panic!("a create failed otherwise: {error:?}"),
        }
    }
    assert_eq!(stored, 3);
    assert_eq!(proposals.pending(HOME, now).await.unwrap(), 3);
}

#[tokio::test]
async fn proposals_a_claim_is_taken_once_and_ends_applied_failed_or_waiting_again() {
    let (_dir, db, owner) = database().await;
    let proposals = service(&db, 10);
    let now = Utc::now();
    let made = proposals.create(draft(HOME, &owner), now).await.unwrap();
    let claimed = proposals.claim(HOME, &made.id, &owner, now).await.unwrap();
    let claimed = claimed.unwrap();
    assert_eq!(claimed.state, "approved");
    assert_eq!(claimed.decided_by.as_deref(), Some(owner.as_str()));
    // The second approval and a late rejection find nothing to take.
    assert!(
        proposals
            .claim(HOME, &made.id, &owner, now)
            .await
            .unwrap()
            .is_none()
    );
    assert!(!proposals.reject(HOME, &made.id, &owner, now).await.unwrap());

    // The budget moved: it waits again, with the new preview and nobody's decision on it.
    let moved = basis_of(&["b"]);
    let again = (r#"{"summary":"y"}"#, moved.as_str());
    proposals.revised(HOME, &made.id, again, now).await.unwrap();
    let waiting = proposals.find(HOME, &made.id).await.unwrap().unwrap();
    assert_eq!(
        (waiting.state.as_str(), waiting.basis.as_str()),
        ("pending", moved.as_str())
    );
    assert_eq!((waiting.decided_by, waiting.decided_at), (None, None));
    assert_eq!(waiting.revised_at, Some(now));

    proposals
        .claim(HOME, &made.id, &owner, now)
        .await
        .unwrap()
        .unwrap();
    proposals
        .applied(HOME, &made.id, Some(r#"{"type":"x"}"#))
        .await
        .unwrap();
    let done = proposals.find(HOME, &made.id).await.unwrap().unwrap();
    assert_eq!(
        (done.state.as_str(), done.undo.as_deref()),
        ("applied", Some(r#"{"type":"x"}"#))
    );
    // A settled proposal is not settled again.
    proposals.failed(HOME, &made.id, "late").await.unwrap();
    let still = proposals.find(HOME, &made.id).await.unwrap().unwrap();
    assert_eq!((still.state.as_str(), still.reason), ("applied", None));

    let other = proposals.create(draft(HOME, &owner), now).await.unwrap();
    proposals
        .claim(HOME, &other.id, &owner, now)
        .await
        .unwrap()
        .unwrap();
    proposals
        .failed(HOME, &other.id, "The category is gone")
        .await
        .unwrap();
    let failed = proposals.find(HOME, &other.id).await.unwrap().unwrap();
    assert_eq!(failed.state, "failed");
    assert_eq!(failed.reason.as_deref(), Some("The category is gone"));
}

#[tokio::test]
async fn proposals_upkeep_expires_what_waited_too_long_and_removes_old_ended_ones() {
    let (_dir, db, owner) = database().await;
    let proposals = service(&db, 10);
    let long_ago = Utc::now() - Duration::days(120);
    let old_rejected = proposals
        .create(draft(HOME, &owner), long_ago)
        .await
        .unwrap();
    assert!(
        proposals
            .reject(HOME, &old_rejected.id, &owner, long_ago)
            .await
            .unwrap()
    );
    let old_waiting = proposals
        .create(draft(HOME, &owner), long_ago)
        .await
        .unwrap();
    let now = Utc::now();
    let fresh = proposals.create(draft(HOME, &owner), now).await.unwrap();

    // Past its time it no longer counts or can be decided, even before upkeep says so.
    assert_eq!(proposals.pending(HOME, now).await.unwrap(), 1);
    assert!(
        proposals
            .claim(HOME, &old_waiting.id, &owner, now)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        !proposals
            .reject(HOME, &old_waiting.id, &owner, now)
            .await
            .unwrap()
    );

    let done = proposals.upkeep(now).await.unwrap();
    // The expired one is 120 days old too: it expires and goes in the same pass.
    assert_eq!((done.expired, done.removed), (1, 2));
    assert!(
        proposals
            .find(HOME, &old_rejected.id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(proposals.find(HOME, &fresh.id).await.unwrap().is_some());
    assert_eq!(
        proposals.upkeep(now).await.unwrap(),
        crate::Upkeep::default()
    );
}

#[tokio::test]
async fn proposals_recover_fails_what_a_stopped_server_left_claimed() {
    let (_dir, db, owner) = database().await;
    let proposals = service(&db, 10);
    let earlier = Utc::now() - Duration::minutes(5);
    let claimed = proposals
        .create(draft(HOME, &owner), earlier)
        .await
        .unwrap();
    proposals
        .claim(HOME, &claimed.id, &owner, earlier)
        .await
        .unwrap()
        .unwrap();
    let waiting = proposals
        .create(draft(HOME, &owner), earlier)
        .await
        .unwrap();

    assert_eq!(proposals.recover(Utc::now()).await.unwrap(), 1);
    let failed = proposals.find(HOME, &claimed.id).await.unwrap().unwrap();
    assert_eq!(failed.state, "failed");
    assert!(failed.reason.unwrap().starts_with("The server stopped"));
    let untouched = proposals.find(HOME, &waiting.id).await.unwrap().unwrap();
    assert_eq!(untouched.state, "pending");
}

#[tokio::test]
async fn proposals_pages_run_newest_first_by_state_without_gaps() {
    let (_dir, db, owner) = database().await;
    let proposals = service(&db, 50);
    let start = Utc::now() - Duration::hours(1);
    let mut ids = Vec::new();
    for index in 0..5 {
        let at = start + Duration::minutes(index);
        ids.push(proposals.create(draft(HOME, &owner), at).await.unwrap().id);
    }
    let now = Utc::now();
    assert!(proposals.reject(HOME, &ids[2], &owner, now).await.unwrap());

    let mut seen = Vec::new();
    let mut after = None;
    loop {
        let wanted = ProposalPage {
            state: Some(State::Pending),
            after,
            limit: 2,
            now: Utc::now(),
        };
        let mut rows = proposals.page(HOME, &wanted).await.unwrap();
        let more = rows.len() > 2;
        rows.truncate(2);
        after = rows.last().map(|row| (row.created_at, row.id.clone()));
        seen.extend(rows.into_iter().map(|row| row.id));
        if !more {
            break;
        }
    }
    let expected = [&ids[4], &ids[3], &ids[1], &ids[0]];
    assert_eq!(seen.iter().collect::<Vec<_>>(), expected);
    let all = ProposalPage {
        state: None,
        after: None,
        limit: 50,
        now: Utc::now(),
    };
    assert_eq!(proposals.page(HOME, &all).await.unwrap().len(), 5);
    assert!(proposals.page(OTHER, &all).await.unwrap().is_empty());
}
