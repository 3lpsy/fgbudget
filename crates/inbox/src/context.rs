use crate::{Inbox, suggest::Facts};
use chrono::{DateTime, Utc};
use fgbudget_reference::Lookup;
use fgbudget_writes::local_day;

impl Inbox {
    pub(crate) async fn add_context(
        &self,
        file_id: &str,
        at: DateTime<Utc>,
        rows: Vec<&mut Facts>,
    ) {
        let Some(source) = self.reference.as_ref() else {
            return;
        };
        let today = local_day(self.settings.timezone, at);
        let requests: Vec<_> = rows
            .iter()
            .map(|f| Lookup {
                payee: f.payee.clone(),
                amount: Some(f.amount),
                date: f.date,
            })
            .collect();
        match source
            .for_budget(&self.budgets, file_id, today, at, &requests)
            .await
        {
            Ok(picked) => {
                for (facts, lines) in rows.into_iter().zip(picked) {
                    facts.context = lines.into_iter().map(|p| p.text).collect();
                }
            }
            Err(error) => {
                tracing::warn!(budget_id = %file_id, error = %error, "reference context could not be read")
            }
        }
    }
}
