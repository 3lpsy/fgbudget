use super::{
    AccountApi, AssistantApi, BudgetApi, CategoryApi, InboxApi, LogApi, MailApi, MonthApi,
    NoticeApi, PageApi, PayeeApi, ProposalApi, RecurringApi, ReferenceApi, ReportApi, RuleApi,
    SessionApi, SettingsApi, TransactionApi,
};

/// Everything the pages ask of a server: one trait per section of `docs/internal/API.md`, one
/// method per endpoint, in the document's order, so the two are checked line by line.
pub trait Backend:
    SessionApi
    + BudgetApi
    + MonthApi
    + CategoryApi
    + AccountApi
    + TransactionApi
    + PayeeApi
    + RuleApi
    + InboxApi
    + ProposalApi
    + RecurringApi
    + MailApi
    + ReferenceApi
    + AssistantApi
    + ReportApi
    + SettingsApi
    + NoticeApi
    + LogApi
    + PageApi
{
}

impl<T> Backend for T where
    T: SessionApi
        + BudgetApi
        + MonthApi
        + CategoryApi
        + AccountApi
        + TransactionApi
        + PayeeApi
        + RuleApi
        + InboxApi
        + ProposalApi
        + RecurringApi
        + MailApi
        + ReferenceApi
        + AssistantApi
        + ReportApi
        + SettingsApi
        + NoticeApi
        + LogApi
        + PageApi
{
}
