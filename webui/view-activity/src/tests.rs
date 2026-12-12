use std::rc::Rc;

use fgbudget_webui_hook_resource::PAGE_STEP;
use fgbudget_webui_model::{
    Activity, ActivityFilter, Backend, BackendError, Listing, Member, Role, read_listing,
};
use fgbudget_webui_model_fixture::FixtureBackend;
use serde_json::json;

use crate::words::{
    KIND_CHOICES, action_words, count_line, detail_words, headline, meta_line, narrowed,
    people_choices,
};

/// The newest `limit` entries `filter` lets through, a page at a time as the page reads them.
async fn listed(
    backend: Rc<dyn Backend>,
    filter: &ActivityFilter,
    limit: u32,
) -> Result<Listing<Activity>, BackendError> {
    read_listing(limit, |page| backend.activity_page(filter.clone(), page)).await
}

fn block<T>(future: impl Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match future.as_mut().poll(&mut context) {
        std::task::Poll::Ready(value) => value,
        std::task::Poll::Pending => panic!("the fixture answers at once"),
    }
}

fn entry(actor: &str, user: Option<&str>, action: &str) -> Activity {
    Activity {
        id: 7,
        at: 0,
        actor: actor.into(),
        user: user.map(str::to_owned),
        action: action.into(),
        subject: "proposal-3".into(),
        detail: Some(json!({ "kind": "set_category", "affected": 3 })),
    }
}

#[test]
fn activity_an_entry_says_who_did_what_and_from_where_in_plain_words() {
    let made = entry("api_key", Some("Sam"), "proposal.created");
    assert_eq!(headline(&made), "Sam proposed a change");
    assert_eq!(meta_line(&made), "API key · Set category, 3 rows");
    let mut alone = entry("server", None, "proposal.failed");
    alone.detail = None;
    assert_eq!(
        headline(&alone),
        "The server approved a proposal that could not be applied"
    );
    assert_eq!(meta_line(&alone), "Server");
    let unknown = entry("mcp", None, "budget.copied");
    assert_eq!(headline(&unknown), "Someone budget.copied");
    assert_eq!(meta_line(&unknown), "Connected tool · Set category, 3 rows");
    assert_eq!(
        detail_words(Some(&json!({ "affected": 1 }))).as_deref(),
        Some("1 row")
    );
    assert_eq!(detail_words(Some(&json!({}))), None);
    // Every kind the filter offers has its own words.
    for (code, _) in KIND_CHOICES.iter().skip(1) {
        assert_ne!(action_words(code), *code);
    }
}

#[test]
fn activity_a_recurring_entry_names_the_item_or_counts_the_suggestions() {
    let mut added = entry("person", Some("Alex"), "recurring.added");
    added.detail = Some(json!({ "count": 1 }));
    assert_eq!(headline(&added), "Alex added a recurring item");
    assert_eq!(meta_line(&added), "In the app");
    let mut confirmed = entry("api_key", Some("Sam"), "recurring.confirmed");
    confirmed.detail = Some(json!({ "count": 2 }));
    assert_eq!(headline(&confirmed), "Sam confirmed recurring suggestions");
    assert_eq!(meta_line(&confirmed), "API key · 2 suggestions");
    let mut undone = entry("person", Some("Alex"), "recurring.undone");
    undone.detail = Some(json!({ "count": 1 }));
    assert_eq!(meta_line(&undone), "In the app · 1 suggestion");
    // The fixture's log holds each recurring code, and the page has words for all of them.
    let backend: Rc<dyn Backend> = Rc::new(FixtureBackend::default());
    let whole = block(listed(backend, &ActivityFilter::default(), PAGE_STEP * 2)).unwrap();
    let mut codes: Vec<&str> = whole
        .items
        .iter()
        .map(|entry| entry.action.as_str())
        .filter(|code| code.starts_with("recurring."))
        .collect();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), 6, "{codes:?}");
    assert!(codes.iter().all(|code| action_words(code) != *code));
}

#[test]
fn activity_the_filters_send_codes_and_ids_and_a_blank_narrows_nothing() {
    assert_eq!(narrowed("", ""), ActivityFilter::default());
    let picked = narrowed("proposal.applied", "user-alex");
    assert_eq!(picked.action.as_deref(), Some("proposal.applied"));
    assert_eq!(picked.user_id.as_deref(), Some("user-alex"));
    let alex = Member {
        user_id: "user-alex".into(),
        display_name: "Alex".into(),
        role: Role::Member,
        is_you: false,
    };
    let people = people_choices(&[alex]);
    assert_eq!(people[0], (String::new(), "Everyone".to_owned()));
    assert_eq!(people[1], ("user-alex".to_owned(), "Alex".to_owned()));
    assert_eq!(count_line(50, true), "The newest 50");
    assert_eq!(count_line(1, false), "1 entry");
    assert_eq!(count_line(12, false), "12 entries");
}

#[test]
fn activity_the_list_reads_a_step_and_then_the_rest() {
    let backend: Rc<dyn Backend> = Rc::new(FixtureBackend::default());
    let first = block(listed(
        backend.clone(),
        &ActivityFilter::default(),
        PAGE_STEP,
    ))
    .unwrap();
    assert_eq!(first.items.len(), PAGE_STEP as usize);
    assert!(first.has_more);
    let whole = block(listed(
        backend.clone(),
        &ActivityFilter::default(),
        PAGE_STEP * 2,
    ))
    .unwrap();
    assert!(whole.items.len() > first.items.len() && !whole.has_more);
    let rejected = narrowed("proposal.rejected", "");
    let few = block(listed(backend, &rejected, PAGE_STEP)).unwrap();
    assert!(!few.items.is_empty() && !few.has_more);
    assert!(
        few.items
            .iter()
            .all(|entry| entry.action == "proposal.rejected")
    );
}

#[test]
fn activity_a_tool_call_names_the_tool_and_how_it_ended() {
    let mut read = entry("mcp", Some("Sam"), "tool.called");
    read.detail = Some(json!({"tool": "list_accounts", "class": "read", "outcome": "done"}));
    assert_eq!(headline(&read), "Sam used a tool");
    assert_eq!(meta_line(&read), "Connected tool · List accounts");
    let mut refused = entry("assistant", Some("Alex"), "tool.called");
    refused.detail = Some(json!({"tool": "propose_set_category", "class": "propose",
        "outcome": "refused", "reason": "unauthorized"}));
    assert_eq!(
        meta_line(&refused),
        "Assistant · Propose set category, refused"
    );
    // The fixture's log starts with a connected tool's calls.
    let backend: Rc<dyn Backend> = Rc::new(FixtureBackend::default());
    let first = block(listed(backend, &narrowed("tool.called", ""), PAGE_STEP)).unwrap();
    let lines: Vec<String> = first.items.iter().map(meta_line).collect();
    assert_eq!(
        lines,
        [
            "Connected tool · Propose set category, refused",
            "Connected tool · List accounts"
        ]
    );
}
