use std::collections::BTreeSet;

use crate::mail_rows::MailBook;
use crate::merges::MergeBook;
use crate::recurring_rows::{RecurringRow, SuggestionRow};
use crate::reference_rows::ReferenceBook;
use fgbudget_webui_model::{
    AccountKind, BackendError, Date, Id, Month, Proposal, ProposalPreview, Receipt, RuleInput,
    SplitInput, Suggestion, SyncState,
};

pub(super) type Outcome<T = ()> = Result<T, BackendError>;

pub(super) struct GroupRow {
    pub id: Id,
    pub name: String,
    pub is_income: bool,
    pub hidden: bool,
}

pub(super) struct CategoryRow {
    pub id: Id,
    pub group_id: Id,
    pub name: String,
    pub hidden: bool,
}

pub(super) struct BudgetCell {
    pub month: Month,
    pub category_id: Id,
    pub amount: i64,
    pub carryover: bool,
}

pub(super) struct AccountRow {
    pub id: Id,
    pub name: String,
    pub kind: AccountKind,
    pub on_budget: bool,
    pub connection_id: Option<Id>,
    pub last_reconciled: Option<Date>,
    pub closed: bool,
}

pub(super) struct ConnectionRow {
    pub id: Id,
    pub institution: String,
    pub state: SyncState,
    pub last_sync_at: Option<i64>,
    pub message: Option<String>,
    /// The day's requests to the provider so far, and when the oldest leaves the day.
    pub requests_used: u32,
    pub request_frees_at: Option<i64>,
}

/// One account a bank offers. `account_id` is its link; the account row names the connection.
pub(super) struct ProviderRow {
    pub connection_id: Id,
    pub external_id: String,
    pub name: String,
    pub institution: Option<String>,
    pub balance: Option<i64>,
    pub account_id: Option<Id>,
    pub sync_start: Option<Date>,
}

#[derive(Clone)]
pub(super) struct TxRow {
    pub id: Id,
    pub date: Date,
    pub account_id: Id,
    pub payee_id: Option<Id>,
    pub category_id: Option<Id>,
    pub amount: i64,
    pub notes: String,
    pub cleared: bool,
    pub reconciled: bool,
    pub pending: bool,
    pub transfer_account_id: Option<Id>,
    /// The other account's side of a transfer.
    pub peer_id: Option<Id>,
    pub splits: Vec<SplitInput>,
}

pub(super) struct PayeeRow {
    pub id: Id,
    pub name: String,
}

pub(super) struct RuleRow {
    pub owner: Option<String>,
    pub id: Id,
    pub rule: RuleInput,
}

pub(super) enum InboxRowKind {
    Categorize(Option<Suggestion>),
    Receipt(Receipt),
    Duplicate {
        other_id: Id,
        entered_by: Option<String>,
    },
}

pub(super) struct InboxRow {
    pub id: Id,
    pub transaction_id: Id,
    pub kind: InboxRowKind,
}

/// A proposal and what the pretend server keeps beside it.
pub(super) struct StoredProposal {
    pub proposal: Proposal,
    /// What it would change as the budget stands now, when the stored preview is behind.
    pub fresh: Option<ProposalPreview>,
}

/// The whole pretend server: one budget, held in memory, changed by the same calls a real
/// one answers.
pub(super) struct State {
    pub next_id: u64,
    pub groups: Vec<GroupRow>,
    pub categories: Vec<CategoryRow>,
    pub budgets: Vec<BudgetCell>,
    /// What each month keeps back for the next.
    pub holds: Vec<(Month, i64)>,
    pub goal: Option<(Id, i64)>,
    pub accounts: Vec<AccountRow>,
    pub connections: Vec<ConnectionRow>,
    pub bank_accounts: Vec<ProviderRow>,
    /// Whether a sync was asked for: the fixture's clock stands still, so the next waits.
    pub is_sync_asked: bool,
    /// The reads of the accounts a requested sync still lasts; the last one finishes it.
    pub sync_reads_left: u8,
    /// Whether the bridge's day of requests is used up, so no bank can be asked.
    pub is_bridge_spent: bool,
    /// The transactions a bank brought in.
    pub imported: BTreeSet<Id>,
    pub transactions: Vec<TxRow>,
    pub ignored: Vec<crate::ignored::Ignored>,
    pub categorized_at: std::collections::BTreeMap<Id, String>,
    pub payees: Vec<PayeeRow>,
    pub rules: Vec<RuleRow>,
    pub inbox: Vec<InboxRow>,
    /// The merges that stand and the pairs said to be two purchases.
    pub merges: MergeBook,
    /// Newest first.
    pub proposals: Vec<StoredProposal>,
    pub recurring: Vec<RecurringRow>,
    /// Open, confirmed and dismissed alike, as the server keeps them.
    pub recurring_suggestions: Vec<SuggestionRow>,
    pub mail: MailBook,
    pub reference: ReferenceBook,
}

impl State {
    pub fn new_id(&mut self, prefix: &str) -> Id {
        self.next_id += 1;
        format!("{prefix}-{}", self.next_id)
    }

    pub fn category_name(&self, id: &str) -> Option<String> {
        self.categories
            .iter()
            .find(|category| category.id == id)
            .map(|category| category.name.clone())
    }

    pub fn account_name(&self, id: &str) -> Option<String> {
        self.accounts
            .iter()
            .find(|account| account.id == id)
            .map(|account| account.name.clone())
    }

    pub fn payee_name(&self, id: &str) -> Option<String> {
        self.payees
            .iter()
            .find(|payee| payee.id == id)
            .map(|payee| payee.name.clone())
    }

    pub fn ensure_category(&self, id: &str) -> Outcome {
        self.category_name(id)
            .map(drop)
            .ok_or_else(|| BackendError::invalid("No such category"))
    }

    pub fn ensure_account(&self, id: &str) -> Outcome {
        self.account_name(id)
            .map(drop)
            .ok_or_else(|| BackendError::invalid("No such account"))
    }

    pub fn is_income_category(&self, id: &str) -> bool {
        self.categories
            .iter()
            .find(|category| category.id == id)
            .and_then(|category| {
                self.groups
                    .iter()
                    .find(|group| group.id == category.group_id)
            })
            .is_some_and(|group| group.is_income)
    }

    /// The payee of that name, made if it is new. An empty name is no payee.
    pub fn payee_for(&mut self, name: &str) -> Option<Id> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        if let Some(payee) = self
            .payees
            .iter()
            .find(|payee| payee.name.eq_ignore_ascii_case(name))
        {
            return Some(payee.id.clone());
        }
        let id = self.new_id("payee");
        self.payees.push(PayeeRow {
            id: id.clone(),
            name: name.to_owned(),
        });
        Some(id)
    }
}

/// A name a person typed for something: trimmed, not empty, not absurdly long.
pub(super) fn clean_name(name: &str) -> Outcome<String> {
    let name = name.trim();
    if name.is_empty() {
        Err(BackendError::invalid("Enter a name"))
    } else if name.chars().count() > 100 {
        Err(BackendError::invalid("A name is 100 characters at most"))
    } else {
        Ok(name.to_owned())
    }
}
