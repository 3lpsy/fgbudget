//! Received mail on the pretend server: read and changed as the server does, and empty or
//! refused as switched off on a server without the feature. The model is on with the rest.
use async_trait::async_trait;

use crate::backend::FixtureBackend;
use crate::pages::{cut, nothing};
use crate::state::Outcome;
use fgbudget_webui_model::{
    Id, MailApi, MailBulkDone, MailBulkInput, MailDetail, MailMessage, MailPatch, MailQuery,
    MailRule, MailRuleInput, MailRulePatch, MailRuleTest, MailRuleTestResult, MailStoreInput,
    MailSummary, Page, PageRequest, TransactionDetails,
};

#[async_trait(?Send)]
impl MailApi for FixtureBackend {
    async fn mail_summary(&self) -> Outcome<MailSummary> {
        let is_on = self.has_features;
        self.read(|state| match is_on {
            true => Ok(state.mail_summary(is_on)),
            false => Ok(MailSummary::default()),
        })
    }

    async fn mail_page(&self, query: MailQuery, page: PageRequest) -> Outcome<Page<MailMessage>> {
        let is_on = self.has_features;
        self.read(|state| {
            let found = state.mail_listed(&query)?;
            match is_on {
                true => cut(found, &page, |row| row.id.clone()),
                false => nothing(&page),
            }
        })
    }

    async fn mail_message(&self, id: &str) -> Outcome<MailDetail> {
        self.read(|state| {
            self.ensure_feature()?;
            state.mail_detail(id)
        })
    }

    fn mail_attachment_href(&self, id: &str, index: u32) -> String {
        format!("/api/v1/mail/messages/{id}/attachments/{index}")
    }

    async fn paste_mail(&self, input: MailStoreInput) -> Outcome<MailDetail> {
        let is_model_on = self.has_features;
        self.act(|state| {
            let id = state.paste_mail(input, is_model_on)?;
            state.mail_detail(&id)
        })
    }

    async fn update_mail(&self, id: &str, patch: MailPatch) -> Outcome<MailDetail> {
        self.act(|state| {
            state.update_mail(id, patch)?;
            state.mail_detail(id)
        })
    }

    async fn assign_mail(&self, id: &str, transaction_id: &str) -> Outcome<MailDetail> {
        self.act(|state| {
            state.assign_mail(id, transaction_id)?;
            state.mail_detail(id)
        })
    }

    async fn create_from_mail(&self, id: &str) -> Outcome<MailDetail> {
        self.act(|state| {
            state.create_from_mail(id)?;
            state.mail_detail(id)
        })
    }

    async fn undo_mail(&self, id: &str) -> Outcome<MailDetail> {
        self.act(|state| {
            state.undo_mail(id)?;
            state.mail_detail(id)
        })
    }

    async fn delete_mail(&self, id: &str) -> Outcome {
        self.act(|state| state.delete_mail(id))
    }

    async fn bulk_mail(&self, input: MailBulkInput) -> Outcome<MailBulkDone> {
        let is_model_on = self.has_features;
        self.act(|state| state.bulk_mail(input, is_model_on))
    }

    async fn set_mail_account(&self, account_id: Option<Id>) -> Outcome {
        self.act(|state| state.set_mail_account(account_id))
    }

    async fn mail_rules_page(&self, page: PageRequest) -> Outcome<Page<MailRule>> {
        let is_on = self.has_features;
        self.read(|state| match is_on {
            true => cut(state.mail_rules(), &page, |rule| rule.id.clone()),
            false => nothing(&page),
        })
    }

    async fn create_mail_rule(&self, input: MailRuleInput) -> Outcome<MailRule> {
        self.act(|state| state.create_mail_rule(input))
    }

    async fn update_mail_rule(&self, id: &str, patch: MailRulePatch) -> Outcome<MailRule> {
        self.act(|state| state.update_mail_rule(id, patch))
    }

    async fn delete_mail_rule(&self, id: &str) -> Outcome {
        self.act(|state| state.delete_mail_rule(id))
    }

    async fn move_mail_rule(&self, id: &str, position: u32) -> Outcome {
        self.act(|state| state.move_mail_rule(id, position))
    }

    async fn test_mail_rule(&self, test: MailRuleTest) -> Outcome<MailRuleTestResult> {
        self.act(|state| state.test_mail_rule(&test))
    }

    async fn transaction_details(&self, id: &str) -> Outcome<TransactionDetails> {
        // The server answers empty details while mail is off, as its other reads do.
        self.read(|state| {
            let found = state.transaction_details(id)?;
            Ok(match self.has_features {
                true => found,
                false => TransactionDetails {
                    transaction_id: found.transaction_id,
                    ..TransactionDetails::default()
                },
            })
        })
    }

    async fn set_transaction_details(&self, id: &str, text: String) -> Outcome<TransactionDetails> {
        self.act(|state| {
            state.set_transaction_details(id, &text)?;
            state.transaction_details(id)
        })
    }
}
