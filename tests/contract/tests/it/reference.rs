//! ReferenceApi: with reference data off every read answers empty and every write is
//! refused; on, a pasted document is kept, listed, edited and asked about, a job over it ties
//! its lines to transactions and files proposals, and a key may read but not write.

use std::time::Duration;

use crate::common::{account, days_ago, entry, today};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    BackendError, BudgetApi, BudgetInput, CategoryApi, PageRequest, ProposalApi, ProposalOrigin,
    ReferenceApi, ReferenceContextInput, ReferenceJob, ReferenceJobInput, ReferenceJobState,
    ReferenceLifespan, ReferencePatch, ReferenceQuery, ReferenceRule, ReferenceState,
    ReferenceStoreInput, SettingsApi, TransactionApi,
};

const ON: &str = "[proposals]\nenabled = true\n[reference]\nenabled = true\n";

/// A server with reference data as `config` says, the owner's key and the owner signed in,
/// both with a new budget open. Every write is a person's, so they go through `person`.
async fn household(config: &'static str) -> (Household, Client, Client) {
    let household = Household::start_with(|_| config.to_owned()).await;
    let key = household.key("ada", false).await;
    let input = BudgetInput {
        name: "Home".to_owned(),
    };
    let budget = key.create_budget(input).await.unwrap();
    key.open_budget(&budget.id);
    let person = household.session("ada").await;
    person.open_budget(&budget.id);
    (household, key, person)
}

fn pasted(title: &str, text: String) -> ReferenceStoreInput {
    ReferenceStoreInput {
        title: title.to_owned(),
        text,
        context_terms: vec!["harbor".to_owned()],
        ..ReferenceStoreInput::default()
    }
}

/// The job's answer once it is no longer running; it runs after the start answers.
async fn finished(client: &Client, job: ReferenceJob) -> ReferenceJob {
    let mut found = job;
    for _ in 0..100 {
        if found.state != ReferenceJobState::Running {
            return found;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        found = client.reference_job(&found.id).await.unwrap();
    }
    panic!("the job is still running");
}

#[tokio::test]
async fn reference_off_reads_empty_and_refuses_writes() {
    let (_household, key, person) = household("").await;
    assert!(!key.about().await.unwrap().features.reference);
    let summary = key.reference_summary().await.unwrap();
    assert!(!summary.enabled && summary.total() == 0);
    assert_eq!(summary.max_pdf_bytes, 0);
    assert_eq!(
        person.reference_pdf_text(Vec::new()).await,
        Err(BackendError::FeatureDisabled)
    );
    let page = key.reference_page(ReferenceQuery::default(), PageRequest::first(10));
    let page = page.await.unwrap();
    assert!(page.items.is_empty() && page.next.is_none());
    let added = person
        .add_reference(pasted("Orders", "Hose".to_owned()))
        .await;
    assert_eq!(added, Err(BackendError::FeatureDisabled));
    assert_eq!(
        key.reference_document("ref-1").await,
        Err(BackendError::FeatureDisabled)
    );
}

#[tokio::test]
async fn reference_documents_are_kept_listed_edited_and_asked_about() {
    let (_household, key, person) = household(ON).await;
    assert!(key.about().await.unwrap().features.reference);
    assert_eq!(
        person.reference_pdf_text(Vec::new()).await,
        Err(BackendError::FeatureDisabled)
    );
    assert_eq!(
        key.reference_pdf_text(Vec::new()).await,
        Err(BackendError::Forbidden)
    );
    let added = person
        .add_reference(pasted(
            "Harbor orders",
            "Line one\r\n\r\nHarbor Books, two paperbacks".to_owned(),
        ))
        .await
        .unwrap();
    assert_eq!(added.text, "Line one\n\nHarbor Books, two paperbacks");
    assert_eq!(added.passages, 2);
    let refused = key.add_reference(pasted("Notes", "Hose".to_owned())).await;
    assert_eq!(refused, Err(BackendError::Forbidden));
    let summary = key.reference_summary().await.unwrap();
    assert_eq!((summary.enabled, summary.active), (true, 1));
    let query = ReferenceQuery {
        state: Some(ReferenceState::Active),
        search: "harbor".to_owned(),
    };
    let page = key.reference_page(query, PageRequest::first(10)).await;
    assert_eq!(page.unwrap().items[0].id, added.document.id);
    let patch = ReferencePatch {
        lifespan: Some(ReferenceLifespan::Forever),
        ..ReferencePatch::default()
    };
    let id = added.document.id.clone();
    let changed = person.update_reference(&id, patch).await.unwrap();
    assert_eq!(changed.document.lifespan, ReferenceLifespan::Forever);
    let asked = ReferenceContextInput {
        payee: "Harbor Books".to_owned(),
        amount: -1_840,
        date: today(&key),
    };
    let context = key.reference_context(asked).await.unwrap();
    assert_eq!(context.passages[0].title, "Harbor orders");
    person.delete_reference(&id).await.unwrap();
    assert_eq!(
        key.reference_document(&id).await,
        Err(BackendError::NotFound)
    );
}

#[tokio::test]
async fn reference_a_job_ties_lines_and_files_proposals() {
    let (_household, key, person) = household(ON).await;
    let checking = account(&key, "Checking", 100_000).await;
    let day = today(&key);
    let spent = entry(day, &checking.id, "Harbor Books", None, -1_840);
    let tx = key.create_transaction(spent).await.unwrap().id;
    let groups = key.category_groups().await.unwrap();
    let category = groups
        .iter()
        .filter(|group| !group.is_income)
        .flat_map(|group| group.categories.iter())
        .next()
        .unwrap()
        .id
        .clone();
    let text = format!("Orders\n\n{day} Atlas hardcover 18.40\n{day} Gift card 50.00");
    let added = person.add_reference(pasted("Orders", text)).await.unwrap();
    assert_eq!(added.entries, 2);
    let input = ReferenceJobInput {
        from: days_ago(&key, 7),
        to: day,
        account_id: None,
        include_categorized: false,
        use_model: false,
        rules: vec![ReferenceRule {
            contains: "hardcover".to_owned(),
            category_id: category.clone(),
        }],
    };
    let refused = key
        .start_reference_job(&added.document.id, input.clone())
        .await;
    assert_eq!(refused, Err(BackendError::Forbidden));
    let started = person.start_reference_job(&added.document.id, input.clone());
    let job = finished(&key, started.await.unwrap()).await;
    assert_eq!(job.state, ReferenceJobState::Done);
    assert_eq!(
        (job.counts.tied, job.counts.by_rule, job.counts.proposed),
        (1, 1, 1)
    );
    assert_eq!(job.results[0].transaction_id, tx);
    let proposal = key.proposal(&job.proposal_ids[0]).await.unwrap();
    assert_eq!(proposal.origin, ProposalOrigin::Reference);
    assert_eq!(proposal.origin_ref.as_deref(), Some(job.id.as_str()));
    let done = key.reference_document(&added.document.id).await.unwrap();
    assert_eq!(done.document.state, ReferenceState::Done);
    assert_eq!(done.jobs[0].id, job.id);
    let again = person.start_reference_job(&added.document.id, input).await;
    assert!(matches!(again, Err(BackendError::Conflict(_))));
}
