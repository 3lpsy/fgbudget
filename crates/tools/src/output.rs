use serde_json::{Value as Json, json};

use crate::read::Read;
use crate::tool::{Job, Tool};

impl Tool {
    /// Fields common to every successful result of this tool. Individual rows follow the API wire types.
    pub fn output_schema(&self) -> Json {
        let object = json!({"type":"object"});
        let rows = json!({"type":"array","items":{"type":"object"}});
        let text = json!({"type":"string"});
        let number = json!({"type":"integer"});
        let flag = json!({"type":"boolean"});
        let cursor = json!({"type":["string","null"]});
        let fields = match self.job {
            Job::Read(Read::Detail(_)) => json!({}),
            Job::Read(Read::Budgets) => json!({"budgets":rows}),
            Job::Read(Read::Accounts) => json!({"accounts":rows}),
            Job::Read(Read::Categories) => json!({"groups":rows}),
            Job::Read(Read::Month) => {
                json!({"month":text,"summary":object,"income":object,"groups":rows,"uncategorized":object})
            }
            Job::Read(Read::Spending) => {
                json!({"months":{"type":"array","items":text},"categories":rows,"plan":rows})
            }
            Job::Read(Read::BankStatus) => json!({"enabled":flag,"items":rows,"next":cursor}),
            Job::Read(Read::Upcoming) => json!({"enabled":flag,"days":number,"due":rows}),
            Job::Read(Read::MailSummary) => {
                json!({"enabled":flag,"is_model_on":flag,"pending":number})
            }
            Job::Read(
                Read::Transactions
                | Read::Payees
                | Read::Rules
                | Read::Recurring
                | Read::Inbox
                | Read::Mail
                | Read::Proposals,
            ) => json!({"items":rows,"next":cursor}),
            Job::Write(crate::write::Write::Create) => json!({"transaction_id":text}),
            Job::Write(_) => json!({"transaction_id":text,"applied":number,"skipped":rows}),
            Job::Change(_) => json!({}),
            Job::Propose(_) | Job::ProposeChange(_) => {
                json!({"id":text,"kind":text,"origin":text,"action":object,"preview":object,"state":text})
            }
        };
        let required: Vec<_> = fields
            .as_object()
            .into_iter()
            .flat_map(|f| f.keys())
            .collect();
        let mut variants = vec![
            json!({"properties":fields,"required":required,"not":{"required":["error"]}}),
            json!({"properties":{"error":{"type":"object","required":["code","message"],"properties":{"code":text,"message":text}}},"required":["error"]}),
        ];
        if self.class == crate::Class::Propose {
            variants.push(json!({"required":["result_omitted","id"],"properties":{"result_omitted":{"const":true},"id":{"type":"string"}}}));
        }
        json!({"type":"object","oneOf":variants})
    }
}
