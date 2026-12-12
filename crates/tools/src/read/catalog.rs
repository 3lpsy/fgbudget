use crate::props::{AFTER, BUDGET, SEARCH, SIZE, TRANSACTIONS_AFTER};
use crate::schema::{DATE, ID, MONTH, Prop, Value};
use crate::tool::{Class, Job, Need, Tool};

/// Which API read a read tool asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Read {
    Detail(super::details::Detail),
    Budgets,
    Accounts,
    Spending,
    BankStatus,
    Categories,
    Month,
    Transactions,
    Payees,
    Rules,
    Recurring,
    Upcoming,
    Inbox,
    MailSummary,
    Mail,
    Proposals,
}

pub(super) const fn read(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    needs: &'static [Need],
    props: &'static [Prop],
    job: Read,
) -> Tool {
    Tool {
        name,
        title,
        description,
        class: Class::Read,
        needs,
        props,
        job: Job::Read(job),
    }
}

const SEARCH_PAGE: &[Prop] = &[BUDGET, SEARCH, SIZE, AFTER];

const fn filter(name: &'static str, description: &'static str) -> Prop {
    Prop::optional(name, description, ID)
}

const TRANSACTION_FILTERS: &[Prop] = &[
    BUDGET,
    filter("account_id", "Only this account's."),
    filter("category_id", "Only this category's, a split part's too."),
    filter("category_group_id", "Any category of this group."),
    filter("payee_id", "Only this payee's."),
    SEARCH,
    Prop::optional(
        "uncategorized",
        "Only those without a category.",
        Value::Boolean,
    ),
    Prop::optional("uncleared", "Only those not cleared.", Value::Boolean),
    Prop::optional("from", "On or after this day, YYYY-MM-DD.", DATE),
    Prop::optional("to", "On or before this day, YYYY-MM-DD.", DATE),
    SIZE,
    TRANSACTIONS_AFTER,
    choice(
        "sort",
        "Sort by this field.",
        &["date", "amount", "categorized_at"],
    ),
    choice("direction", "Ascending or descending.", &["asc", "desc"]),
];

const fn choice(
    name: &'static str,
    description: &'static str,
    words: &'static [&'static str],
) -> Prop {
    Prop::optional(name, description, Value::Choice(words))
}

// Each list is its own item: a const item's tail borrow lives for the program.
const MONTH_ARGS: &[Prop] = &[
    BUDGET,
    Prop::required("month", "The month, YYYY-MM.", MONTH),
];
const RECURRING_ARGS: &[Prop] = &[
    BUDGET,
    choice(
        "status",
        "Only items in this state.",
        &["active", "paused", "cancelled", "ended"],
    ),
    SEARCH,
    SIZE,
    AFTER,
];
const UPCOMING_ARGS: &[Prop] = &[
    BUDGET,
    Prop::optional(
        "days",
        "How many days ahead, 1 to 90.",
        Value::Integer { min: 1, max: 90 },
    ),
];
const INBOX_ARGS: &[Prop] = &[
    BUDGET,
    choice(
        "kind",
        "Only items of this kind.",
        &["categorize", "receipt", "duplicate"],
    ),
    SIZE,
    AFTER,
];
const MAIL_ARGS: &[Prop] = &[
    BUDGET,
    choice(
        "state",
        "Only messages in this state.",
        &["pending", "matched", "created", "attention", "ignored"],
    ),
    SEARCH,
    SIZE,
    AFTER,
];
const PROPOSAL_ARGS: &[Prop] = &[
    BUDGET,
    choice(
        "state",
        "Only proposals in this state.",
        &[
            "pending", "approved", "applied", "rejected", "expired", "failed",
        ],
    ),
    SIZE,
    AFTER,
];
const BUDGET_ONLY: &[Prop] = &[BUDGET];

pub(crate) static READS: [Tool; 15] = [
    read(
        "list_budgets",
        "List budgets",
        "The budgets the caller may open: id, name, owner and which is the default.",
        &[],
        &[],
        Read::Budgets,
    ),
    read(
        "list_accounts",
        "List accounts",
        "The budget's accounts with their balances in minor units (cents).",
        &[],
        BUDGET_ONLY,
        Read::Accounts,
    ),
    read(
        "list_categories",
        "List categories",
        "The budget's category groups, each with its categories, in the budget's order.",
        &[],
        BUDGET_ONLY,
        Read::Categories,
    ),
    read(
        "get_month",
        "Get a budget month",
        "One month of the budget: what each category and group has budgeted, spent and left, \
         and the month's totals. Amounts are minor units (cents). `uncategorized` is spending \
         no category holds yet: it is part of `summary.total_spent` and of no group.",
        &[],
        MONTH_ARGS,
        Read::Month,
    ),
    read(
        "search_transactions",
        "Search transactions",
        "Transactions, newest first by default, narrowed by account, category, group, payee, text, \
         dates and state. A page at a time: pass `next` back as `after`.",
        &[],
        TRANSACTION_FILTERS,
        Read::Transactions,
    ),
    read(
        "list_payees",
        "List payees",
        "The budget's payees by name, a page at a time.",
        &[],
        SEARCH_PAGE,
        Read::Payees,
    ),
    read(
        "list_rules",
        "List rules",
        "The budget's rules with their conditions, actions and a sentence for each, a page at a time.",
        &[],
        SEARCH_PAGE,
        Read::Rules,
    ),
    read(
        "get_spending_report",
        "Spending report",
        "Spending by category and plan versus actual, for an inclusive range of budget months. \
         Spending without a category is the series marked `pseudo`, counted in the plan's spent.",
        &[],
        &[
            BUDGET,
            Prop::required("from", "First month, YYYY-MM.", MONTH),
            Prop::required("to", "Last month, YYYY-MM.", MONTH),
        ],
        Read::Spending,
    ),
    read(
        "get_bank_sync_status",
        "Bank sync status",
        "Whether bank sync is enabled, with one page of this budget's connection states, last sync times and, per linked account, how fresh the bank's data at the bridge is.",
        &[],
        &[BUDGET, SIZE, AFTER],
        Read::BankStatus,
    ),
    read(
        "list_recurring",
        "List recurring payments",
        "Subscriptions and bills the budget tracks, with their amounts and next dates.",
        &[Need::Recurring],
        RECURRING_ARGS,
        Read::Recurring,
    ),
    read(
        "list_upcoming",
        "List upcoming payments",
        "What falls due in the next days, 30 when not given.",
        &[Need::Recurring],
        UPCOMING_ARGS,
        Read::Upcoming,
    ),
    read(
        "list_inbox",
        "List inbox suggestions",
        "What waits for a decision: suggested categories, matched receipts and likely duplicates.",
        &[Need::Inbox],
        INBOX_ARGS,
        Read::Inbox,
    ),
    read(
        "get_mail_summary",
        "Get the received mail summary",
        "How many received messages are in each state. Never a message's text.",
        &[Need::Mail],
        BUDGET_ONLY,
        Read::MailSummary,
    ),
    read(
        "list_mail",
        "List received mail",
        "Received messages, newest first, with what was read from each and what it became. \
         Never a message's text.",
        &[Need::Mail],
        MAIL_ARGS,
        Read::Mail,
    ),
    read(
        "list_proposals",
        "List proposals",
        "Changes suggested for approval, newest first, with their state and what each would do.",
        &[Need::Proposals],
        PROPOSAL_ARGS,
        Read::Proposals,
    ),
];
