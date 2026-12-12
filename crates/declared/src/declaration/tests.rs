use super::Declarations;
use crate::{AccountKind, DeclaredError, Problem};

const HOUSEHOLD: &str = include_str!("../../../../examples/declared/household.toml");
const AMOUNTS: &str = include_str!("../../../../examples/declared-amounts.toml");

/// A small valid budget; each case below breaks one rule of it.
const VALID: &str = r#"
key = "home"
name = "Home"
owner = "ada"
members = ["bo"]

[[users]]
user_name = "ada"
role = "ADMIN"

[[accounts]]
key = "checking"
name = "Checking"
type = "checking"

[[category_groups]]
key = "fixed"
name = "Fixed"

[[category_groups.categories]]
key = "rent"
name = "Rent"

[[category_groups]]
key = "income"
name = "Income"
income = true

[[category_groups.categories]]
key = "salary"
name = "Salary"
"#;

fn files(texts: &[&str]) -> Vec<(String, String)> {
    let named =
        |(index, text): (usize, &&str)| (format!("budget-{index}.toml"), (*text).to_owned());
    texts.iter().enumerate().map(named).collect()
}

fn problems(texts: &[&str], amounts: Option<&str>) -> Vec<Problem> {
    let amounts = amounts.map(|text| ("amounts.toml", text));
    match Declarations::parse(&files(texts), amounts, None) {
        Err(DeclaredError::Invalid(problems)) => problems,
        other => panic!("expected broken rules, got {other:?}"),
    }
}

/// The one problem of `VALID` with `from` replaced by `to`: its path and message.
fn broken(from: &str, to: &str) -> (String, String) {
    assert!(VALID.contains(from), "the valid budget has no {from:?}");
    let found = problems(&[&VALID.replace(from, to)], None);
    assert_eq!(found.len(), 1, "{from:?} to {to:?}: {found:?}");
    assert_eq!(found[0].file, "budget-0.toml");
    (found[0].path.clone(), found[0].message.clone())
}

#[test]
fn the_example_household_and_its_amounts_are_valid() {
    let files = [("household.toml".to_owned(), HOUSEHOLD.to_owned())];
    let read = Declarations::parse(&files, Some(("amounts.toml", AMOUNTS)), None).unwrap();
    let budget = &read.budgets[0];
    assert_eq!(budget.declaration.key, "household");
    assert_eq!(budget.declaration.accounts[1].kind, AccountKind::Credit);
    assert_eq!(budget.declaration.category_groups.len(), 7);
    assert_eq!(budget.amounts.len(), 13);
    assert_eq!(budget.amounts["rent"].0, 120_000);
    // Amounts are private: no debug print of a declaration shows one.
    assert!(!format!("{read:?}").contains("120000"));
}

#[test]
fn the_valid_budget_parses_and_a_budget_without_amounts_has_none() {
    let read = Declarations::parse(&files(&[VALID]), None, None).unwrap();
    assert!(read.budgets[0].amounts.is_empty());
    assert!(!read.budgets[0].declaration.enforce_amounts);
}

#[test]
fn unknown_fields_are_refused_with_their_line() {
    let (path, message) = broken("owner = \"ada\"", "owner = \"ada\"\ncolour = \"red\"");
    assert_eq!(path, "line 5");
    assert!(message.contains("unknown field `colour`"), "{message}");
    let (path, message) = broken("name = \"Rent\"", "name = \"Rent\"\nbalance = 5");
    assert_eq!(path, "line 23");
    assert!(message.contains("unknown field `balance`"), "{message}");
}

#[test]
fn a_role_or_an_account_type_outside_the_list_is_refused() {
    let (_, message) = broken("role = \"ADMIN\"", "role = \"admin\"");
    assert!(message.contains("role must be ADMIN or BASIC"), "{message}");
    let (_, message) = broken("type = \"checking\"", "type = \"wallet\"");
    assert!(message.contains("unknown variant `wallet`"), "{message}");
}

#[test]
fn keys_are_plain_and_unique_in_their_budget() {
    let rule = "a key is 1 to 64 of a-z, 0-9, _ and -, starting with a letter or digit";
    assert_eq!(
        broken("key = \"home\"", "key = \"Home\""),
        ("key".into(), rule.into())
    );
    let path = "category_groups[0].categories[0].key".to_owned();
    assert_eq!(
        broken("key = \"rent\"", "key = \"-rent\""),
        (path, rule.into())
    );
    assert_eq!(
        broken("key = \"salary\"", "key = \"rent\""),
        (
            "category_groups[1].categories[0].key".into(),
            "duplicate category key".into()
        )
    );
    assert_eq!(
        broken("key = \"income\"", "key = \"fixed\""),
        (
            "category_groups[1].key".into(),
            "duplicate group key".into()
        )
    );
    let second_account = "type = \"checking\"\n\n[[accounts]]\nkey = \"checking\"\n\
                          name = \"Other\"\ntype = \"cash\"";
    assert_eq!(
        broken("type = \"checking\"", second_account),
        ("accounts[1].key".into(), "duplicate account key".into())
    );
}

#[test]
fn names_keep_to_what_clients_accept() {
    assert_eq!(
        broken("name = \"Home\"", "name = \" \""),
        ("name".into(), "must not be blank".into())
    );
    assert_eq!(
        broken("name = \"Rent\"", "name = \"Rent \""),
        (
            "category_groups[0].categories[0].name".into(),
            "must not start or end with a space".into()
        )
    );
    let long = format!("name = \"{}\"", "n".repeat(256));
    assert_eq!(
        broken("name = \"Checking\"", &long),
        (
            "accounts[0].name".into(),
            "must be at most 255 characters".into()
        )
    );
    assert_eq!(
        broken("name = \"Fixed\"", "name = \"Fix\\ted\""),
        (
            "category_groups[0].name".into(),
            "must not hold control characters".into()
        )
    );
    assert_eq!(
        broken("name = \"Income\"", "name = \"FIXED\""),
        (
            "category_groups[1].name".into(),
            "duplicate group name".into()
        )
    );
    assert_eq!(
        broken("name = \"Rent\"", "name = \"uncategorised\""),
        (
            "category_groups[0].categories[0].name".into(),
            "is reserved for transactions without a category".into()
        )
    );
    assert_eq!(
        broken("name = \"Fixed\"", "name = \"Uncategorized\""),
        (
            "category_groups[0].name".into(),
            "is reserved for transactions without a category".into()
        )
    );
    let twin = "name = \"Rent\"\n\n[[category_groups.categories]]\nkey = \"rent-2\"\n\
                name = \"rent\"";
    assert_eq!(
        broken("name = \"Rent\"", twin),
        (
            "category_groups[0].categories[1].name".into(),
            "duplicate category name in the group".into()
        )
    );
}

#[test]
fn people_are_named_once_and_a_budget_has_one_income_group() {
    assert_eq!(
        broken("members = [\"bo\"]", "members = [\"bo\", \"bo\"]"),
        ("members[1]".into(), "duplicate member, or the owner".into())
    );
    assert_eq!(
        broken("members = [\"bo\"]", "members = [\"ada\"]"),
        ("members[0]".into(), "duplicate member, or the owner".into())
    );
    let twice = "role = \"ADMIN\"\n\n[[users]]\nuser_name = \"ada\"\nrole = \"BASIC\"";
    assert_eq!(
        broken("role = \"ADMIN\"", twice),
        ("users[1].user_name".into(), "duplicate user".into())
    );
    assert_eq!(
        broken("name = \"Fixed\"", "name = \"Fixed\"\nincome = true"),
        (
            "category_groups[1].income".into(),
            "a budget has one income group".into()
        )
    );
}

#[test]
fn two_files_may_not_declare_one_budget_key() {
    let found = problems(&[VALID, VALID], None);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].to_string(),
        "budget-1.toml: key: duplicate budget key"
    );
}

#[test]
fn amounts_name_declared_expense_categories_and_stay_in_range() {
    let path_of = |amounts: &str| {
        let found = problems(&[VALID], Some(amounts));
        assert_eq!(found.len(), 1, "{amounts}: {found:?}");
        assert_eq!(found[0].file, "amounts.toml");
        (found[0].path.clone(), found[0].message.clone())
    };
    assert_eq!(
        path_of("[cabin]\nrent = 100"),
        ("cabin".into(), "no declared budget has this key".into())
    );
    assert_eq!(
        path_of("[home]\nrnet = 100"),
        (
            "home.rnet".into(),
            "the budget declares no category with this key".into()
        )
    );
    assert_eq!(
        path_of("[home]\nsalary = 100"),
        (
            "home.salary".into(),
            "an income category has no budgeted amount".into()
        )
    );
    assert_eq!(
        path_of("[home]\nrent = -1"),
        (
            "home.rent".into(),
            "an amount is minor units from 0 to 2^51 - 1".into()
        )
    );
    // Money is whole minor units, and a refusal never repeats what the file holds.
    let (path, message) = path_of("[home]\nrent = 1200.50");
    assert_eq!(path, "line 2");
    assert!(!message.contains("1200"), "{message}");
}

const CABIN: &str = include_str!("../../../../examples/declared-split/cabin.toml");
const CABIN_PEOPLE: &str = include_str!("../../../../examples/declared-people.toml");

/// The people of `home` as the people file gives them. No test output may hold these names.
const PEOPLE: &str = r#"
[home]
owner = "zedekiah"
members = ["yancy"]

[[home.users]]
user_name = "zedekiah"
display_name = "Zedekiah Private"
role = "ADMIN"
"#;
const PRIVATE: [&str; 3] = ["zedekiah", "yancy", "Zedekiah"];

/// `VALID` with its people left to the people file.
fn without_people() -> String {
    let people = "owner = \"ada\"\nmembers = [\"bo\"]\n\n[[users]]\nuser_name = \"ada\"\n\
                  role = \"ADMIN\"\n";
    assert!(VALID.contains(people));
    VALID.replace(people, "")
}

fn with_people(text: &str, people: &str) -> Result<Declarations, DeclaredError> {
    Declarations::parse(&files(&[text]), None, Some(("people.toml", people)))
}

/// The problems of a budget and a people file as lines, none of which holds a private name.
fn people_problems(text: &str, people: &str) -> Vec<String> {
    let Err(DeclaredError::Invalid(problems)) = with_people(text, people) else {
        panic!("expected broken rules");
    };
    let lines: Vec<String> = problems.iter().map(ToString::to_string).collect();
    for name in PRIVATE {
        assert!(!lines.join("\n").contains(name), "an error holds a name");
    }
    lines
}

#[test]
fn people_left_out_of_a_budget_come_from_the_people_file_and_never_print() {
    let read = with_people(&without_people(), PEOPLE).unwrap();
    let declaration = &read.budgets[0].declaration;
    assert_eq!(declaration.owner.as_str(), "zedekiah");
    assert!(declaration.owner.is_private());
    assert_eq!(declaration.members[0].as_str(), "yancy");
    let user = &declaration.users[0];
    assert_eq!(user.user_name.as_str(), "zedekiah");
    let display = user.display_name.as_ref().unwrap();
    assert_eq!(display.as_str(), "Zedekiah Private");
    let printed = format!("{read:?}");
    for name in PRIVATE {
        assert!(!printed.contains(name), "a debug print holds a name");
    }
    assert!(printed.contains("<home.owner>"), "{printed}");
    assert!(printed.contains("<home.users[0].display_name>"));

    // Field by field: the budget keeps its owner and members, the file gives the users.
    let users = "[[home.users]]\nuser_name = \"zedekiah\"\nrole = \"BASIC\"\n";
    let kept = VALID.replace("[[users]]\nuser_name = \"ada\"\nrole = \"ADMIN\"\n", "");
    let read = with_people(&kept, users).unwrap();
    let declaration = &read.budgets[0].declaration;
    assert!(!declaration.owner.is_private() && declaration.users[0].user_name.is_private());
    assert_eq!(declaration.owner.to_string(), "\"ada\"");
}

#[test]
fn a_people_field_given_in_both_files_is_refused_naming_both_files() {
    let rule = |field: &str| {
        format!(
            "budget-0.toml: {field}: also given in people.toml at home.{field}: give it in one \
             file"
        )
    };
    assert_eq!(
        people_problems(VALID, PEOPLE),
        [rule("owner"), rule("members"), rule("users")]
    );
    let owner_twice =
        without_people().replace("name = \"Home\"", "name = \"Home\"\nowner = \"ada\"");
    assert_eq!(people_problems(&owner_twice, PEOPLE), [rule("owner")]);
}

#[test]
fn a_budget_with_no_owner_in_either_file_is_refused_once() {
    let rule = "budget-0.toml: owner: a budget has an owner: give it here or in the people file";
    let text = without_people();
    let alone = problems(&[text.as_str()], Some("[home]\nrent = 100"));
    let lines: Vec<String> = alone.iter().map(ToString::to_string).collect();
    assert_eq!(lines, [rule]);
    let members_only = "[home]\nmembers = [\"yancy\"]\n";
    assert_eq!(people_problems(&without_people(), members_only), [rule]);
}

#[test]
fn the_people_file_names_declared_budgets_and_known_fields_only() {
    let stray = format!("{PEOPLE}\n[cabin]\nowner = \"yancy\"\n");
    assert_eq!(
        people_problems(&without_people(), &stray),
        ["people.toml: cabin: no declared budget has this key"]
    );
    let shape = "expected [budget key] tables of owner, members and users (user_name, \
                 display_name, role ADMIN or BASIC)";
    let unknown = PEOPLE.replace(
        "owner = \"zedekiah\"",
        "owner = \"zedekiah\"\nnick = \"yancy\"",
    );
    // Where the parser places the fault varies; the text of the file is never part of it.
    let refused = people_problems(&without_people(), &unknown);
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused[0].starts_with("people.toml: ") && refused[0].ends_with(shape));
    let role = PEOPLE.replace("role = \"ADMIN\"", "role = \"Zedekiah\"");
    let refused = people_problems(&without_people(), &role);
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused[0].starts_with("people.toml: ") && refused[0].ends_with(shape));
}

#[test]
fn a_broken_rule_of_a_private_name_is_reported_by_its_place_in_the_people_file() {
    let breaking = |from: &str, to: &str| {
        assert!(PEOPLE.contains(from));
        people_problems(&without_people(), &PEOPLE.replace(from, to))
    };
    assert_eq!(
        breaking("owner = \"zedekiah\"", "owner = \"zedekiah \""),
        ["people.toml: home.owner: must not start or end with a space"]
    );
    assert_eq!(
        breaking(
            "members = [\"yancy\"]",
            "members = [\"yancy\", \"zedekiah\"]"
        ),
        ["people.toml: home.members[1]: duplicate member, or the owner"]
    );
    let twice = "role = \"ADMIN\"\n\n[[home.users]]\nuser_name = \"zedekiah\"\nrole = \"BASIC\"";
    assert_eq!(
        breaking("role = \"ADMIN\"", twice),
        ["people.toml: home.users[1].user_name: duplicate user"]
    );
    assert_eq!(
        breaking("\"Zedekiah Private\"", "\"Zedekiah\\tPrivate\""),
        ["people.toml: home.users[0].display_name: must not hold control characters"]
    );
}

#[test]
fn the_split_example_is_valid_only_with_its_people_file() {
    let files = [("cabin.toml".to_owned(), CABIN.to_owned())];
    let people = Some(("declared-people.toml", CABIN_PEOPLE));
    let read = Declarations::parse(&files, None, people).unwrap();
    let declaration = &read.budgets[0].declaration;
    assert_eq!(declaration.owner.as_str(), "cy");
    assert_eq!(declaration.members.len(), 1);
    assert_eq!(declaration.users.len(), 2);
    assert_eq!(declaration.owner.to_string(), "<cabin.owner>");
    let Err(DeclaredError::Invalid(alone)) = Declarations::parse(&files, None, None) else {
        panic!("the split example parsed without its people");
    };
    assert_eq!(alone.len(), 1);
    assert_eq!(alone[0].path, "owner");
}

#[test]
fn an_unreadable_people_file_is_the_one_problem_of_the_budgets_that_need_it() {
    let found = people_problems(&without_people(), "[home\nowner = 1");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("people.toml: line "), "{found:?}");
}

#[test]
fn an_email_shaped_user_name_is_accepted_and_kept_exactly() {
    // What some OpenID providers send as `preferred_username`.
    let text = VALID
        .replace("owner = \"ada\"", "owner = \"ada@example.test\"")
        .replace("members = [\"bo\"]", "members = [\"bo.b@example.test\"]")
        .replace(
            "user_name = \"ada\"",
            "user_name = \"ada@example.test\"\ndisplay_name = \"Ada\"",
        );
    let read = Declarations::parse(&files(&[&text]), None, None).unwrap();
    let declaration = &read.budgets[0].declaration;
    assert_eq!(declaration.owner.as_str(), "ada@example.test");
    assert_eq!(declaration.members[0].as_str(), "bo.b@example.test");
    assert_eq!(declaration.users[0].user_name.as_str(), "ada@example.test");
}

#[test]
fn an_empty_members_list_is_a_budget_of_its_owner_alone() {
    let text = VALID.replace("members = [\"bo\"]", "members = []");
    let read = Declarations::parse(&files(&[&text]), None, None).unwrap();
    assert!(read.budgets[0].declaration.members.is_empty());
    let absent = VALID.replace("members = [\"bo\"]\n", "");
    let read = Declarations::parse(&files(&[&absent]), None, None).unwrap();
    assert!(read.budgets[0].declaration.members.is_empty());
}

#[test]
fn an_empty_member_entry_is_refused_by_its_place_and_not_skipped() {
    const EMPTY: &str = "an empty member: leave a person who is absent out of the list";
    // What a template leaves when the second person of a household is not set.
    let (path, message) = broken("members = [\"bo\"]", "members = [\"bo\", \"\"]");
    assert_eq!((path.as_str(), message.as_str()), ("members[1]", EMPTY));
    let (path, message) = broken("members = [\"bo\"]", "members = [\" \"]");
    assert_eq!((path.as_str(), message.as_str()), ("members[0]", EMPTY));
    // Two of them are two problems, not a duplicate of each other.
    let both = VALID.replace("members = [\"bo\"]", "members = [\"\", \"\"]");
    let found = problems(&[&both], None);
    let paths: Vec<&str> = found.iter().map(|problem| problem.path.as_str()).collect();
    assert_eq!(paths, ["members[0]", "members[1]"]);

    // From the people file it is reported at its place there.
    let people = "[home]\nowner = \"zedekiah\"\nmembers = [\"yancy\", \"\"]\n";
    let lines = people_problems(&without_people(), people);
    assert_eq!(lines, [format!("people.toml: home.members[1]: {EMPTY}")]);
}
