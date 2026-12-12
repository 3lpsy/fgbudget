use fgbudget_webui_model::{
    Date, ReferenceCounts, ReferenceDocument, ReferenceLifespan, ReferenceSource, ReferenceState,
};

use crate::draft::{DocumentDraft, is_text_file};
use crate::job_draft::{JobDraft, RuleDraft};
use crate::words::{count_line, document_line, outcome_line};

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

fn kept(lifespan: ReferenceLifespan, state: ReferenceState) -> ReferenceDocument {
    ReferenceDocument {
        id: "ref-1".into(),
        title: "Orders".into(),
        source: ReferenceSource::Paste,
        file_name: None,
        chars: 1_204,
        lines: 3,
        lifespan,
        until: None,
        state,
        context_terms: vec!["parcelbay".into()],
        created_at: "2026-11-10T08:30:00Z".into(),
        updated_at: "2026-11-10T08:30:00Z".into(),
        done_at: None,
    }
}

#[test]
fn words_say_sizes_and_outcomes() {
    let document = kept(ReferenceLifespan::Job, ReferenceState::Active);
    assert_eq!(document_line(&document), "1,204 characters · For one job");
    assert_eq!(count_line(1, false), "1 document");
    assert_eq!(count_line(50, true), "The first 50");
    let counts = ReferenceCounts {
        entries: 3,
        tied: 2,
        proposed: 1,
        ..ReferenceCounts::default()
    };
    assert_eq!(
        outcome_line(&counts),
        "2 of 3 lines tied · 1 change proposed"
    );
}

#[test]
fn a_new_document_is_checked_before_it_is_sent() {
    let today = day("2026-11-16");
    let mut draft = DocumentDraft {
        title: "  Orders ".into(),
        text: "2026-11-15 Hose 7.25\n".into(),
        terms: "Parcelbay, , corner garden".into(),
        ..DocumentDraft::default()
    };
    let input = draft.input(today, 100).unwrap();
    assert_eq!(input.title, "Orders");
    assert_eq!(input.source, ReferenceSource::Paste);
    assert_eq!(input.context_terms, ["Parcelbay", "corner garden"]);
    assert!(input.until.is_none());
    assert!(draft.input(today, 5).is_err());
    draft.lifespan = ReferenceLifespan::Until;
    draft.until = "2026-11-01".into();
    assert!(draft.input(today, 100).is_err());
    draft.until = "2026-12-01".into();
    assert_eq!(
        draft.input(today, 100).unwrap().until,
        Some(day("2026-12-01"))
    );
    draft.file_name = Some("orders.csv".into());
    assert_eq!(
        draft.input(today, 100).unwrap().source,
        ReferenceSource::Upload
    );
    draft.terms = "a".into();
    assert!(draft.input(today, 100).is_err());
    assert!(is_text_file("Orders.CSV") && !is_text_file("orders.pdf"));
}

#[test]
fn an_edit_sends_a_lifespan_only_when_it_renews_the_document() {
    let today = day("2026-11-16");
    let used = kept(ReferenceLifespan::Job, ReferenceState::Active);
    let draft = DocumentDraft::of(&used);
    let patch = draft.patch(&used, today).unwrap();
    assert!(patch.lifespan.is_none() && patch.until.is_none());
    assert_eq!(
        patch.context_terms.as_deref(),
        Some(&["parcelbay".to_owned()][..])
    );
    let done = kept(ReferenceLifespan::Job, ReferenceState::Done);
    let patch = DocumentDraft::of(&done).patch(&done, today).unwrap();
    assert_eq!(patch.lifespan, Some(ReferenceLifespan::Job));
    let forever = DocumentDraft {
        lifespan: ReferenceLifespan::Forever,
        ..DocumentDraft::of(&used)
    };
    let patch = forever.patch(&used, today).unwrap();
    assert_eq!(patch.lifespan, Some(ReferenceLifespan::Forever));
}

#[test]
fn a_job_is_checked_and_blank_rules_are_left_out() {
    let today = day("2026-11-16");
    let mut draft = JobDraft::new(today, true);
    assert_eq!(draft.from, "2026-10-17");
    draft.rules = vec![
        RuleDraft::default(),
        RuleDraft {
            contains: " board game ".into(),
            category_id: "cat-hobbies".into(),
        },
    ];
    let input = draft.input().unwrap();
    assert_eq!(input.rules.len(), 1);
    assert_eq!(input.rules[0].contains, "board game");
    assert!(input.account_id.is_none() && input.use_model);
    draft.rules[0].contains = "hose".into();
    assert!(draft.input().is_err());
    draft.rules.remove(0);
    draft.from = "2025-01-01".into();
    assert!(draft.input().is_err());
    draft.from = "2026-11-20".into();
    assert!(draft.input().is_err());
}
