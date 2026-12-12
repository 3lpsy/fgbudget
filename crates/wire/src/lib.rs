//! The types of fgbudget's own API, one file per entity, with their validation.

mod accounts;
mod activity;
pub mod api;
mod api_keys;
mod assistant;
mod bank;
mod bank_range;
mod budget_changes;
mod bulk;
pub use budget_changes::BudgetChangeData;
mod categories;
mod category_usage;
mod checks;
mod inbox;
mod inbox_rescan;
pub use inbox_rescan::{
    InboxRescanData, InboxRescanResultData, InboxRescanSkipData, InboxRescanSkipReason,
};
mod locale;
mod logs;
mod mail;
mod mail_rules;
mod mail_writes;
mod mcp_grants;
mod merges;
mod months;
mod notices;
mod pages;
mod payees;
mod proposal_actions;
mod proposal_bulk;
mod proposals;
mod recurring;
mod recurring_breakdown;
mod recurring_writes;
mod reference;
mod reference_writes;
mod reports;
mod rules;
mod rum;
mod session;
mod settings;
mod status;
mod suggestions;
mod transactions;
mod validate;

pub use accounts::{
    AccountData, AccountKind, AccountStoreData, AccountSyncData, AccountUpdateData,
    CloseAccountData, ReconcileStoreData, ReconciliationData, SyncState,
};
pub use activity::ActivityData;
pub use api_keys::{ApiKeyCreatedData, ApiKeyData, ApiKeyPageQuery, ApiKeyStoreData};
pub use assistant::{
    ASSISTANT_MESSAGE_HARD_MAX, AssistantAskData, AssistantData, AssistantMessageData,
    AssistantRole, ConversationData, ConversationDetailData, ToolStepData, ToolStepOutcome,
    TurnData, TurnOutcome,
};
pub use bank::{
    BankConnectionData, BankConnectionsData, BankFeedData, BankInstitutionData, BankLinkPutData,
    BankTokenData, ProviderAccountData, ProviderAccountsData, ProviderAccountsPageData,
    SyncRequestData, SyncRequestState,
};
pub use bank_range::{
    BankRangeAccountData, BankRangeData, BankRangeExportData, BankRangeExportInputData,
    BankRangeReturnedData, BankRangeSyncData, BankSkipData,
};
pub use bulk::{
    BULK_HARD_MAX, BulkActionData, BulkPayeeData, BulkPreviousData, BulkRowData, BulkSkipData,
    BulkSkipReason, TransactionBulkData, TransactionBulkResultData,
};
pub use categories::{
    CategoryData, CategoryGroupData, CategoryMoveData, CategoryStoreData, GroupMoveData,
    GroupStoreData, MoveToQuery, NameHiddenUpdateData,
};
pub use category_usage::{
    CategoryUsageData, CategoryUsageQuery, CategoryUseData, TopPayeeData, TopPayeesQuery,
};
pub use fgbudget_wire_meta as meta;
pub use inbox::{
    AcceptData, AcceptedData, Confidence, InboxBulkActionData, InboxBulkData, InboxBulkResultData,
    InboxCountsData, InboxData, InboxItemData, InboxKindData, InboxMovedRuleData, InboxRulesData,
    ReceiptData, ReceiptLineData, ResolutionData, SuggestionData,
};
pub use locale::{LocaleData, ViewsData};
pub use logs::{LogEntryData, LogLevel, LogOrder, LogQuery};
pub use mail::{
    MailAnalysisData, MailAttachmentData, MailBulkResultData, MailCandidateData, MailDetailData,
    MailIgnoredBy, MailLineData, MailMessageData, MailReason, MailSkipData, MailSource, MailState,
    MailSummaryData, TransactionDetailsData,
};
pub use mail_rules::{
    MailActionsData, MailConditionData, MailConditionKind, MailReader, MailRuleData,
    MailRuleMoveData, MailRuleStoreData, MailRuleTestData, MailRuleTestResultData,
    MailRuleUpdateData,
};
pub use mail_writes::{
    MAX_DETAILS_CHARS, MailAssignData, MailBulkAction, MailBulkData, MailPageQuery,
    MailSettingsData, MailStoreData, MailUpdateData, TransactionDetailsStoreData,
};
pub use mcp_grants::{McpGrantData, McpPolicyData};
pub use merges::{
    ConfirmTransferData, MergeCandidateData, MergeCandidatesData, MergeKind, MergeSource,
    MergeStoreData, MergedData, SplitApartData,
};
pub use months::{
    BudgetMonthData, ExpenseCategoryData, ExpenseGroupData, HoldPutData, IncomeCategoryData,
    IncomeGroupData, MonthCategoryUpdateData, MonthSummaryData, MoveMoneyData, SavingsGoalData,
    SavingsGoalPutData, SavingsGoalStoreData, UncategorizedData,
};
pub use notices::{NoticeCountData, NoticeData, NoticeQuery, NoticeSeverity};
pub use pages::{
    ActivityPageQuery, InboxKindName, InboxPageQuery, LogPageQuery, NoticePageQuery,
    ProposalPageQuery, RecurringPageQuery, RecurringUpcomingQuery, ScopedPageQuery,
    SearchPageQuery,
};
pub use payees::{MergePayeesData, PayeeData, PayeeStoreData};
pub use proposal_actions::ProposalActionData;
pub use proposal_bulk::{
    ProposalBulkActionData, ProposalBulkData, ProposalBulkResultData, ProposalSkipData,
    ProposalSkipReason,
};
pub use proposals::{
    ProposalApproveQuery, ProposalCountsData, ProposalData, ProposalDecisionData, ProposalOrigin,
    ProposalPreviewData, ProposalRowData, ProposalState, ProposalStoreData, ProposalUndoData,
};
pub use recurring::{
    RecurringCadence, RecurringChargeData, RecurringCommitmentData, RecurringCommitmentsData,
    RecurringDueData, RecurringFlagsData, RecurringItemData, RecurringItemDetailData,
    RecurringPriceChangeData, RecurringScanData, RecurringStatus, RecurringSuggestionData,
    RecurringSummaryData, RecurringUpcomingData,
};
pub use recurring_breakdown::{Averages, RecurringBreakdownData, RecurringRateRow};
pub use recurring_writes::{
    RecurringDecideData, RecurringDecideResultData, RecurringDecision, RecurringItemStoreData,
    RecurringItemUpdateData, RecurringUndoData,
};
pub use reference::{
    ReferenceContextData, ReferenceCountsData, ReferenceDecidedBy, ReferenceDetailData,
    ReferenceDocumentData, ReferenceJobData, ReferenceJobFailure, ReferenceJobState,
    ReferenceLifespan, ReferencePassageData, ReferencePdfText, ReferenceResultData,
    ReferenceRuleData, ReferenceScopeData, ReferenceSource, ReferenceState, ReferenceSummaryData,
};
pub use reference_writes::{
    ReferenceContextTestData, ReferenceJobStoreData, ReferencePageQuery, ReferenceStoreData,
    ReferenceUpdateData,
};
pub use reports::{CategorySeriesData, PlanPointData, SpendingQuery, SpendingReportData};
pub use rules::{
    ActionData, ActionField, ConditionData, ConditionField, ConditionOp, RuleData, RuleMatch,
    RuleRecurringData, RuleStoreData,
};
pub use rum::{RumConfigData, UiRum};
pub use session::{
    BudgetData, BudgetRefData, BudgetStoreData, ServerRole, SessionData, SignInData, UserData,
};
pub use settings::{
    AboutData, CategorizerData, FeaturesData, MemberData, MemberRole, ProposalSettingsData,
    ReceiptInboxData, RecurringSettingsData, ServerConfigData, ServerConfigInput,
    ServerSettingData, SettingKind, SettingSource, SettingUnit,
};
pub use status::{BudgetJobData, BudgetJobsData, JobData, LogBufferData, StatusData};
pub use suggestions::{
    SUGGEST_HARD_MAX, SuggestedData, SuggestionDraftData, SuggestionError, SuggestionItemData,
    SuggestionsData, SuggestionsResultData,
};
pub use transactions::{
    IgnoredTransactionData, SortDirection, SplitData, SplitStoreData, TransactionData,
    TransactionPageData, TransactionQuery, TransactionSort, TransactionStoreData,
    TransactionSummaryData, TransactionSummaryQuery,
};

#[cfg(test)]
mod tests;
