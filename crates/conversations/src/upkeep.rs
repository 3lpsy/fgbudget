use chrono::{DateTime, Utc};
use fgbudget_orm::{assistant_conversation as conversation, assistant_message as message};
use fgbudget_queries::is_id;
use sea_orm::{ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QuerySelect};

use crate::{ConversationError, Conversations, Role};

impl Conversations {
    /// How many turns the user began since `since`, in every budget: the daily limit.
    pub async fn turns_since(
        &self,
        user_id: &str,
        since: DateTime<Utc>,
    ) -> Result<u64, ConversationError> {
        if !is_id(user_id) {
            return Err(ConversationError::Invalid("an id is malformed"));
        }
        Ok(message::Entity::find()
            .inner_join(conversation::Entity)
            .filter(conversation::Column::UserId.eq(user_id))
            .filter(message::Column::Role.eq(Role::Person.as_str()))
            .filter(message::Column::CreatedAt.gte(since))
            .select_only()
            .column(message::Column::Id)
            .count(self.db())
            .await?)
    }

    /// Deletes every conversation untouched since `older_than`, with its messages. Returns
    /// how many went.
    pub async fn prune(&self, older_than: DateTime<Utc>) -> Result<u64, ConversationError> {
        let gone = conversation::Entity::delete_many()
            .filter(conversation::Column::UpdatedAt.lt(older_than))
            .exec(self.db())
            .await?;
        Ok(gone.rows_affected)
    }
}
