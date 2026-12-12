//! The operations on `server.db`. Inputs are validated here, before any statement runs.

mod account_kinds;
mod activity_log;
mod api_key_pages;
mod api_keys;
mod bank_account_links;
mod bank_connections;
mod bank_requests;
mod bank_setup_attempts;
mod bank_token_claims;
mod declared_rows;
mod distinct_transactions;
mod error;
mod file_access;
mod file_changes;
mod file_lists;
mod files;
mod ids;
mod ignored_transactions;
mod inbox_findings;
mod inbox_item_changes;
mod inbox_items;
mod inbox_pages;
mod live_copies;
mod mail_links;
mod mcp_grants;
mod notice_changes;
mod notice_pages;
mod notices;
mod pending_requests;
mod proposal_changes;
mod proposal_pages;
mod proposals;
mod receipts;
mod recurring_decisions;
mod recurring_items;
mod recurring_suggestions;
mod savings_goals;
mod sessions;
mod snapshot;
mod sync_log;
mod transaction_merges;
mod user_changes;
mod users;
mod validate;

pub use account_kinds::{ACCOUNT_KINDS, account_kinds, set_account_kind};
pub use activity_log::{
    ActivityFilter, MAX_ACTIVITY_DETAIL_BYTES, NewActivity, page_activity, prune_activity,
    record_activity,
};
pub use api_key_pages::{filtered_api_keys, page_api_keys};
pub use api_keys::{
    MAX_API_KEYS_PER_USER, NewApiKey, find_api_key_by_hash, insert_api_key, list_api_keys,
    revoke_api_key, touch_api_key,
};
pub use bank_account_links::{
    BankInstitution, LinkReading, NewBankAccountLink, delete_bank_account_link,
    list_bank_account_links, record_link_balance, record_link_institution,
    record_link_starting_balance, upsert_bank_account_link,
};
pub use bank_connections::{
    BankSyncRecord, NewBankConnection, PROVIDER_SIMPLEFIN, delete_bank_connection,
    find_bank_connection, insert_bank_connection, list_all_bank_connections, list_bank_connections,
    record_bank_sync, replace_bank_access,
};
pub use bank_requests::{
    BankRequestUsage, MAX_BANK_REQUESTS_PER_DAY, bank_request_usage, bank_requests_wait,
    record_bank_requests, reserve_bank_requests,
};
pub use bank_setup_attempts::{is_setup_token_tried, record_setup_attempt};
pub use bank_token_claims::{find_token_claim, record_token_claim};
pub use declared_rows::{
    declared_notice_told, delete_declared_row, list_declared_rows, save_declared_row,
    set_declared_notice_told,
};
pub use distinct_transactions::{
    MAX_DISTINCT_PAIRS, delete_distinct_of, forget_distinct, list_distinct, remember_distinct,
};
pub use error::QueryError;
pub use file_access::{
    grant_file_access, has_file_access, list_access_candidates, list_file_access,
    revoke_file_access,
};
pub use file_changes::{
    NewFile, clear_file_group, insert_file, is_file_name, set_file_deleted, set_file_name,
    update_uploaded_file,
};
pub use file_lists::{FileUser, MAX_LISTED_FILES, list_file_users, list_visible_files};
pub use files::{find_file, list_synced_files, set_file_owner};
pub use ids::new_uuid;
pub use ignored_transactions::{
    IgnoreRecord, IgnoreSummary, has_ignored_members, ignored_page, ignored_transaction,
    remove_ignore_record, save_ignore_record,
};
pub use inbox_findings::{close_message_receipts, resolve_inbox_findings};
pub use inbox_item_changes::{
    prune_answered_inbox_items, refresh_inbox_payload, reopen_inbox_item, resolve_inbox_item,
    set_inbox_payload,
};
pub use inbox_items::{
    InboxCounts, MAX_INBOX_ITEMS, NewInboxItem, count_open_inbox_items, find_inbox_finding,
    find_inbox_item, list_open_inbox_items, open_inbox_item,
};
pub use inbox_pages::{
    InboxPage, MAX_FINDING_IDS, inbox_findings, page_open_inbox_items,
    rejected_receipt_transactions,
};
pub use live_copies::{ensure_live_copy, set_blob_current, set_live_copy_log_gap};
pub use mcp_grants::{
    active_mcp_grants, claim_mcp_credential, find_mcp_credential, issue_mcp_grant,
    revoke_mcp_grant, rotate_mcp_credentials,
};
pub use notice_changes::{dismiss_notice, dismiss_open_notices, mark_notice_read, prune_notices};
pub use notice_pages::page_notices;
pub use notices::{
    MAX_NOTICE_DETAIL_BYTES, MAX_NOTICE_MESSAGE_CHARS, NOTICE_SEVERITIES, NewNotice, NoticeFilter,
    NoticeScope, count_unread_notices, is_notice_kept, is_notice_open, list_notices, report_notice,
};
pub use pending_requests::{
    MAX_PENDING_REQUESTS, NewPendingRequest, insert_pending_request, take_pending_request,
};
pub use proposal_changes::{
    decide_proposal, expire_proposals, fail_interrupted_proposals, prune_proposals,
    revise_proposal, settle_proposal,
};
pub use proposal_pages::{ProposalPage, page_proposals};
pub use proposals::{
    MAX_PROPOSAL_NOTE_CHARS, NewProposal, count_pending_proposals, find_proposal, insert_proposal,
};
pub use receipts::{ReceiptStats, receipt_stats};
pub use recurring_decisions::decided_recurring_fingerprints;
pub use recurring_items::{
    RecurringItemSet, RecurringRecord, delete_recurring_item, delete_recurring_items,
    recurring_items, set_recurring_item, set_recurring_items,
};
pub use recurring_suggestions::{
    FoundSeries, count_recurring_suggestions, keep_recurring_suggestions,
    move_recurring_suggestions, open_recurring_suggestions, page_recurring_suggestions,
    recurring_suggestions_in_state,
};
pub use savings_goals::{delete_savings_goal, find_savings_goal, set_savings_goal};
pub use sessions::{
    NewSession, delete_session, delete_sessions_of_user, find_session, insert_session,
    prune_sessions_expired_before,
};
pub use snapshot::snapshot_database;
pub use sync_log::{
    Appended, LogEntry, append_sync_messages, delete_sync_group, sync_log, sync_log_root,
    sync_messages_after, sync_messages_page, sync_snapshot,
};
pub use transaction_merges::{
    MAX_LISTED_MERGES, MergeRecord, NewMerge, StandingMerge, delete_merges, list_merges_before,
    list_merges_into, list_standing_merges, standing_merges,
};
pub use user_changes::{UserEdit, delete_user, update_user};
pub use users::{
    NewUser, count_users, find_owner, find_user, find_user_by_name, find_users, insert_user,
    list_users, set_display_name,
};
pub use validate::{MAX_IDS, MAX_NAME_CHARS, is_id};
