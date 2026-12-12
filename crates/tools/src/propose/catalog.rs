use super::shapes::{BUDGETED, RULE, TRANSACTION};
use crate::props::{BUDGET, NOTE};
use crate::schema::{ID, MONTH, Prop, Value, words};
use crate::tool::{Class, Job, Need, Tool};

// Every description says nothing is applied, so a model does not report a change as made.
macro_rules! proposed {
    ($what:literal) => {
        concat!(
            $what,
            " Files a proposal that a person approves or rejects; nothing changes until then."
        )
    };
}

const fn propose(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    needs: &'static [Need],
    props: &'static [Prop],
    kind: &'static str,
) -> Tool {
    Tool {
        name,
        title,
        description,
        class: Class::Propose,
        needs,
        props,
        job: Job::Propose(kind),
    }
}

const fn id(name: &'static str, description: &'static str) -> Prop {
    Prop::required(name, description, ID)
}

// Each list is its own item, so its borrow lives for the program; each ends with the note.
const SET_CATEGORY: &[Prop] = &[
    BUDGET,
    Prop::required(
        "transaction_ids",
        "The transactions to categorize, 1 to 5000.",
        Value::List {
            item: &ID,
            min: 1,
            max: 5000,
        },
    ),
    Prop::nullable("category_id", "The category, null to take it off.", ID),
    NOTE,
];
const CREATE_RULE: &[Prop] = &[BUDGET, Prop::required("rule", "The rule.", RULE), NOTE];
const UPDATE_RULE: &[Prop] = &[
    BUDGET,
    id("rule_id", "The rule to replace."),
    Prop::required("rule", "The rule as it should be.", RULE),
    NOTE,
];
const DELETE_RULE: &[Prop] = &[BUDGET, id("rule_id", "The rule to delete."), NOTE];
const CREATE_CATEGORY: &[Prop] = &[
    BUDGET,
    id("group_id", "The group it goes in."),
    Prop::required("name", "Its name, 1 to 64 characters.", words(64)),
    NOTE,
];
const RENAME_CATEGORY: &[Prop] = &[
    BUDGET,
    id("category_id", "The category."),
    Prop::required("name", "Its new name, 1 to 64 characters.", words(64)),
    NOTE,
];
const MOVE_CATEGORY: &[Prop] = &[
    BUDGET,
    id("category_id", "The category."),
    id("group_id", "The group it moves into."),
    Prop::maybe(
        "before_id",
        "The category it goes before; left out, last.",
        ID,
    ),
    NOTE,
];
const SET_BUDGETED: &[Prop] = &[
    BUDGET,
    Prop::required("month", "The month, YYYY-MM.", MONTH),
    id("category_id", "The category."),
    Prop::required(
        "budgeted",
        "The amount to budget, minor units, zero or more.",
        BUDGETED,
    ),
    NOTE,
];
const MERGE_TRANSACTIONS: &[Prop] = &[
    BUDGET,
    id("transaction_id", "The transaction that stays, with its id."),
    id("other_id", "The duplicate merged into it."),
    NOTE,
];
const LINK_TRANSFER: &[Prop] = &[
    BUDGET,
    id("transaction_id", "One side of the transfer."),
    id("other_id", "The other side, in another account."),
    NOTE,
];
const ACCEPT_INBOX: &[Prop] = &[
    BUDGET,
    Prop::required(
        "item_ids",
        "The inbox items whose sure suggestion to take, 1 to 200.",
        Value::List {
            item: &ID,
            min: 1,
            max: 200,
        },
    ),
    NOTE,
];
const CREATE_TRANSACTION: &[Prop] = &[
    BUDGET,
    Prop::required("transaction", "The transaction.", TRANSACTION),
    NOTE,
];

const PROPOSALS: &[Need] = &[Need::Proposals];

pub(crate) static PROPOSES: [Tool; 12] = [
    propose(
        "propose_set_category",
        "Propose categories",
        proposed!("Suggests a category for transactions, or none."),
        PROPOSALS,
        SET_CATEGORY,
        "set_category",
    ),
    propose(
        "propose_create_rule",
        "Propose a rule",
        proposed!("Suggests a new rule."),
        PROPOSALS,
        CREATE_RULE,
        "create_rule",
    ),
    propose(
        "propose_update_rule",
        "Propose a rule change",
        proposed!("Suggests replacing a rule."),
        PROPOSALS,
        UPDATE_RULE,
        "update_rule",
    ),
    propose(
        "propose_delete_rule",
        "Propose deleting a rule",
        proposed!("Suggests deleting a rule."),
        PROPOSALS,
        DELETE_RULE,
        "delete_rule",
    ),
    propose(
        "propose_create_category",
        "Propose a category",
        proposed!("Suggests a new category in a group."),
        PROPOSALS,
        CREATE_CATEGORY,
        "create_category",
    ),
    propose(
        "propose_rename_category",
        "Propose renaming a category",
        proposed!("Suggests a new name for a category."),
        PROPOSALS,
        RENAME_CATEGORY,
        "rename_category",
    ),
    propose(
        "propose_move_category",
        "Propose moving a category",
        proposed!("Suggests moving a category to a group or place."),
        PROPOSALS,
        MOVE_CATEGORY,
        "move_category",
    ),
    propose(
        "propose_set_budgeted",
        "Propose a budgeted amount",
        proposed!("Suggests what a category budgets in a month."),
        PROPOSALS,
        SET_BUDGETED,
        "set_budgeted",
    ),
    propose(
        "propose_merge_transactions",
        "Propose merging duplicates",
        proposed!("Suggests merging a duplicate into a transaction."),
        PROPOSALS,
        MERGE_TRANSACTIONS,
        "merge_transactions",
    ),
    propose(
        "propose_link_transfer",
        "Propose a transfer",
        proposed!("Suggests linking two transactions as one transfer."),
        PROPOSALS,
        LINK_TRANSFER,
        "link_transfer",
    ),
    propose(
        "propose_accept_inbox",
        "Propose accepting suggestions",
        proposed!("Suggests taking the inbox's sure suggestions for these items."),
        &[Need::Proposals, Need::Inbox],
        ACCEPT_INBOX,
        "accept_inbox",
    ),
    propose(
        "propose_create_transaction",
        "Propose a transaction",
        proposed!("Suggests a new transaction."),
        PROPOSALS,
        CREATE_TRANSACTION,
        "create_transaction",
    ),
];
