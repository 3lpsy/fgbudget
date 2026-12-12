use sea_orm_migration::prelude::*;

/// `assistant_messages`: a conversation's messages in order: what the person wrote, what the
/// assistant answered, and each tool step it took. Tool answers are not kept.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Messages::Table)
                    .col(
                        ColumnDef::new(Messages::Id)
                            .big_integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Messages::ConversationId)
                            .string_len(36)
                            .not_null(),
                    )
                    .col(ColumnDef::new(Messages::Turn).integer().not_null())
                    .col(ColumnDef::new(Messages::Role).string_len(16).not_null())
                    .col(ColumnDef::new(Messages::Text).text().null())
                    .col(ColumnDef::new(Messages::Tool).string_len(128).null())
                    .col(ColumnDef::new(Messages::Arguments).text().null())
                    .col(ColumnDef::new(Messages::Outcome).string_len(32).null())
                    .col(ColumnDef::new(Messages::Summary).string_len(800).null())
                    .col(ColumnDef::new(Messages::ProposalId).string_len(36).null())
                    .col(ColumnDef::new(Messages::CreatedAt).timestamp().not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-assistant_messages-conversation_id")
                            .from(Messages::Table, Messages::ConversationId)
                            .to(Conversations::Table, Conversations::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        // A conversation reads in order; the daily count reads a person's recent messages.
        manager
            .create_index(
                Index::create()
                    .name("idx-assistant_messages-conversation_id-id")
                    .table(Messages::Table)
                    .col(Messages::ConversationId)
                    .col(Messages::Id)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-assistant_messages-conversation_id-created_at")
                    .table(Messages::Table)
                    .col(Messages::ConversationId)
                    .col(Messages::Role)
                    .col(Messages::CreatedAt)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Messages::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Messages {
    #[sea_orm(iden = "assistant_messages")]
    Table,
    Id,
    ConversationId,
    Turn,
    Role,
    Text,
    Tool,
    Arguments,
    Outcome,
    Summary,
    ProposalId,
    CreatedAt,
}

#[derive(DeriveIden)]
enum Conversations {
    #[sea_orm(iden = "assistant_conversations")]
    Table,
    Id,
}
