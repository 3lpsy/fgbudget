//! A budget's received mail in `server.db`: the messages and what became of them, their text
//! and attachments until retention, the mail rules, the mail account and transaction details.

mod details;
mod edit;
mod error;
mod followup;
mod message;
mod new;
mod outcome;
mod page;
mod read;
mod retention;
mod rules;
mod settings;
mod state;

#[cfg(test)]
mod tests;

pub use details::{Details, MAX_DETAILS_CHARS, fill_details, find_details, put_details};
pub use edit::{Correction, delete_messages, set_ignored, set_match_aside};
pub use error::MailError;
pub use followup::{ProposalWish, ReceiptWish, Wish, pending_wishes};
pub use message::{Choice, Message};
pub use new::{Inserted, NewAttachment, NewMessage, insert_message};
pub use outcome::{Outcome, Settled, set_proposal, settle};
pub use page::{MessagePage, page_messages};
pub use read::{
    Attachment, Counts, attachment_bytes, attachments, count_messages, find_message, find_messages,
    mail_by_transaction, message_text, messages_in_state, spoken_for, unmatched_since,
};
pub use retention::{prune_contents, prune_refused};
pub use rules::{
    MAX_RULES, NewRule, RuleEdit, StoredRule, compiled_rules, create_rule, delete_rule, find_rule,
    list_rules, move_rule, update_rule,
};
pub use settings::{mail_account, set_mail_account};
pub use state::{IgnoredBy, Reason, State};
