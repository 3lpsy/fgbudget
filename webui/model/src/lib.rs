//! What the pages render and the one trait they get it through. `fgbudget-webui-model-fixture`
//! implements the trait on invented data in memory; an HTTP client implements it against
//! `/api/v1/` (`docs/internal/API.md`), and `app` chooses between them in one line.

mod backend;
mod error;
mod size;
mod time;
mod types;

pub use backend::{
    AccountApi, AssistantApi, Backend, BudgetApi, CategoryApi, InboxApi, InboxWindow, LogApi,
    MailApi, MonthApi, NoticeApi, PageApi, PayeeApi, ProposalApi, ProposalWindow, RecurringApi,
    ReferenceApi, ReportApi, RuleApi, SessionApi, SettingsApi, TransactionApi, inbox_window,
    proposal_window, take_back,
};
pub use error::BackendError;
pub use size::size_words;
pub use time::{Clock, Date, InvalidDate, Month, ago, date_format, set_date_format};
pub use types::*;

pub use fgbudget_pseudo_category::{PseudoCategory, is_free_name, is_reserved_name};
pub use fgbudget_wire::{Averages, RecurringBreakdownData, RecurringRateRow};
