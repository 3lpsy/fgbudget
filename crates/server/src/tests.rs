use fgbudget_declared::{Declarations, DeclaredError};
use fgbudget_notices::codes;
use serde_json::json;

use crate::declared::invalid_notice;

/// A budget whose people come from the people file. Every name is invented.
const BUDGET: &str = r#"
key = "home"
name = "Home"

[[accounts]]
key = "No Good"
name = "Checking"
type = "checking"

[[category_groups]]
key = "income"
name = "Income"
income = true
"#;

const PEOPLE: &str = r#"
[home]
owner = "zedekiah"
members = ["yancy", "", "zedekiah"]
"#;

#[test]
fn the_notice_for_invalid_declared_budgets_lists_fields_and_no_name_or_rule() {
    let files = [("home.toml".to_owned(), BUDGET.to_owned())];
    let parsed = Declarations::parse(&files, None, Some(("people.toml", PEOPLE)));
    let Err(DeclaredError::Invalid(problems)) = parsed else {
        panic!("the declaration was expected to break rules");
    };
    assert!(problems.len() >= 3, "{problems:?}");

    let notice = invalid_notice(&problems);
    assert_eq!(notice.code, codes::DECLARED_INVALID);
    assert_eq!(notice.file_id, None);
    let count = problems.len();
    let expected =
        format!("The budget setup files on the server have {count} problems and were not applied.");
    assert!(notice.message.starts_with(&expected), "{}", notice.message);
    let detail = notice.detail.clone().unwrap();
    assert_eq!(detail["broken"], json!(count));
    let listed = detail["problems"].as_array().unwrap();
    assert!(listed.contains(&json!({"file": "home.toml", "path": "accounts[0].key"})));
    assert!(listed.contains(&json!({"file": "people.toml", "path": "home.members[1]"})));
    assert!(listed.contains(&json!({"file": "people.toml", "path": "home.members[2]"})));
    // Fields only: no private name and none of the rules' own words.
    let text = format!("{} {detail}", notice.message);
    for private in ["zedekiah", "yancy", "duplicate", "empty member", "No Good"] {
        assert!(!text.contains(private), "{private}: {text}");
    }
}

#[test]
fn the_notice_for_invalid_declared_budgets_lists_at_most_twenty_fields() {
    let members: Vec<&str> = std::iter::repeat_n("\"\"", 30).collect();
    let people = format!(
        "[home]\nowner = \"zedekiah\"\nmembers = [{}]\n",
        members.join(", ")
    );
    let files = [("home.toml".to_owned(), BUDGET.to_owned())];
    let parsed = Declarations::parse(&files, None, Some(("people.toml", &people)));
    let Err(DeclaredError::Invalid(problems)) = parsed else {
        panic!("the declaration was expected to break rules");
    };
    let detail = invalid_notice(&problems).detail.unwrap();
    assert!(detail["broken"].as_u64().unwrap() >= 30, "{detail}");
    assert_eq!(detail["problems"].as_array().unwrap().len(), 20);
}
