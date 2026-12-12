use std::collections::HashSet;

use fgbudget_orm::declared_row::{Kind, Model};

use super::action::Action;
use super::names::Names;
use super::place::place;
use super::record::{is_recorded, is_regrouped, is_renamed, is_replaced};
use super::renames::{Rename, order};

fn ids(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

/// `place` with every id of `declared` in the list, and the moves as `id>before`.
fn placed(list: &mut Vec<String>, declared: &str, pinned: &str) -> Vec<String> {
    let declared: Vec<Option<String>> = ids(declared).into_iter().map(Some).collect();
    let pinned: HashSet<String> = ids(pinned).into_iter().collect();
    let moves = place(list, &declared, &pinned);
    let shown = |(at, before): (usize, Option<String>)| {
        let id = declared[at].clone().unwrap();
        format!("{id}>{}", before.unwrap_or_else(|| "last".to_owned()))
    };
    moves.into_iter().map(shown).collect()
}

#[test]
fn place_moves_nothing_that_is_not_pinned_whatever_its_order() {
    let mut list = ids("c x b a");
    assert!(placed(&mut list, "a b c", "").is_empty());
    assert_eq!(list, ids("c x b a"));
    // A pinned row already behind the declared row before it stays too.
    assert!(placed(&mut list, "b a", "a").is_empty());
}

#[test]
fn place_puts_pinned_rows_in_declared_order_and_leaves_the_rest_in_place() {
    let mut list = ids("c x b a");
    let moves = placed(&mut list, "a b c", "a b c");
    assert_eq!(list, ids("x a b c"));
    assert_eq!(moves, ["a>b", "c>last"]);
    // Placing again from the result finds nothing to do.
    assert!(placed(&mut list, "a b c", "a b c").is_empty());
}

#[test]
fn place_puts_a_new_row_behind_the_declared_row_before_it_and_keeps_a_persons_order() {
    // `n` was made first in its group; a person had put `c` ahead of `a`.
    let mut list = ids("n c a b");
    assert_eq!(placed(&mut list, "a n b c", "n"), ["n>b"]);
    assert_eq!(list, ids("c a n b"));
    // A row that is not in the list is no neighbour: `n` goes behind `a`, the nearest one.
    let mut list = ids("n a b");
    let declared = [Some("a".to_owned()), None, Some("n".to_owned())];
    let pinned = HashSet::from(["n".to_owned()]);
    assert_eq!(
        place(&mut list, &declared, &pinned),
        [(2, Some("b".to_owned()))]
    );
    assert_eq!(list, ids("a n b"));
}

#[test]
fn a_record_tells_a_changed_declaration_from_a_persons_edit() {
    let mut record = Model::new("file", Kind::Category, "rent", "row");
    // Written before applied values were kept: nothing counts as changed.
    assert!(!is_recorded(&record) && !is_renamed(&record, "Rent"));
    assert!(!is_regrouped(&record, "fixed") && !is_replaced(&record, ""));
    record.applied_name = Some("Rent".to_owned());
    assert!(!is_renamed(&record, "Rent") && is_renamed(&record, "Lodging"));
    // An adopted or half-applied row: whatever else is declared still follows.
    assert!(is_regrouped(&record, "fixed") && is_replaced(&record, ""));
    record.applied_group = Some("fixed".to_owned());
    record.applied_after = Some(String::new());
    assert!(!is_regrouped(&record, "fixed") && is_regrouped(&record, "food"));
    assert!(!is_replaced(&record, "") && is_replaced(&record, "utilities"));
}

fn create(key: &str, group: &str, name: &str) -> Action {
    Action::CreateCategory {
        key: key.to_owned(),
        id: key.to_owned(),
        group: group.to_owned(),
        name: name.to_owned(),
        hidden: false,
    }
}

#[test]
fn names_find_the_first_step_that_takes_a_held_name() {
    let mut names = Names::default();
    names.hold("1", "fixed", "Rent");
    names.hold("2", "food", "rent ");
    let rename = |id: &str, name: &str| Action::RenameCategory {
        key: format!("key-{id}"),
        id: id.to_owned(),
        name: name.to_owned(),
    };
    let moved = Action::MoveCategory {
        key: "key-2".to_owned(),
        id: "2".to_owned(),
        group: "fixed".to_owned(),
    };
    // Another group's row is no clash, a change of case is none, and a name given up is free.
    let fine = [rename("1", "RENT"), rename("1", "Lodging"), moved.clone()];
    assert_eq!(names.clone().first_clash(&fine), None);
    assert_eq!(
        names.clone().first_clash(&[moved]),
        Some("key-2".to_owned())
    );
    let taken = [
        create("new", "food", "Power"),
        create("late", "food", " RENT"),
    ];
    assert_eq!(names.clone().first_clash(&taken), Some("late".to_owned()));
}

fn rename(id: &str, from: &str, to: &str) -> Rename {
    Rename {
        key: id.to_owned(),
        id: id.to_owned(),
        from: from.to_owned(),
        to: to.to_owned(),
        domain: String::new(),
    }
}

/// The steps as `id>name`, and the names the rows end with after taking them in order, which
/// panics when a step takes a name another row holds, case aside.
fn renamed(renames: &[Rename]) -> (Vec<String>, Vec<String>) {
    let mut names: Vec<(String, String, String)> = renames
        .iter()
        .map(|r| (r.id.clone(), r.domain.clone(), r.from.clone()))
        .collect();
    let mut steps = Vec::new();
    for (_, id, name) in order(renames) {
        let at = names.iter().position(|(row, _, _)| *row == id).unwrap();
        let domain = names[at].1.clone();
        let clash = names.iter().enumerate().any(|(other, (_, d, held))| {
            other != at && *d == domain && held.to_uppercase() == name.to_uppercase()
        });
        assert!(!clash, "{id} took the held name {name}");
        steps.push(format!("{id}>{name}"));
        names[at].2 = name;
    }
    (steps, names.into_iter().map(|(_, _, name)| name).collect())
}

#[test]
fn renames_wait_for_a_name_to_be_given_up_without_a_temporary_one() {
    let chain = [rename("1", "A", "B"), rename("2", "b", "C")];
    let (steps, names) = renamed(&chain);
    assert_eq!(steps, ["2>C", "1>B"]);
    assert_eq!(names, ["B", "C"]);
    // A change of case alone waits on nobody.
    let (steps, _) = renamed(&[rename("1", "rent", "Rent")]);
    assert_eq!(steps, ["1>Rent"]);
}

#[test]
fn two_rows_that_swap_names_go_through_a_temporary_name() {
    let (steps, names) = renamed(&[rename("1", "A", "B"), rename("2", "B", "A")]);
    assert_eq!(steps, ["2>renaming 2", "1>B", "2>A"]);
    assert_eq!(names, ["B", "A"]);
}

#[test]
fn a_cycle_of_three_and_a_bystander_end_with_their_declared_names() {
    let cycle = [
        rename("0", "X", "Y"),
        rename("1", "A", "B"),
        rename("2", "B", "C"),
        rename("3", "C", "A"),
    ];
    let (steps, names) = renamed(&cycle);
    assert_eq!(steps.len(), 5, "{steps:?}");
    assert_eq!(names, ["Y", "B", "C", "A"]);
}

#[test]
fn rows_of_different_groups_do_not_wait_on_each_other() {
    let mut there = rename("2", "B", "A");
    there.domain = "other".to_owned();
    let (steps, _) = renamed(&[rename("1", "A", "B"), there]);
    assert_eq!(steps, ["1>B", "2>A"]);
}
