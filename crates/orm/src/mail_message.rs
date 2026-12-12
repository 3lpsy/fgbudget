use sea_orm::entity::prelude::*;

/// One received message: where it came from, what was read out of it and what became of it.
/// Its text and attachments live in `mail_contents` and `mail_attachments` until retention.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "mail_messages")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub file_id: String,
    /// The store's key of the raw message; none for a message a person pasted.
    pub object_key: Option<String>,
    /// The Message-ID header, so one message delivered twice is one row.
    pub message_id: Option<String>,
    pub received_at: DateTimeUtc,
    pub sender: Option<String>,
    pub sender_name: Option<String>,
    pub forwarder: Option<String>,
    pub recipient: Option<String>,
    pub subject: String,
    pub state: String,
    pub reason: Option<String>,
    pub ignored_by: Option<String>,
    pub merchant: Option<String>,
    /// Signed minor units.
    pub amount: Option<i64>,
    /// `YYYY-MM-DD`.
    pub date: Option<String>,
    pub order_number: Option<String>,
    pub merchant_by: Option<String>,
    pub amount_by: Option<String>,
    pub date_by: Option<String>,
    /// The lines read, as JSON.
    pub lines: Option<String>,
    /// Signed minor units the amount holds beyond the lines: tax, shipping, a tip, fees.
    pub extra: Option<i64>,
    pub payee_id: Option<String>,
    pub category_id: Option<String>,
    pub account_id: Option<String>,
    /// `person` when a person chose the payee, category and account; a rule's choice is made again.
    pub chosen_by: Option<String>,
    pub rule_id: Option<String>,
    pub transaction_id: Option<String>,
    pub proposal_id: Option<String>,
    pub pending_proposal: bool,
    pub pending_receipt: bool,
    /// For several matches: the candidate transaction ids, best first, as JSON.
    pub candidates: Option<String>,
    /// Failed model readings counted while the model answered others.
    pub attempts: i32,
    pub attachment_count: i32,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::file::Entity",
        from = "Column::FileId",
        to = "super::file::Column::Id"
    )]
    File,
}

impl Related<super::file::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::File.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
