use super::{RuleRow, create_rule, set_budget_name};

fn rule(stage: Option<&str>, op: &str, conditions: &str) -> RuleRow {
    RuleRow {
        stage: stage.map(str::to_owned),
        conditions_op: op.to_owned(),
        conditions: conditions.to_owned(),
        actions: "[]".to_owned(),
    }
}

#[test]
fn a_rule_row_is_checked_before_it_is_built() {
    assert!(create_rule("r", &rule(Some("pre"), "and", "[]")).is_ok());
    assert!(create_rule("r", &rule(None, "or", r#"[{"field":"notes"}]"#)).is_ok());
    assert!(create_rule("r", &rule(Some("mid"), "and", "[]")).is_err());
    assert!(create_rule("r", &rule(None, "xor", "[]")).is_err());
    assert!(create_rule("r", &rule(None, "and", "{}")).is_err());
    assert!(create_rule("r", &rule(None, "and", "[")).is_err());
    assert!(create_rule("", &rule(None, "and", "[]")).is_err());
}

#[test]
fn a_budget_name_must_not_be_blank() {
    assert!(set_budget_name("Household").is_ok());
    assert!(set_budget_name("  ").is_err());
}
