use sea_orm_migration::prelude::*;

/// `receipt_attempts`: one row per message still in the inbound store whose reading failed
/// in a way that may pass, with how often that counted toward giving up.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(ReceiptAttempts::Table)
                    .col(
                        ColumnDef::new(ReceiptAttempts::ObjectKey)
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(ReceiptAttempts::FileId).string().not_null())
                    .col(
                        ColumnDef::new(ReceiptAttempts::Attempts)
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(ReceiptAttempts::Failure)
                            .string_len(32)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(ReceiptAttempts::FirstFailedAt)
                            .timestamp()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(ReceiptAttempts::LastFailedAt)
                            .timestamp()
                            .not_null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-receipt_attempts-file_id")
                            .from(ReceiptAttempts::Table, ReceiptAttempts::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-receipt_attempts-file-last")
                    .table(ReceiptAttempts::Table)
                    .col(ReceiptAttempts::FileId)
                    .col(ReceiptAttempts::LastFailedAt)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(ReceiptAttempts::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum ReceiptAttempts {
    #[sea_orm(iden = "receipt_attempts")]
    Table,
    ObjectKey,
    FileId,
    Attempts,
    Failure,
    FirstFailedAt,
    LastFailedAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
