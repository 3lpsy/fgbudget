use async_trait::async_trait;

use super::Outcome;
use crate::{Rule, RuleInput};

#[async_trait(?Send)]
pub trait RuleApi {
    async fn rules(&self) -> Outcome<Vec<Rule>>;
    async fn create_rule(&self, input: RuleInput) -> Outcome<Rule>;
    async fn update_rule(&self, id: &str, input: RuleInput) -> Outcome;
    async fn delete_rule(&self, id: &str) -> Outcome;
}
