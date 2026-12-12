use sea_orm::entity::prelude::*;

/// One message of a conversation: the person's text, the assistant's answer, or one tool step.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "assistant_messages")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i64,
    pub conversation_id: String,
    /// The turn it belongs to, from 1.
    pub turn: i32,
    /// `person`, `assistant` or `tool`.
    pub role: String,
    /// What the person wrote or the assistant answered. Untrusted, shown as text.
    pub text: Option<String>,
    /// The tool a step called.
    pub tool: Option<String>,
    /// The arguments it was called with, as JSON.
    pub arguments: Option<String>,
    /// How a tool step ended, or how the turn did on the assistant's answer.
    pub outcome: Option<String>,
    /// One line about a tool step's answer: a count, or the refusal's words.
    pub summary: Option<String>,
    /// The proposal a step filed.
    pub proposal_id: Option<String>,
    pub created_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::assistant_conversation::Entity",
        from = "Column::ConversationId",
        to = "super::assistant_conversation::Column::Id"
    )]
    Conversation,
}

impl Related<super::assistant_conversation::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Conversation.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
