use sea_orm_migration::prelude::*;

/// `receipts`: one row per message taken from the inbound store. The object key and, per
/// file, the Message-ID are unique, which is how a message is handled once.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Receipts::Table)
                    .col(
                        ColumnDef::new(Receipts::Id)
                            .string_len(36)
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Receipts::FileId).string().not_null())
                    .col(ColumnDef::new(Receipts::ObjectKey).string().not_null())
                    .col(ColumnDef::new(Receipts::MessageId).string().null())
                    .col(ColumnDef::new(Receipts::State).string_len(16).not_null())
                    .col(ColumnDef::new(Receipts::Receipt).text().null())
                    .col(ColumnDef::new(Receipts::Checks).text().null())
                    .col(ColumnDef::new(Receipts::Reason).string().null())
                    .col(ColumnDef::new(Receipts::TransactionId).string().null())
                    .col(ColumnDef::new(Receipts::ReceivedAt).timestamp().not_null())
                    .col(ColumnDef::new(Receipts::UpdatedAt).timestamp().not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-receipts-file_id")
                            .from(Receipts::Table, Receipts::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-receipts-object_key")
                    .table(Receipts::Table)
                    .col(Receipts::ObjectKey)
                    .unique()
                    .to_owned(),
            )
            .await?;
        // SQLite keeps NULLs distinct in a unique index, so messages without an id never clash.
        manager
            .create_index(
                Index::create()
                    .name("idx-receipts-message_id")
                    .table(Receipts::Table)
                    .col(Receipts::FileId)
                    .col(Receipts::MessageId)
                    .unique()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-receipts-state")
                    .table(Receipts::Table)
                    .col(Receipts::FileId)
                    .col(Receipts::State)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Receipts::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Receipts {
    #[sea_orm(iden = "receipts")]
    Table,
    Id,
    FileId,
    ObjectKey,
    MessageId,
    State,
    Receipt,
    Checks,
    Reason,
    TransactionId,
    ReceivedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
