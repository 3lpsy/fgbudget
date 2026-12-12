use chrono::{DateTime, Duration, NaiveDate, Utc};
use fgbudget_orm::DbConnection;
use fgbudget_orm::user::Role;
use fgbudget_queries::{NewFile, NewUser, insert_file, insert_user};

use crate::{
    ContextSettings, ContextSource, DecidedBy, DocumentEdit, DocumentPage, DocumentState, Finished,
    JobCounts, JobFailure, JobResult, JobScope, JobState, Lifespan, NewDocument, NewJob,
    NumericDates, Passage, Query, ReferenceError, Shelf, Source, best, clean_file_name,
    clean_terms, clean_text, clean_title, count_documents, delete_document, document_jobs,
    fail_job, find_document, find_job, finish_job, insert_document, insert_job, interrupt_job,
    interrupt_running, page_documents, passages, prune_documents, update_document,
};

const HOME: &str = "budget-harbor";
const OTHER: &str = "budget-meadow";

async fn database() -> (tempfile::TempDir, DbConnection) {
    let dir = tempfile::tempdir().expect("a directory");
    let db = fgbudget_migrations::connect(&dir.path().join("server.db"))
        .await
        .expect("migrated");
    let owner = NewUser {
        user_name: "invented-owner".to_owned(),
        display_name: None,
        role: Role::Admin,
        enabled: true,
        is_owner: true,
    };
    let owner = insert_user(&db, owner).await.expect("a user");
    for id in [HOME, OTHER] {
        let file = NewFile {
            id: id.to_owned(),
            group_id: format!("group-{id}"),
            sync_version: Some(2),
            name: "Invented".to_owned(),
            owner_id: owner.id.clone(),
        };
        insert_file(&db, file).await.expect("a file");
    }
    (dir, db)
}

fn at(minutes: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_773_000_000, 0).unwrap_or_default() + Duration::minutes(minutes)
}

fn day(text: &str) -> NaiveDate {
    text.parse().expect("a day")
}

fn document(title: &str, text: &str, lifespan: Lifespan, terms: &[&str]) -> NewDocument {
    NewDocument {
        title: title.to_owned(),
        source: Source::Paste,
        file_name: None,
        text: clean_text(text, 10_000).expect("clean"),
        lifespan,
        context_terms: terms.iter().map(|term| (*term).to_owned()).collect(),
        created_by: None,
    }
}

fn scope() -> JobScope {
    JobScope {
        from: day("2026-10-01"),
        to: day("2026-10-31"),
        account_id: None,
        include_categorized: false,
        use_model: false,
    }
}

#[test]
fn text_is_cleaned_and_bounded_never_cut() {
    let cleaned = clean_text(" a\r\nb\u{0007}c\u{200B}\td\re \n", 100).expect("clean");
    assert_eq!(cleaned.text, "a\nbc\td\ne");
    assert_eq!((cleaned.chars, cleaned.lines), (8, 3));
    assert!(matches!(
        clean_text("  \n\t", 100),
        Err(ReferenceError::Invalid(_))
    ));
    assert!(matches!(
        clean_text("abcdef", 5),
        Err(ReferenceError::TooLong(5))
    ));
    assert_eq!(
        clean_title(" Orders\nfrom autumn ").expect("a title"),
        "Orders from autumn"
    );
    assert!(clean_title(" \u{0007} ").is_err());
}

#[test]
fn only_text_files_and_bounded_terms_are_taken() {
    assert_eq!(clean_file_name("orders.CSV").expect("csv"), "orders.CSV");
    assert!(clean_file_name("statement.pdf").is_err());
    assert!(clean_file_name("notes").is_err());
    let terms = ["Harbor", "harbor", "Corner Shop"].map(str::to_owned);
    assert_eq!(
        clean_terms(&terms).expect("terms"),
        ["harbor", "corner shop"]
    );
    assert!(clean_terms(&["x".to_owned()]).is_err());
    assert!(clean_terms(&vec!["term".to_owned(); 11]).is_err());
}

#[test]
fn lifespans_parse_and_states_follow_the_day() {
    let today = day("2026-11-10");
    assert_eq!(
        Lifespan::parse("job", None, today).ok(),
        Some(Lifespan::Job)
    );
    assert!(Lifespan::parse("until", Some(day("2026-11-09")), today).is_err());
    assert!(Lifespan::parse("until", None, today).is_err());
    assert!(Lifespan::parse("forever", Some(today), today).is_err());
    assert!(Lifespan::parse("always", None, today).is_err());
    let until = |text: &str| Lifespan::Until(day(text));
    assert_eq!(
        DocumentState::of(until("2026-11-20"), false, today, 3),
        DocumentState::Active
    );
    assert_eq!(
        DocumentState::of(until("2026-11-13"), false, today, 3),
        DocumentState::Expiring
    );
    assert_eq!(
        DocumentState::of(until("2026-11-10"), false, today, 3),
        DocumentState::Expiring
    );
    assert_eq!(
        DocumentState::of(until("2026-11-09"), false, today, 3),
        DocumentState::Stale
    );
    assert_eq!(
        DocumentState::of(Lifespan::Job, true, today, 3),
        DocumentState::Done
    );
    assert_eq!(
        DocumentState::of(Lifespan::Forever, true, today, 3),
        DocumentState::Active
    );
    assert!(!DocumentState::Stale.is_used() && DocumentState::Expiring.is_used());
}

#[test]
fn passages_group_lines_and_the_best_fit_the_budget() {
    let long = "x".repeat(450);
    let text = format!("one\ntwo\n\nthree\n{long}\nfour");
    let found = passages(&text);
    assert_eq!(found.len(), 4);
    assert_eq!(found[0], "one\ntwo");
    assert_eq!(found[2].chars().count(), 400);
    let rows = [
        "2026-10-03 Corner Shop garden hose 18.40".to_owned(),
        "2026-10-03 Harbor Books atlas 18.40".to_owned(),
        "2026-10-09 Harbor Books novel 7.25".to_owned(),
        "nothing shared".to_owned(),
    ];
    let dates = NumericDates::from_actual("MM/dd/yyyy");
    let query = Query::new("HARBOR BOOKS #12", Some(-1_840), day("2026-10-03"), dates);
    assert_eq!(query.score(&rows[1]), 6);
    let split: Vec<Passage> = rows
        .iter()
        .map(|row| Passage::new(row.clone(), dates))
        .collect();
    assert_eq!(
        best(&split, &query, 1_000),
        [rows[1].as_str(), rows[0].as_str(), rows[2].as_str()]
    );
    assert_eq!(best(&split, &query, 40), [rows[1].as_str()]);
    assert!(best(&split[3..], &query, 1_000).is_empty());
    let whole = Query::new("Meadow Farm", Some(2_000), day("2026-10-05"), dates);
    assert_eq!(whole.score("paid 20 on 10/5/2026"), 4);
}

#[test]
fn a_passage_scores_the_budget_formatted_day_once() {
    for (format, matching, swapped) in [
        ("MM/dd/yyyy", "3/9/2026", "9/3/2026"),
        ("dd/MM/yyyy", "09/03/2026", "03/09/2026"),
        ("MM.dd.yyyy", "3.9.2026", "9.3.2026"),
        ("dd.MM.yyyy", "09.03.2026", "03.09.2026"),
        ("dd-MM-yyyy", "09-03-2026", "03-09-2026"),
        ("yyyy-MM-dd", "2026-03-09", "2026-09-03"),
    ] {
        let query = Query::new(
            "",
            None,
            day("2026-03-09"),
            NumericDates::from_actual(format),
        );
        assert_eq!(query.score(matching), 2);
        assert_eq!(query.score(swapped), 0);
        assert_eq!(query.score(&format!("{matching} 2026-03-09")), 2);
    }
}

#[tokio::test]
async fn documents_are_kept_paged_by_state_and_bounded() {
    let (_dir, db) = database().await;
    let today = day("2026-11-10");
    let kinds = [
        ("Forever", Lifespan::Forever),
        ("Soon", Lifespan::Until(day("2026-11-12"))),
        ("Later", Lifespan::Until(day("2026-12-31"))),
        ("Once", Lifespan::Job),
    ];
    let mut ids = Vec::new();
    for (minutes, (title, lifespan)) in (0..).zip(kinds) {
        let new = document(title, "Some text", lifespan, &[]);
        let kept = insert_document(&db, HOME, new, 5, at(minutes))
            .await
            .expect("kept");
        ids.push(kept.id);
    }
    let one_more = insert_document(
        &db,
        HOME,
        document("Fifth", "x", Lifespan::Job, &[]),
        5,
        at(9),
    );
    assert!(one_more.await.is_ok());
    let refused = insert_document(
        &db,
        HOME,
        document("Sixth", "x", Lifespan::Job, &[]),
        5,
        at(10),
    );
    assert!(matches!(refused.await, Err(ReferenceError::TooMany(5))));
    let page = |state, after, limit| DocumentPage {
        state,
        search: None,
        after,
        limit,
        today,
        expiring_days: 3,
    };
    let wanted = page(Some(DocumentState::Expiring), None, 10);
    let expiring = page_documents(&db, HOME, &wanted).await.expect("a page");
    assert_eq!(
        expiring
            .iter()
            .map(|doc| doc.title.as_str())
            .collect::<Vec<_>>(),
        ["Soon"]
    );
    assert!(expiring[0].text.is_empty(), "a page reads no text");
    let wanted = page(Some(DocumentState::Active), None, 10);
    let titles: Vec<String> = page_documents(&db, HOME, &wanted)
        .await
        .expect("a page")
        .into_iter()
        .map(|doc| doc.title)
        .collect();
    assert_eq!(titles, ["Fifth", "Once", "Later", "Forever"]);
    let first = page_documents(&db, HOME, &page(None, None, 2))
        .await
        .expect("a page");
    assert_eq!(first.len(), 3, "one past the page");
    let after = Some((first[1].created_at, first[1].id.clone()));
    let rest = page_documents(&db, HOME, &page(None, after, 10))
        .await
        .expect("a page");
    assert_eq!(rest.len(), 3);
    assert!(
        page_documents(&db, OTHER, &page(None, None, 10))
            .await
            .expect("a page")
            .is_empty()
    );
    let searched = DocumentPage {
        search: Some("LAT".to_owned()),
        ..page(None, None, 10)
    };
    assert_eq!(
        page_documents(&db, HOME, &searched)
            .await
            .expect("a page")
            .len(),
        1
    );
    let counts = count_documents(&db, HOME, today, 3).await.expect("counts");
    assert_eq!(
        (counts.active, counts.expiring, counts.stale, counts.done),
        (4, 1, 0, 0)
    );
    let found = find_document(&db, HOME, &ids[0])
        .await
        .expect("read")
        .expect("found");
    assert_eq!(found.text, "Some text");
    assert!(
        find_document(&db, OTHER, &ids[0])
            .await
            .expect("read")
            .is_none()
    );
    assert!(delete_document(&db, HOME, &ids[0]).await.expect("deleted"));
    assert!(!delete_document(&db, HOME, &ids[0]).await.expect("gone"));
}

#[tokio::test]
async fn a_job_whose_run_ended_unrecorded_is_interrupted_and_frees_its_budget() {
    let (_dir, db) = database().await;
    let kept = insert_document(
        &db,
        HOME,
        document("Kept", "x", Lifespan::Forever, &[]),
        50,
        at(0),
    );
    let kept = kept.await.expect("kept");
    let new = || NewJob {
        document_id: kept.id.clone(),
        scope: scope(),
        rules: Vec::new(),
        created_by: None,
    };
    let left = insert_job(&db, HOME, new(), at(1))
        .await
        .expect("stored")
        .expect("started");
    assert!(
        interrupt_job(&db, HOME, &left.id, at(2))
            .await
            .expect("marked")
    );
    let read = find_job(&db, HOME, &left.id)
        .await
        .expect("read")
        .expect("found");
    assert_eq!(
        (read.state, read.failure),
        (JobState::Failed, Some(JobFailure::Interrupted))
    );

    // The budget takes a new job, and one that ended as it should keeps its end.
    let next = insert_job(&db, HOME, new(), at(3))
        .await
        .expect("stored")
        .expect("started");
    let finished = Finished {
        counts: JobCounts::default(),
        proposal_ids: Vec::new(),
        results: Vec::new(),
    };
    finish_job(&db, HOME, &next.id, finished, at(4))
        .await
        .expect("finished");
    assert!(
        !interrupt_job(&db, HOME, &next.id, at(5))
            .await
            .expect("read")
    );
    let read = find_job(&db, HOME, &next.id)
        .await
        .expect("read")
        .expect("found");
    assert_eq!(read.state, JobState::Done);
}

#[tokio::test]
async fn a_finished_job_makes_a_one_job_document_done_until_a_new_lifespan() {
    let (_dir, db) = database().await;
    let once = insert_document(
        &db,
        HOME,
        document("Once", "x", Lifespan::Job, &[]),
        50,
        at(0),
    );
    let once = once.await.expect("kept");
    let new = |id: &str| NewJob {
        document_id: id.to_owned(),
        scope: scope(),
        rules: Vec::new(),
        created_by: None,
    };
    let job = insert_job(&db, HOME, new(&once.id), at(1))
        .await
        .expect("stored")
        .expect("started");
    assert_eq!(job.state, JobState::Running);
    assert!(
        insert_job(&db, HOME, new(&once.id), at(2))
            .await
            .expect("read")
            .is_none()
    );
    let result = JobResult {
        transaction_id: "tx-1".to_owned(),
        entry: Some("y".repeat(300)),
        category_id: "cat-1".to_owned(),
        decided_by: DecidedBy::Rule,
        is_proposed: true,
    };
    let finished = Finished {
        counts: JobCounts {
            proposed: 1,
            ..JobCounts::default()
        },
        proposal_ids: vec!["proposal-1".to_owned()],
        results: vec![result; 250],
    };
    finish_job(&db, HOME, &job.id, finished, at(3))
        .await
        .expect("finished");
    let read = find_job(&db, HOME, &job.id)
        .await
        .expect("read")
        .expect("found");
    assert_eq!(
        (read.state, read.counts.proposed, read.results.len()),
        (JobState::Done, 1, 200)
    );
    assert_eq!(read.results[0].entry.as_deref().map(str::len), Some(200));
    let today = day("2026-11-10");
    let done = find_document(&db, HOME, &once.id)
        .await
        .expect("read")
        .expect("found");
    assert_eq!(done.state(today, 3), DocumentState::Done);
    let edit = DocumentEdit {
        lifespan: Some(Lifespan::Forever),
        ..DocumentEdit::default()
    };
    let again = update_document(&db, HOME, &once.id, edit, at(4))
        .await
        .expect("edited");
    assert_eq!(again.expect("found").state(today, 3), DocumentState::Active);
    let second = insert_job(&db, HOME, new(&once.id), at(5))
        .await
        .expect("stored")
        .expect("started");
    fail_job(
        &db,
        HOME,
        &second.id,
        JobFailure::Budget,
        JobCounts::default(),
        at(6),
    )
    .await
    .expect("failed");
    let third = insert_job(&db, HOME, new(&once.id), at(7))
        .await
        .expect("stored")
        .expect("started");
    assert_eq!(interrupt_running(&db, at(8)).await.expect("interrupted"), 1);
    let third = find_job(&db, HOME, &third.id)
        .await
        .expect("read")
        .expect("found");
    assert_eq!(third.failure, Some(JobFailure::Interrupted));
    assert_eq!(
        document_jobs(&db, HOME, &once.id)
            .await
            .expect("listed")
            .len(),
        3
    );
}

#[tokio::test]
async fn retention_deletes_only_long_unused_documents_with_their_jobs() {
    let (_dir, db) = database().await;
    let old = Lifespan::Until(day("2026-09-01"));
    let kept = Lifespan::Until(day("2026-10-20"));
    let stale = insert_document(&db, HOME, document("Old", "x", old, &[]), 50, at(0))
        .await
        .expect("kept");
    insert_document(&db, HOME, document("Recent", "x", kept, &[]), 50, at(0))
        .await
        .expect("kept");
    insert_document(
        &db,
        HOME,
        document("Always", "x", Lifespan::Forever, &[]),
        50,
        at(0),
    )
    .await
    .expect("kept");
    let new = NewJob {
        document_id: stale.id.clone(),
        scope: scope(),
        rules: Vec::new(),
        created_by: None,
    };
    insert_job(&db, HOME, new, at(1)).await.expect("stored");
    let gone = prune_documents(&db, day("2026-11-10"), at(0), 30)
        .await
        .expect("pruned");
    assert_eq!(gone, 1);
    assert!(
        find_document(&db, HOME, &stale.id)
            .await
            .expect("read")
            .is_none()
    );
    assert_eq!(
        count_documents(&db, HOME, day("2026-11-10"), 3)
            .await
            .expect("counts")
            .stale,
        1
    );
}

#[tokio::test]
async fn a_shelf_reads_used_documents_whose_terms_name_the_payee() {
    let (_dir, db) = database().await;
    let today = day("2026-11-10");
    let orders = "2026-11-02 atlas 18.40\n\n2026-11-04 novel 7.25";
    let kinds = [
        ("Books", orders, Lifespan::Forever, &["harbor"][..]),
        (
            "Gone",
            "2026-11-02 18.40 stale",
            Lifespan::Until(day("2026-11-01")),
            &["harbor"][..],
        ),
        (
            "Untagged",
            "2026-11-02 18.40 untagged",
            Lifespan::Forever,
            &[][..],
        ),
        (
            "Garden",
            "2026-11-02 18.40 hose",
            Lifespan::Forever,
            &["corner"][..],
        ),
    ];
    for (title, text, lifespan, terms) in kinds {
        insert_document(&db, HOME, document(title, text, lifespan, terms), 50, at(0))
            .await
            .expect("kept");
    }
    let settings = ContextSettings {
        context_chars: 1_500,
        expiring_days: 3,
        dates: Default::default(),
    };
    assert!(
        ContextSource::new(
            db.clone(),
            ContextSettings {
                context_chars: 0,
                ..settings
            }
        )
        .is_none()
    );
    let source = ContextSource::new(db.clone(), settings).expect("on");
    let question = |payee: &str| crate::Lookup {
        payee: payee.to_owned(),
        amount: Some(-1840),
        date: day("2026-11-02"),
    };
    let lookup = [
        question("HARBOR BOOKS"),
        question("Corner"),
        question("Elsewhere"),
    ];
    let selected = source
        .select(HOME, today, settings.dates, &lookup)
        .await
        .expect("selected");
    let lines = &selected[0];
    let texts: Vec<_> = lines.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(texts, ["2026-11-02 atlas 18.40"]);
    assert_eq!(selected[1][0].title, "Garden");
    assert!(selected[2].is_empty());
    assert!(
        source
            .select(OTHER, today, settings.dates, &lookup)
            .await
            .expect("other file")
            .iter()
            .all(Vec::is_empty)
    );
    let books = find_document(&db, HOME, &lines[0].document_id)
        .await
        .expect("read")
        .expect("found");
    let single = Shelf::single(&books, 30, settings.dates);
    assert_eq!(
        single
            .lines_for("Harbor Books", Some(-725), day("2026-11-04"))
            .len(),
        1
    );
}

#[tokio::test]
async fn a_large_shared_merchant_library_observes_edits_and_deletions() {
    let (_dir, db) = database().await;
    let today = day("2026-11-10");
    let mut texts = String::new();
    for i in 0..300 {
        texts.push_str(&format!("harbor ordinary line {i:03}\n\n"));
    }
    for i in 0..90 {
        let doc = document(
            &format!("Orders {i}"),
            &texts,
            Lifespan::Forever,
            &["harbor"],
        );
        insert_document(&db, HOME, doc, 100, at(0)).await.unwrap();
    }
    let target = document(
        "Receipt",
        "harbor 42.00 2026-11-10",
        Lifespan::Forever,
        &["harbor"],
    );
    let id = insert_document(&db, HOME, target, 100, at(0))
        .await
        .unwrap()
        .id;
    let dates = NumericDates::default();
    let source = ContextSource::new(
        db.clone(),
        ContextSettings {
            context_chars: 25,
            expiring_days: 3,
            dates,
        },
    )
    .unwrap();
    let asks = vec![
        crate::Lookup {
            payee: "Harbor".to_owned(),
            amount: Some(-4200),
            date: today,
        };
        5
    ];
    let picked = source.select(HOME, today, dates, &asks).await.unwrap();
    assert!(
        picked
            .iter()
            .all(|p| p.len() == 1 && p[0].document_id == id)
    );
    let edit = DocumentEdit {
        text: Some(clean_text("harbor 42.00 new", 100).unwrap()),
        ..Default::default()
    };
    update_document(&db, HOME, &id, edit, at(1)).await.unwrap();
    let edited = source.select(HOME, today, dates, &asks[..1]).await.unwrap();
    assert_eq!(edited[0][0].text, "harbor 42.00 new");
    delete_document(&db, HOME, &id).await.unwrap();
    let after = source.select(HOME, today, dates, &asks[..1]).await.unwrap();
    assert!(after[0][0].text.contains("ordinary line"));
}
