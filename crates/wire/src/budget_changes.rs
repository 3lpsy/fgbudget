use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationErrors};

use crate::{
    checks::done,
    validate::{invalid, validate_id},
};

macro_rules! budget_changes {
    ($( $kind:ident ($name:literal) { $($key:ident,)* $(; $data:ident: $body:ident)? } ),+ $(,)?) => {
        /// The closed set of budget changes accepted from agents and reviewed by people.
        #[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
        #[serde(tag="operation", rename_all="snake_case",deny_unknown_fields)]
        pub enum BudgetChangeData {
            $( $kind { $($key: String,)* $($data:crate::$body,)? }, )+
        }
        impl BudgetChangeData {
            pub fn kind(&self) -> &'static str {
                match self { $( Self::$kind {..} => $name, )+ }
            }
        }
        impl Validate for BudgetChangeData {
            fn validate(&self) -> Result<(),ValidationErrors> {
                let mut errors = ValidationErrors::new();
                match self {
                    $(Self::$kind { $($key,)* $($data,)? } => {
                        $(validate_key(&mut errors,stringify!($key),$key);)*
                        $($data.validate()?;)?
                    }),+
                }
                done(errors)
            }
        }
    }
}
fn validate_key(errors: &mut ValidationErrors, field: &'static str, value: &str) {
    if field == "month" {
        if !is_valid_month(value) {
            errors.add(field, invalid("Use YYYY-MM for a budget month"));
        }
    } else if field == "external_id" {
        if value.is_empty() || value.chars().count() > 256 || value.chars().any(char::is_control) {
            errors.add(field, invalid("Invalid provider account ID"));
        }
    } else if let Err(error) = validate_id(value) {
        errors.add(field, error);
    }
}
fn is_valid_month(value: &str) -> bool {
    let Some((year, month)) = value.split_once('-') else {
        return false;
    };
    year.len() == 4
        && year.bytes().all(|c| c.is_ascii_digit())
        && month.len() == 2
        && (1..=12).contains(&month.parse::<u8>().unwrap_or(0))
}

budget_changes! {
    LinkBankAccount("link_bank_account"){ id, external_id, ; data: BankLinkPutData },
    UnlinkBankAccount("unlink_bank_account"){ id, external_id, },
    DisconnectBank("disconnect_bank"){ id, },
    DismissNotice("dismiss_notice") { id, },
    MarkNoticeRead("mark_notice_read") { id, },
    CreateAccount("create_account") { ; data: AccountStoreData },
    UpdateAccount("update_account") { id, ; data: AccountUpdateData },
    CloseAccount("close_account") { id, ; data: CloseAccountData },
    ReopenAccount("reopen_account") { id,  },
    ReconcileAccount("reconcile_account") { id, ; data: ReconcileStoreData },
    CreatePayee("create_payee") { ; data: PayeeStoreData },
    RenamePayee("rename_payee") { id, ; data: PayeeStoreData },
    DeletePayee("delete_payee") { id,  },
    MergePayees("merge_payees") { id, ; data: MergePayeesData },
    SyncBankAccounts("sync_bank_accounts") {  },
    CreateCategoryGroup("create_category_group") { ; data: GroupStoreData },
    UpdateCategoryGroup("update_category_group") { id, ; data: NameHiddenUpdateData },
    DeleteCategoryGroup("delete_category_group") { id, ; data: MoveToQuery },
    MoveCategoryGroup("move_category_group") { id, ; data: GroupMoveData },
    CreateCategory("create_category") { ; data: CategoryStoreData },
    UpdateCategory("update_category") { id, ; data: NameHiddenUpdateData },
    DeleteCategory("delete_category") { id, ; data: MoveToQuery },
    MoveCategory("move_category") { id, ; data: CategoryMoveData },
    SetMonthCategory("set_month_category") { month, id, ; data: MonthCategoryUpdateData },
    MoveBudgetedMoney("move_budgeted_money") { month, ; data: MoveMoneyData },
    SetBudgetHold("set_budget_hold") { month, ; data: HoldPutData },
    ReleaseBudgetHold("release_budget_hold") { month,  },
    SetSavingsGoal("set_savings_goal") { ; data: SavingsGoalPutData },
    CreateRule("create_rule") { ; data: RuleStoreData },
    UpdateRule("update_rule") { id, ; data: RuleStoreData },
    DeleteRule("delete_rule") { id,  },
    RecordTransaction("record_transaction") { id, ; data: TransactionStoreData },
    UpdateTransaction("update_transaction") { id, ; data: TransactionStoreData },
    DeleteTransaction("delete_transaction") { id,  },
    EditTransactions("edit_transactions") { ; data: TransactionBulkData },
    IgnoreTransaction("ignore_transaction") { id,  },
    RestoreIgnoredTransaction("restore_ignored_transaction") { id,  },
    ConfirmCreditPayment("confirm_credit_payment") { id, ; data: ConfirmTransferData },
    MergeTransactions("merge_transactions") { id, ; data: MergeStoreData },
    LinkTransfer("link_transfer") { id, ; data: MergeStoreData },
    SplitApartTransactions("split_apart_transactions") { id,  },
    SetTransactionDetails("set_transaction_details") { id, ; data: TransactionDetailsStoreData },
    ResolveInboxItem("resolve_inbox_item") { id, ; data: ResolutionData },
    ResolveInboxItems("resolve_inbox_items") { ; data: InboxBulkData },
    AcceptInbox("accept_inbox") { ; data: AcceptData },
    CreateRecurringItem("create_recurring_item") { ; data: RecurringItemStoreData },
    UpdateRecurringItem("update_recurring_item") { id, ; data: RecurringItemUpdateData },
    DeleteRecurringItem("delete_recurring_item") { id,  },
    DecideRecurringSuggestions("decide_recurring_suggestions") { ; data: RecurringDecideData },
    UndoRecurringDecision("undo_recurring_decision") { ; data: RecurringUndoData },
    ScanRecurring("scan_recurring") {  },
    CreateReferenceDocument("create_reference_document") { ; data: ReferenceStoreData },
    UpdateReferenceDocument("update_reference_document") { id, ; data: ReferenceUpdateData },
    DeleteReferenceDocument("delete_reference_document") { id,  },
    StartReferenceJob("start_reference_job") { id, ; data: ReferenceJobStoreData },
    ReceiveMail("receive_mail") { ; data: MailStoreData },
    UpdateMailMessage("update_mail_message") { id, ; data: MailUpdateData },
    AssignMailMessage("assign_mail_message") { id, ; data: MailAssignData },
    RecordMailTransaction("record_mail_transaction") { id,  },
    UndoMailMatch("undo_mail_match") { id,  },
    DeleteMailMessage("delete_mail_message") { id,  },
    ProcessMailMessages("process_mail_messages") { ; data: MailBulkData },
    SetMailSettings("set_mail_settings") { ; data: MailSettingsData },
    CreateMailRule("create_mail_rule") { ; data: MailRuleStoreData },
    UpdateMailRule("update_mail_rule") { id, ; data: MailRuleUpdateData },
    DeleteMailRule("delete_mail_rule") { id,  },
    MoveMailRule("move_mail_rule") { id, ; data: MailRuleMoveData },
}
