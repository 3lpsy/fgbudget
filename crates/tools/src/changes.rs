use crate::{
    props::{BUDGET, NOTE},
    schema::{ID, MONTH, Prop, typed},
    tool::{Class, Job, Need, Tool},
};
use fgbudget_wire as wire;
use fgbudget_wire_meta::ApiError;
use serde_json::Value as Json;
use validator::Validate;

const ROW: Prop = Prop::required("id", "ID of the record to change.", ID);
const EXTERNAL: Prop = Prop::required(
    "external_id",
    "The provider account ID.",
    crate::schema::words(256),
);
const WHEN: Prop = Prop::required("month", "Budget month as YYYY-MM.", MONTH);
const TARGET: Prop = Prop::required("budget", "Budget ID from list_budgets.", ID);

macro_rules! input {
    ($type:ident) => {
        Prop::required("data", "Fields to change.", typed::<wire::$type>())
    };
}

macro_rules! changes {
    ($($name:literal, $title:literal, [$($need:expr),*], [$($prop:expr),*];)*) => { &[$(Tool {
        name:$name,title:$title,description:$title,class:Class::Write,needs:&[Need::DirectWrites,$($need),*],
        props:&[TARGET, $($prop),*],job:Job::Change($name),
    }),*] }
}
macro_rules! proposals {
    ($($name:literal, $title:literal, [$($need:expr),*], [$($prop:expr),*];)*) => { &[$(Tool {
        name:concat!("propose_", $name),title:concat!("Propose: ",$title),
        description:concat!($title," File a proposal that a person approves before anything changes."),
        class:Class::Propose,needs:&[Need::Proposals,$($need),*],props:&[BUDGET, NOTE,$($prop),*],
        job:Job::ProposeChange($name),
    }),*] }
}

pub(crate) fn command(kind: &str, mut args: Json) -> Result<wire::BudgetChangeData, ApiError> {
    let fields = args
        .as_object_mut()
        .ok_or_else(|| ApiError::invalid("Expected arguments"))?;
    fields.remove("budget");
    fields.remove("note");
    fields.insert("operation".into(), Json::from(kind));
    let change: wire::BudgetChangeData = serde_json::from_value(args)
        .map_err(|_| ApiError::invalid("Arguments do not fit this change"))?;
    change.validate()?;
    Ok(change)
}

macro_rules! catalog {
    (shared { $($sname:literal,$stitle:literal,$sneed:tt,$sprop:tt;)* }
     existing_proposal { $($wname:literal,$wtitle:literal,$wneed:tt,$wprop:tt;)* }) => {
        pub(super) static WRITES:&[Tool]=changes! {
            $($sname,$stitle,$sneed,$sprop;)*
            $($wname,$wtitle,$wneed,$wprop;)*
        };
        pub(super) static PROPOSALS:&[Tool]=proposals! {
            $($sname,$stitle,$sneed,$sprop;)*
        };
    };
}

catalog! {
    shared {
        "link_bank_account","Link a provider account to a budget account.",[Need::Bank],[ROW,EXTERNAL,Prop::required("data","The budget account and sync start.",typed::<wire::BankLinkPutData>())];
        "unlink_bank_account","Remove the provider account link.",[Need::Bank],[ROW,EXTERNAL];
        "disconnect_bank","Remove the bank connection.",[Need::Bank],[ROW];
        "dismiss_notice", "Dismiss notice.", [], [ROW];
        "mark_notice_read", "Mark notice read.", [], [ROW];
        "create_account", "Create account.", [], [input!(AccountStoreData)];
        "update_account", "Update account.", [], [ROW, input!(AccountUpdateData)];
        "close_account", "Close account.", [], [ROW, input!(CloseAccountData)];
        "reopen_account", "Reopen account.", [], [ROW];
        "reconcile_account", "Reconcile account.", [], [ROW, input!(ReconcileStoreData)];
        "create_payee", "Create payee.", [], [input!(PayeeStoreData)];
        "rename_payee", "Rename payee.", [], [ROW, input!(PayeeStoreData)];
        "delete_payee", "Delete payee.", [], [ROW];
        "merge_payees", "Merge payees.", [], [ROW, input!(MergePayeesData)];
        "sync_bank_accounts", "Sync bank accounts.", [Need::Bank], [];
        "create_category_group", "Create category group.", [], [input!(GroupStoreData)];
        "update_category_group", "Update category group.", [], [ROW, input!(NameHiddenUpdateData)];
        "delete_category_group", "Delete category group.", [], [ROW, input!(MoveToQuery)];
        "move_category_group", "Move category group.", [], [ROW, input!(GroupMoveData)];
        "update_category", "Update category.", [], [ROW, input!(NameHiddenUpdateData)];
        "delete_category", "Delete category.", [], [ROW, input!(MoveToQuery)];
        "set_month_category", "Set month category.", [], [WHEN, ROW, input!(MonthCategoryUpdateData)];
        "move_budgeted_money", "Move budgeted money.", [], [WHEN, input!(MoveMoneyData)];
        "set_budget_hold", "Hold money for the next month.", [], [WHEN, input!(HoldPutData)];
        "release_budget_hold", "Release budget hold.", [], [WHEN];
        "set_savings_goal", "Set savings goal.", [], [Prop::nullable("data","The change to make.",typed::<wire::SavingsGoalPutData>())];
        "record_transaction", "Record a transaction with splits or a transfer. Reuse the same transaction UUID on retries.", [], [ROW, input!(TransactionStoreData)];
        "update_transaction", "Update transaction.", [], [ROW, input!(TransactionStoreData)];
        "delete_transaction", "Delete transaction.", [], [ROW];
        "edit_transactions", "Apply a bulk transaction action to the selected IDs or matching rows. Includes undo via restore.", [], [input!(TransactionBulkData)];
        "ignore_transaction", "Ignore transaction.", [], [ROW];
        "restore_ignored_transaction", "Restore ignored transaction.", [], [ROW];
        "confirm_credit_payment", "Confirm a credit payment with its funding account and chosen counterpart, or create the missing side.", [], [ROW, input!(ConfirmTransferData)];
        "split_apart_transactions", "Split apart transactions.", [], [ROW];
        "set_transaction_details", "Set transaction details.", [Need::Mail], [ROW, input!(TransactionDetailsStoreData)];
        "resolve_inbox_item", "Resolve inbox item.", [Need::Inbox], [ROW, input!(ResolutionData)];
        "resolve_inbox_items", "Resolve inbox items.", [Need::Inbox], [input!(InboxBulkData)];
        "create_recurring_item", "Create a recurring rule with payee, amount or signed range, cadence and matching date policy.", [Need::Recurring], [input!(RecurringItemStoreData)];
        "update_recurring_item", "Update recurring item.", [Need::Recurring], [ROW, input!(RecurringItemUpdateData)];
        "delete_recurring_item", "Delete recurring item.", [Need::Recurring], [ROW];
        "decide_recurring_suggestions", "Decide recurring suggestions.", [Need::Recurring], [input!(RecurringDecideData)];
        "undo_recurring_decision", "Undo recurring decision.", [Need::Recurring], [input!(RecurringUndoData)];
        "scan_recurring", "Rescan for recurring payments.", [Need::Recurring], [];
        "create_reference_document", "Create reference document.", [Need::Reference], [input!(ReferenceStoreData)];
        "update_reference_document", "Update reference document.", [Need::Reference], [ROW, input!(ReferenceUpdateData)];
        "delete_reference_document", "Delete reference document.", [Need::Reference], [ROW];
        "start_reference_job", "Use a reference document to propose transaction categories.", [Need::Reference], [ROW, input!(ReferenceJobStoreData)];
        "receive_mail", "Import a pasted receipt for extraction and matching.", [Need::Mail], [input!(MailStoreData)];
        "update_mail_message", "Update mail message.", [Need::Mail], [ROW, input!(MailUpdateData)];
        "assign_mail_message", "Assign mail message.", [Need::Mail], [ROW, input!(MailAssignData)];
        "record_mail_transaction", "Record mail transaction.", [Need::Mail], [ROW];
        "undo_mail_match", "Undo mail match.", [Need::Mail], [ROW];
        "delete_mail_message", "Delete mail message.", [Need::Mail], [ROW];
        "process_mail_messages", "Process mail messages.", [Need::Mail], [input!(MailBulkData)];
        "set_mail_settings", "Set mail settings.", [Need::Mail], [input!(MailSettingsData)];
        "create_mail_rule", "Create mail rule.", [Need::Mail], [input!(MailRuleStoreData)];
        "update_mail_rule", "Update mail rule.", [Need::Mail], [ROW, input!(MailRuleUpdateData)];
        "delete_mail_rule", "Delete mail rule.", [Need::Mail], [ROW];
        "move_mail_rule", "Move mail rule.", [Need::Mail], [ROW, input!(MailRuleMoveData)];
    }
    existing_proposal {
        "create_category", "Create category.", [], [input!(CategoryStoreData)];
        "move_category", "Move category.", [], [ROW, input!(CategoryMoveData)];
        "create_rule", "Create rule.", [], [input!(RuleStoreData)];
        "update_rule", "Update rule.", [], [ROW, input!(RuleStoreData)];
        "delete_rule", "Delete rule.", [], [ROW];
        "merge_transactions", "Merge transactions.", [], [ROW, input!(MergeStoreData)];
        "link_transfer", "Link transfer.", [], [ROW, input!(MergeStoreData)];
        "accept_inbox", "Accept inbox.", [Need::Inbox], [input!(AcceptData)];
    }
}
