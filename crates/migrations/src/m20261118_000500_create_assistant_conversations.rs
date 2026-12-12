use sea_orm_migration::prelude::*;

/// `assistant_conversations`: one person's chats with the assistant about one budget. Only
/// that person reads one; it goes with the budget, with the user, or after its retention.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Conversations::Table)
                    .col(
                        ColumnDef::new(Conversations::Id)
                            .string_len(36)
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Conversations::FileId).string().not_null())
                    .col(ColumnDef::new(Conversations::UserId).string().not_null())
                    .col(
                        ColumnDef::new(Conversations::Title)
                            .string_len(400)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Conversations::Turns)
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Conversations::CreatedAt)
                            .timestamp()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Conversations::UpdatedAt)
                            .timestamp()
                            .not_null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-assistant_conversations-file_id")
                            .from(Conversations::Table, Conversations::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-assistant_conversations-user_id")
                            .from(Conversations::Table, Conversations::UserId)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        // A person's conversations in one budget, last changed first, read from the index.
        manager
            .create_index(
                Index::create()
                    .name("idx-assistant_conversations-listed")
                    .table(Conversations::Table)
                    .col(Conversations::UserId)
                    .col(Conversations::FileId)
                    .col(Conversations::UpdatedAt)
                    .col(Conversations::Id)
                    .to_owned(),
            )
            .await?;
        // Retention finds what is due by time, across files.
        manager
            .create_index(
                Index::create()
                    .name("idx-assistant_conversations-updated_at")
                    .table(Conversations::Table)
                    .col(Conversations::UpdatedAt)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Conversations::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Conversations {
    #[sea_orm(iden = "assistant_conversations")]
    Table,
    Id,
    FileId,
    UserId,
    Title,
    Turns,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "users")]
    Table,
    Id,
}
