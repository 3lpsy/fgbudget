use async_trait::async_trait;
use fgbudget_webui_model::{
    Id, MailApi, MailBulkDone, MailBulkInput, MailDetail, MailMessage, MailPatch, MailQuery,
    MailRule, MailRuleInput, MailRulePatch, MailRuleTest, MailRuleTestResult, MailSettingsInput,
    MailState, MailStoreInput, MailSummary, Page, PageRequest, TransactionDetails,
    TransactionDetailsInput,
};
use serde::Serialize;

use crate::client::{HttpBackend, Outcome};
use crate::query::{Query, segment};
use crate::{Method, Transport};

/// The two pairs every paged list reads: how many, and where the page before ended.
fn paged(path: Query, page: &PageRequest) -> Query {
    path.with_some("size", page.size.map(|size| size.to_string()))
        .with_some("after", page.after.as_deref())
}

fn message_path(id: &str) -> String {
    format!("/mail/messages/{}", segment(id))
}

fn rule_path(id: &str) -> String {
    format!("/mail/rules/{}", segment(id))
}

#[derive(Serialize)]
struct Assign<'a> {
    transaction_id: &'a str,
}

#[derive(Serialize)]
struct Move {
    position: u32,
}

#[async_trait(?Send)]
impl<T: Transport> MailApi for HttpBackend<T> {
    async fn mail_summary(&self) -> Outcome<MailSummary> {
        self.get(self.scoped("/mail/summary")).await
    }

    async fn mail_page(&self, query: MailQuery, page: PageRequest) -> Outcome<Page<MailMessage>> {
        let search = Some(query.search.trim()).filter(|text| !text.is_empty());
        let path = self
            .scoped("/mail/page")
            .with_some("state", query.state.map(MailState::as_str))
            .with_some("search", search);
        self.get(paged(path, &page)).await
    }

    async fn mail_message(&self, id: &str) -> Outcome<MailDetail> {
        self.get(self.scoped(&message_path(id))).await
    }

    fn mail_attachment_href(&self, id: &str, index: u32) -> String {
        let path = format!("{}/attachments/{index}", message_path(id));
        self.scoped(&path).finish()
    }

    async fn paste_mail(&self, input: MailStoreInput) -> Outcome<MailDetail> {
        self.send(Method::Post, self.scoped("/mail").long(), &input)
            .await
    }

    async fn update_mail(&self, id: &str, patch: MailPatch) -> Outcome<MailDetail> {
        self.send(Method::Patch, self.scoped(&message_path(id)), &patch)
            .await
    }

    async fn assign_mail(&self, id: &str, transaction_id: &str) -> Outcome<MailDetail> {
        let path = format!("{}/assign", message_path(id));
        self.send(Method::Post, self.scoped(&path), &Assign { transaction_id })
            .await
    }

    async fn create_from_mail(&self, id: &str) -> Outcome<MailDetail> {
        let path = format!("{}/create", message_path(id));
        self.ask(Method::Post, self.scoped(&path)).await
    }

    async fn undo_mail(&self, id: &str) -> Outcome<MailDetail> {
        let path = format!("{}/undo", message_path(id));
        self.ask(Method::Post, self.scoped(&path)).await
    }

    async fn delete_mail(&self, id: &str) -> Outcome {
        self.bare(Method::Delete, self.scoped(&message_path(id)))
            .await
    }

    async fn bulk_mail(&self, input: MailBulkInput) -> Outcome<MailBulkDone> {
        self.send(Method::Post, self.scoped("/mail/bulk").long(), &input)
            .await
    }

    async fn set_mail_account(&self, account_id: Option<Id>) -> Outcome {
        let body = MailSettingsInput { account_id };
        self.done(Method::Put, self.scoped("/mail/settings"), &body)
            .await
    }

    async fn mail_rules_page(&self, page: PageRequest) -> Outcome<Page<MailRule>> {
        self.get(paged(self.scoped("/mail/rules/page"), &page))
            .await
    }

    async fn create_mail_rule(&self, input: MailRuleInput) -> Outcome<MailRule> {
        self.send(Method::Post, self.scoped("/mail/rules"), &input)
            .await
    }

    async fn update_mail_rule(&self, id: &str, patch: MailRulePatch) -> Outcome<MailRule> {
        self.send(Method::Patch, self.scoped(&rule_path(id)), &patch)
            .await
    }

    async fn delete_mail_rule(&self, id: &str) -> Outcome {
        self.bare(Method::Delete, self.scoped(&rule_path(id))).await
    }

    async fn move_mail_rule(&self, id: &str, position: u32) -> Outcome {
        let path = format!("{}/move", rule_path(id));
        self.done(Method::Post, self.scoped(&path), &Move { position })
            .await
    }

    async fn test_mail_rule(&self, test: MailRuleTest) -> Outcome<MailRuleTestResult> {
        self.send(Method::Post, self.scoped("/mail/rules/test"), &test)
            .await
    }

    async fn transaction_details(&self, id: &str) -> Outcome<TransactionDetails> {
        let path = format!("/transactions/{}/details", segment(id));
        self.get(self.scoped(&path)).await
    }

    async fn set_transaction_details(&self, id: &str, text: String) -> Outcome<TransactionDetails> {
        let path = format!("/transactions/{}/details", segment(id));
        let body = TransactionDetailsInput { text };
        self.send(Method::Put, self.scoped(&path), &body).await
    }
}
