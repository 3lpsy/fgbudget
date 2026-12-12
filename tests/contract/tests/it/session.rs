//! SessionApi and BudgetApi: who is asking, their budgets, sign-in and sign-out.
use fgbudget_contract::Household;
use fgbudget_webui_model::{
    AccountApi, AccountInput, AccountKind, BackendError, BudgetApi, BudgetInput, PayeeApi,
    PayeeInput, SessionApi,
};

/// A budget file id nobody has.
const NO_SUCH_BUDGET: &str = "4f0c2a9e-7b1d-4c3a-9e5f-0a1b2c3d4e11";

fn named(name: &str) -> BudgetInput {
    BudgetInput {
        name: name.to_owned(),
    }
}

#[tokio::test]
async fn contract_session_of_nobody_is_unauthenticated() {
    let household = Household::start().await;
    let refused = household.anonymous().session().await;
    assert_eq!(refused.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_session_lists_the_budgets_and_opens_the_first() {
    let household = Household::start().await;
    let client = household.key("ada", false).await;
    let empty = client.session().await.unwrap();
    assert_eq!(empty.user.display_name, "ada");
    assert!(empty.can_write && empty.budget.is_none() && empty.budgets.is_empty());
    assert_eq!(client.budgets().await.unwrap(), vec![]);

    let input = BudgetInput {
        name: "Home".to_owned(),
    };
    let made = client.create_budget(input).await.unwrap();
    assert_eq!(made.name, "Home");
    assert_eq!(client.budgets().await.unwrap(), vec![made.clone()]);
    let session = client.session().await.unwrap();
    assert_eq!(session.budget, Some(made.clone()));
    assert_eq!(session.budgets, vec![made]);
    // Its owner manages its bank connections, and the session says so.
    assert!(session.is_manager());
}

#[tokio::test]
async fn contract_clock_reads_a_day_and_its_second() {
    let household = Household::start().await;
    let clock = household.anonymous().clock();
    // The host build reads UTC: the day is the one the second falls on.
    assert_eq!(clock.today.days(), clock.now.div_euclid(86_400));
    assert!(clock.now > 0);
}

#[tokio::test]
async fn contract_start_sign_in_without_a_provider_is_unavailable() {
    let household = Household::start().await;
    let refused = household.anonymous().start_sign_in().await;
    assert!(
        matches!(refused, Err(BackendError::Unavailable(_))),
        "{refused:?}"
    );
}

#[tokio::test]
async fn contract_sign_out_ends_the_session() {
    let household = Household::start().await;
    let signed_in = household.session("ada").await;
    let session = signed_in.session().await.unwrap();
    assert_eq!(session.user.display_name, "ada");
    assert!(session.can_write);

    signed_in.sign_out().await.unwrap();
    let after = signed_in.session().await;
    assert_eq!(after.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_sign_out_of_a_key_is_forbidden() {
    let household = Household::start().await;
    let key = household.key("ada", false).await;
    assert_eq!(key.sign_out().await.unwrap_err(), BackendError::Forbidden);
}

#[tokio::test]
async fn contract_sign_out_of_nobody_is_unauthenticated() {
    let household = Household::start().await;
    let refused = household.anonymous().sign_out().await;
    assert_eq!(refused.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_create_budget_refuses_a_taken_name_and_a_blank_one() {
    let (household, client, home) = Household::with_budget().await;
    let taken = client.create_budget(named("home")).await.unwrap_err();
    assert!(matches!(taken, BackendError::Conflict(_)), "{taken:?}");
    let blank = client.create_budget(named("   ")).await.unwrap_err();
    assert!(matches!(blank, BackendError::Invalid(_)), "{blank:?}");
    assert_eq!(client.budgets().await.unwrap(), vec![home]);

    let nobody = household.anonymous().create_budget(named("Cabin")).await;
    assert_eq!(nobody.unwrap_err(), BackendError::Unauthenticated);
    let nobody = household.anonymous().budgets().await;
    assert_eq!(nobody.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_open_budget_scopes_data_calls_to_the_chosen_budget() {
    let (_household, client, home) = Household::with_budget().await;
    let cabin = client.create_budget(named("Cabin")).await.unwrap();
    assert_eq!(cabin.name, "Cabin");
    let budgets = client.budgets().await.unwrap();
    assert_eq!(budgets.len(), 2);
    assert!(budgets.contains(&home) && budgets.contains(&cabin));

    // Home is still the open one: the account lands there and not in Cabin.
    let input = AccountInput {
        name: "Wallet".to_owned(),
        kind: AccountKind::Cash,
        on_budget: true,
        starting_balance: 0,
    };
    let wallet = client.create_account(input).await.unwrap();
    assert_eq!(client.session().await.unwrap().budget, Some(home.clone()));

    client.open_budget(&cabin.id);
    assert_eq!(client.accounts().await.unwrap(), vec![]);
    let session = client.session().await.unwrap();
    assert_eq!(session.budget, Some(cabin));
    assert_eq!(session.budgets.len(), 2);

    client.open_budget(&home.id);
    assert_eq!(client.accounts().await.unwrap(), vec![wallet]);
}

#[tokio::test]
async fn contract_two_budgets_and_none_chosen_is_a_conflict_until_session_picks_one() {
    let (household, client, home) = Household::with_budget().await;
    client.create_budget(named("Cabin")).await.unwrap();

    // A client that remembers no budget leaves the choice to the server, which has none.
    let fresh = household.key("ada", false).await;
    let unnamed = fresh.accounts().await.unwrap_err();
    assert!(matches!(unnamed, BackendError::Conflict(_)), "{unnamed:?}");

    let session = fresh.session().await.unwrap();
    assert_eq!(session.budgets.len(), 2);
    assert!(session.budget.is_some());
    assert_eq!(fresh.accounts().await.unwrap(), vec![]);
    assert!(session.budgets.contains(&home));
}

#[tokio::test]
async fn contract_open_budget_of_an_unknown_or_malformed_id_is_refused() {
    let (_household, client, home) = Household::with_budget().await;
    client.open_budget(NO_SUCH_BUDGET);
    let unknown = client.accounts().await.unwrap_err();
    assert_eq!(unknown, BackendError::NotFound);

    client.open_budget("../server.db");
    let malformed = client.accounts().await.unwrap_err();
    assert!(
        matches!(malformed, BackendError::Invalid(_)),
        "{malformed:?}"
    );

    // A budget that is gone is forgotten by `session`, which falls back to one that exists.
    client.open_budget(NO_SUCH_BUDGET);
    assert_eq!(client.session().await.unwrap().budget, Some(home));
    assert_eq!(client.accounts().await.unwrap(), vec![]);
}

#[tokio::test]
async fn contract_budget_of_someone_else_does_not_exist_for_a_stranger() {
    let (household, _owner, home) = Household::with_budget().await;
    let stranger = household.key("ben", false).await;
    assert_eq!(stranger.budgets().await.unwrap(), vec![]);
    let session = stranger.session().await.unwrap();
    assert!(session.budget.is_none() && session.budgets.is_empty());

    let none = stranger.accounts().await.unwrap_err();
    assert!(matches!(none, BackendError::Conflict(_)), "{none:?}");
    stranger.open_budget(&home.id);
    assert_eq!(
        stranger.accounts().await.unwrap_err(),
        BackendError::NotFound
    );
    let input = PayeeInput {
        name: "Lantern Cafe".to_owned(),
    };
    let write = stranger.create_payee(input).await.unwrap_err();
    assert_eq!(write, BackendError::NotFound);

    // The name is theirs to give: only the owner's own budgets hold it against them.
    let theirs = stranger.create_budget(named("Home")).await.unwrap();
    assert_eq!(stranger.budgets().await.unwrap(), vec![theirs]);
}

#[tokio::test]
async fn contract_read_only_key_cannot_write_and_says_so() {
    let (household, _owner, home) = Household::with_budget().await;
    let reader = household.key("ada", true).await;
    let session = reader.session().await.unwrap();
    assert!(!session.can_write);
    assert_eq!(session.user.display_name, "ada");
    assert_eq!(session.budget, Some(home.clone()));
    assert_eq!(reader.budgets().await.unwrap(), vec![home]);
    assert_eq!(reader.accounts().await.unwrap(), vec![]);

    let input = PayeeInput {
        name: "Lantern Cafe".to_owned(),
    };
    let write = reader.create_payee(input).await.unwrap_err();
    assert_eq!(write, BackendError::Forbidden);
    let budget = reader.create_budget(named("Cabin")).await.unwrap_err();
    assert_eq!(budget, BackendError::Forbidden);
    assert_eq!(reader.payees().await.unwrap(), vec![]);
}
