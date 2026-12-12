//! Declared budgets whose people come from the people file: applied like any others, and
//! never named in a plan, a debug print or an error.

use crate::support::{Server, declared_with_people, household_without_people, march};
use fgbudget_declared::{DeclaredError, load, plan};
use fgbudget_orm::user::Role;
use fgbudget_queries::{find_user_by_name, has_file_access};

const PEOPLE: &str = r#"
[household]
owner = "zedekiah"
members = ["yancy"]

[[household.users]]
user_name = "zedekiah"
display_name = "Zedekiah Private"
role = "ADMIN"

[[household.users]]
user_name = "yancy"
role = "BASIC"
"#;
const PRIVATE: [&str; 3] = ["zedekiah", "yancy", "Zedekiah"];

fn assert_no_name(text: &str) {
    for name in PRIVATE {
        assert!(!text.contains(name), "a private name was printed");
    }
}

#[tokio::test]
async fn people_from_the_people_file_are_applied_and_shown_by_their_place() {
    let server = Server::new().await;
    let declarations = declared_with_people(&household_without_people(), PEOPLE).unwrap();
    let planned = server.plan(&declarations).await;
    let applied = server.apply(&declarations).await;

    let lines = applied.to_string();
    assert_eq!(lines, planned.to_string());
    let steps: Vec<&str> = lines.lines().take(4).collect();
    assert_eq!(
        steps,
        [
            "household: create user <household.users[0].user_name> (ADMIN, server owner)",
            "household: create user <household.users[1].user_name> (BASIC)",
            "household: create budget \"Household\"",
            "household: give <household.members[0]> access",
        ]
    );
    assert_no_name(&lines);
    assert_no_name(&format!("{applied:?} {declarations:?}"));

    let owner = find_user_by_name(&server.db, "zedekiah").await.unwrap();
    let owner = owner.unwrap();
    assert!(owner.is_owner && owner.role == Role::Admin);
    assert_eq!(owner.display_name.as_deref(), Some("Zedekiah Private"));
    let member = find_user_by_name(&server.db, "yancy")
        .await
        .unwrap()
        .unwrap();
    let file = server.file().await;
    assert_eq!(file.owner_id, owner.id);
    assert!(
        has_file_access(&server.db, &file.id, &member.id)
            .await
            .unwrap()
    );
    assert!(server.plan(&declarations).await.is_empty());

    // A new owner from the people file is a step that names nobody.
    let changed = PEOPLE
        .replace("owner = \"zedekiah\"", "owner = \"yancy\"")
        .replace("members = [\"yancy\"]", "members = []");
    let declarations = declared_with_people(&household_without_people(), &changed).unwrap();
    let applied = server.apply(&declarations).await;
    assert_eq!(
        applied.to_string(),
        "household: make <household.owner> the owner\n"
    );
    assert_eq!(server.file().await.owner_id, member.id);
}

#[tokio::test]
async fn a_person_nobody_knows_is_refused_by_their_place_in_the_people_file() {
    let server = Server::new().await;
    let stranger = PEOPLE.replace("[\"yancy\"]", "[\"yancy\", \"Zedekiah-unknown\"]");
    let declarations = declared_with_people(&household_without_people(), &stranger).unwrap();
    let refused = plan(server.target(), &declarations, march()).await;
    let error = refused.unwrap_err();
    let text = error.to_string();
    assert_eq!(
        text,
        "invalid declaration: people.toml: household.members[1]: no user of this name is \
         declared or exists"
    );
    assert_no_name(&format!("{error:?}"));
}

#[tokio::test]
async fn the_split_example_loads_with_its_people_file_and_applies() {
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let people = examples.join("declared-people.toml");
    let split = examples.join("declared-split");
    let declarations = load(&split, None, Some(people.as_path())).await.unwrap();
    let server = Server::new().await;
    let applied = server.apply(&declarations).await;
    let first = applied.to_string();
    let first = first.lines().next().unwrap();
    assert_eq!(
        first,
        "cabin: create user <cabin.users[0].user_name> (ADMIN, server owner)"
    );
    assert!(
        find_user_by_name(&server.db, "dee")
            .await
            .unwrap()
            .is_some()
    );
    assert!(server.plan(&declarations).await.is_empty());

    // The people are required, and a people file that is not there does not repeat its path.
    let alone = load(&split, None, None).await.unwrap_err();
    assert!(matches!(alone, DeclaredError::Invalid(problems) if problems.len() == 1));
    let missing = examples.join("no-such-people.toml");
    let unread = load(&split, None, Some(missing.as_path())).await;
    assert_eq!(
        unread.unwrap_err().to_string(),
        "could not read the declared people file"
    );
}
