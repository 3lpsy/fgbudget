use std::collections::{BTreeMap, HashSet};

use fgbudget_actual_math::MAX_AMOUNT;
use fgbudget_pseudo_category::is_reserved_name;

use super::model::{Amount, Declaration, DeclaredGroup};
use super::person::PersonName;
use crate::Problem;

const MAX_KEY_CHARS: usize = 64;
/// Actual's limit for every name a person types.
const MAX_NAME_CHARS: usize = 255;
const RESERVED_NAME: &str = "is reserved for transactions without a category";
const EMPTY_MEMBER: &str = "an empty member: leave a person who is absent out of the list";

/// The problems of one file, each with its field path.
struct Report<'a> {
    file: &'a str,
    found: Vec<Problem>,
}

impl Report<'_> {
    fn add(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.found.push(Problem {
            file: self.file.to_owned(),
            path: path.into(),
            message: message.into(),
        });
    }

    /// A key is lowercase so it reads the same in a file name, a table name and a log line.
    fn key(&mut self, path: &str, key: &str) {
        let is_plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
        let is_valid = key.chars().next().is_some_and(is_plain)
            && key.len() <= MAX_KEY_CHARS
            && key.chars().all(|c| is_plain(c) || c == '_' || c == '-');
        if !is_valid {
            self.add(
                path,
                "a key is 1 to 64 of a-z, 0-9, _ and -, starting with a letter or digit",
            );
        }
    }

    fn name(&mut self, path: &str, name: &str) {
        if let Some(rule) = name_rule(name) {
            self.add(path, rule);
        }
    }

    /// A group's or category's name, which must not read as a pseudo category.
    fn stored_name(&mut self, path: &str, name: &str) {
        self.name(path, name);
        if is_reserved_name(name) {
            self.add(path, RESERVED_NAME);
        }
    }

    /// A person's name, reported in the file that gave it: `path` is the declaration file's.
    fn person(&mut self, path: &str, name: &PersonName) {
        if let Some(rule) = name_rule(name.as_str()) {
            self.found.push(name.problem(self.file, path, rule));
        }
    }

    /// A member, where an empty entry is what a template leaves for a person who is not there.
    /// It is refused, not skipped: a deployment must say who the members are.
    fn member(&mut self, path: &str, name: &PersonName) -> bool {
        let is_absent = name.as_str().trim().is_empty();
        if is_absent {
            self.found.push(name.problem(self.file, path, EMPTY_MEMBER));
        } else {
            self.person(path, name);
        }
        !is_absent
    }

    fn unique_person(
        &mut self,
        seen: &mut HashSet<String>,
        path: &str,
        name: &PersonName,
        what: &str,
    ) {
        if !seen.insert(name.as_str().to_owned()) {
            let problem = name.problem(self.file, path, format!("duplicate {what}"));
            self.found.push(problem);
        }
    }

    /// Refuses a value seen before; `seen` compares what the caller normalized.
    fn unique(&mut self, seen: &mut HashSet<String>, path: &str, value: String, what: &str) {
        if !seen.insert(value) {
            self.add(path, format!("duplicate {what}"));
        }
    }
}

/// The rule a name breaks, if any.
fn name_rule(name: &str) -> Option<&'static str> {
    if name.trim().is_empty() {
        Some("must not be blank")
    } else if name.trim() != name {
        Some("must not start or end with a space")
    } else if name.chars().count() > MAX_NAME_CHARS {
        Some("must be at most 255 characters")
    } else if name.chars().any(char::is_control) {
        Some("must not hold control characters")
    } else {
        None
    }
}

/// Every rule a set of declarations and its amounts must keep, before anything is planned.
/// `ownerless` are the keys of budgets already refused, whose amounts are not judged.
pub(super) fn validate(
    files: &[(String, Declaration)],
    amounts_file: &str,
    amounts: &BTreeMap<String, BTreeMap<String, Amount>>,
    ownerless: &[String],
) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut keys = HashSet::new();
    for (file, declaration) in files {
        let mut report = Report {
            file,
            found: Vec::new(),
        };
        report.key("key", &declaration.key);
        report.unique(&mut keys, "key", declaration.key.clone(), "budget key");
        budget(&mut report, declaration);
        problems.append(&mut report.found);
    }
    let mut report = Report {
        file: amounts_file,
        found: Vec::new(),
    };
    for (key, given) in amounts {
        match files
            .iter()
            .find(|(_, declaration)| declaration.key == *key)
        {
            Some((_, declaration)) => budget_amounts(&mut report, declaration, given),
            None if ownerless.contains(key) => {}
            None => report.add(key.as_str(), "no declared budget has this key"),
        }
    }
    problems.append(&mut report.found);
    problems
}

fn budget(report: &mut Report<'_>, declaration: &Declaration) {
    report.name("name", &declaration.name);
    report.person("owner", &declaration.owner);
    let mut members = HashSet::from([declaration.owner.as_str().to_owned()]);
    for (index, member) in declaration.members.iter().enumerate() {
        let path = format!("members[{index}]");
        if report.member(&path, member) {
            report.unique_person(&mut members, &path, member, "member, or the owner");
        }
    }
    let mut users = HashSet::new();
    for (index, user) in declaration.users.iter().enumerate() {
        let path = format!("users[{index}]");
        report.person(&format!("{path}.user_name"), &user.user_name);
        let user_name = format!("{path}.user_name");
        report.unique_person(&mut users, &user_name, &user.user_name, "user");
        if let Some(name) = &user.display_name {
            report.person(&format!("{path}.display_name"), name);
        }
    }
    let mut keys = HashSet::new();
    for (index, account) in declaration.accounts.iter().enumerate() {
        let path = format!("accounts[{index}]");
        report.key(&format!("{path}.key"), &account.key);
        report.unique(
            &mut keys,
            &format!("{path}.key"),
            account.key.clone(),
            "account key",
        );
        report.name(&format!("{path}.name"), &account.name);
    }
    groups(report, &declaration.category_groups);
}

fn groups(report: &mut Report<'_>, groups: &[DeclaredGroup]) {
    let (mut keys, mut names, mut category_keys) = (HashSet::new(), HashSet::new(), HashSet::new());
    let mut has_income = false;
    for (index, group) in groups.iter().enumerate() {
        let path = format!("category_groups[{index}]");
        report.key(&format!("{path}.key"), &group.key);
        report.unique(
            &mut keys,
            &format!("{path}.key"),
            group.key.clone(),
            "group key",
        );
        report.stored_name(&format!("{path}.name"), &group.name);
        // Clients refuse a second group of a name, case aside.
        let upper = group.name.to_uppercase();
        report.unique(&mut names, &format!("{path}.name"), upper, "group name");
        if group.income && has_income {
            report.add(format!("{path}.income"), "a budget has one income group");
        }
        has_income |= group.income;
        let mut category_names = HashSet::new();
        for (at, category) in group.categories.iter().enumerate() {
            let path = format!("{path}.categories[{at}]");
            report.key(&format!("{path}.key"), &category.key);
            let key = category.key.clone();
            report.unique(
                &mut category_keys,
                &format!("{path}.key"),
                key,
                "category key",
            );
            report.stored_name(&format!("{path}.name"), &category.name);
            let upper = category.name.to_uppercase();
            let what = "category name in the group";
            report.unique(&mut category_names, &format!("{path}.name"), upper, what);
        }
    }
}

/// Amounts name expense categories of their budget and stay within what clients compute.
fn budget_amounts(
    report: &mut Report<'_>,
    declaration: &Declaration,
    given: &BTreeMap<String, Amount>,
) {
    for (key, amount) in given {
        let path = format!("{}.{key}", declaration.key);
        let group = declaration
            .category_groups
            .iter()
            .find(|group| group.categories.iter().any(|category| category.key == *key));
        match group {
            None => report.add(path, "the budget declares no category with this key"),
            Some(group) if group.income => {
                report.add(path, "an income category has no budgeted amount");
            }
            Some(_) if !(0..=MAX_AMOUNT).contains(&amount.0) => {
                report.add(path, "an amount is minor units from 0 to 2^51 - 1");
            }
            Some(_) => {}
        }
    }
}
