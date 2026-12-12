use async_trait::async_trait;

use super::Outcome;
use crate::{
    Id, MailBulkDone, MailBulkInput, MailDetail, MailMessage, MailPatch, MailQuery, MailRule,
    MailRuleInput, MailRulePatch, MailRuleTest, MailRuleTestResult, MailStoreInput, MailSummary,
    Page, PageRequest, TransactionDetails,
};

/// Received mail: forwarded messages, what became of each, the rules that sort them and a
/// transaction's long details. While the server has it off the reads answer empty (`enabled`
/// false) and one message's read and every write are refused as a switched-off feature.
#[async_trait(?Send)]
pub trait MailApi {
    async fn mail_summary(&self) -> Outcome<MailSummary>;
    /// Received, newest first, then by id.
    async fn mail_page(&self, query: MailQuery, page: PageRequest) -> Outcome<Page<MailMessage>>;
    async fn mail_message(&self, id: &str) -> Outcome<MailDetail>;
    /// Where a browser downloads one attachment. Not an endpoint call: a link's address.
    fn mail_attachment_href(&self, id: &str, index: u32) -> String;
    /// A message a person pastes, read at once.
    async fn paste_mail(&self, input: MailStoreInput) -> Outcome<MailDetail>;
    async fn update_mail(&self, id: &str, patch: MailPatch) -> Outcome<MailDetail>;
    /// Ties the message to a transaction the budget has.
    async fn assign_mail(&self, id: &str, transaction_id: &str) -> Outcome<MailDetail>;
    /// Makes the transaction a waiting message is about. Needs a signed-in person.
    async fn create_from_mail(&self, id: &str) -> Outcome<MailDetail>;
    /// Deletes the transaction made from it; the message waits again. Needs a signed-in person.
    async fn undo_mail(&self, id: &str) -> Outcome<MailDetail>;
    async fn delete_mail(&self, id: &str) -> Outcome;
    /// One action for many messages; the ones it cannot apply to are skipped with a reason.
    async fn bulk_mail(&self, input: MailBulkInput) -> Outcome<MailBulkDone>;
    /// The account a transaction made from mail goes in; `None` clears it.
    async fn set_mail_account(&self, account_id: Option<Id>) -> Outcome;
    /// In their order: the first whose conditions all hold takes a message.
    async fn mail_rules_page(&self, page: PageRequest) -> Outcome<Page<MailRule>>;
    async fn create_mail_rule(&self, input: MailRuleInput) -> Outcome<MailRule>;
    async fn update_mail_rule(&self, id: &str, patch: MailRulePatch) -> Outcome<MailRule>;
    async fn delete_mail_rule(&self, id: &str) -> Outcome;
    /// Puts the rule at `position`, from 0; past the end is last.
    async fn move_mail_rule(&self, id: &str, position: u32) -> Outcome;
    /// Which of a drafted rule's conditions hold for a stored message. Nothing is written.
    async fn test_mail_rule(&self, test: MailRuleTest) -> Outcome<MailRuleTestResult>;
    async fn transaction_details(&self, id: &str) -> Outcome<TransactionDetails>;
    /// The whole text; empty removes it.
    async fn set_transaction_details(&self, id: &str, text: String) -> Outcome<TransactionDetails>;
}
