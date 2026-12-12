//! The activity log through the client: what a proposal's making and deciding leaves, newest
//! first by cursor, narrowed by action code and by user, and a malformed filter refused.
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    Activity, ActivityFilter, BackendError, BudgetApi, BudgetInput, CategoryApi, PageApi,
    PageRequest, ProposalAction, ProposalApi, ProposalInput, SettingsApi,
};

/// A server with proposals on; the owner's key proposes and the same person signed in decides.
async fn desk() -> (Household, Client, Client) {
    let household = Household::start_with(|_| "[proposals]\nenabled = true\n".to_owned()).await;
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

async fn proposed(client: &Client, name: &str) -> String {
    let groups = client.category_groups().await.unwrap();
    let group = groups.into_iter().find(|group| !group.is_income).unwrap();
    let action = ProposalAction::CreateCategory {
        group_id: group.id,
        name: name.to_owned(),
    };
    let input = ProposalInput {
        action,
        note: String::new(),
    };
    client.propose(input).await.unwrap().id
}

async fn whole(client: &Client, filter: ActivityFilter) -> Vec<Activity> {
    let mut items = Vec::new();
    let mut request = Some(PageRequest::first(2));
    while let Some(asked) = request {
        let page = client
            .activity_page(filter.clone(), asked.clone())
            .await
            .unwrap();
        request = asked.following(&page);
        items.extend(page.items);
    }
    items
}

fn actions(entries: &[Activity]) -> Vec<(&str, &str)> {
    entries
        .iter()
        .map(|entry| (entry.action.as_str(), entry.subject.as_str()))
        .collect()
}

#[tokio::test]
async fn activity_lists_what_proposals_did_and_narrows_by_action_and_user() {
    let (_household, key, person) = desk().await;
    let garden = proposed(&key, "Garden").await;
    let books = proposed(&key, "Books").await;
    person.approve_proposal(&garden, None).await.unwrap();
    person.reject_proposal(&books).await.unwrap();

    let all = whole(&person, ActivityFilter::default()).await;
    let expected = [
        ("proposal.rejected", books.as_str()),
        ("proposal.applied", garden.as_str()),
        ("proposal.created", books.as_str()),
        ("proposal.created", garden.as_str()),
    ];
    assert_eq!(actions(&all), expected, "newest first, two at a time");
    assert!(all.iter().all(|entry| entry.user.is_some()));
    assert_eq!(all[3].actor, "api_key");
    assert_eq!(all[0].actor, "person");

    let applied = ActivityFilter {
        action: Some("proposal.applied".to_owned()),
        user_id: None,
    };
    let applied = whole(&person, applied).await;
    assert_eq!(actions(&applied), [("proposal.applied", garden.as_str())]);
    let ada = person.members().await.unwrap().remove(0).user_id;
    let theirs = ActivityFilter {
        action: None,
        user_id: Some(ada),
    };
    assert_eq!(whole(&person, theirs).await, all, "ada did all of it");
    let nobody = ActivityFilter {
        action: None,
        user_id: Some("no-such-user".to_owned()),
    };
    assert!(whole(&person, nobody).await.is_empty());

    for bad in [
        ActivityFilter {
            action: Some("two words".to_owned()),
            user_id: None,
        },
        ActivityFilter {
            action: None,
            user_id: Some("not/an/id".to_owned()),
        },
    ] {
        let refused = person
            .activity_page(bad.clone(), PageRequest::first(2))
            .await;
        assert!(matches!(refused, Err(BackendError::Invalid(_))), "{bad:?}");
    }
}
