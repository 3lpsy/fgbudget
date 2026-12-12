use sea_orm_migration::prelude::*;

/// `bank_connections`: per budget file, a link to a bank sync provider. The access URL is
/// stored sealed; the key lives outside the database.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(BankConnections::Table)
                    .col(
                        ColumnDef::new(BankConnections::Id)
                            .string_len(36)
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(BankConnections::FileId).string().not_null())
                    .col(
                        ColumnDef::new(BankConnections::Provider)
                            .string_len(32)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(BankConnections::AccessUrlSealed)
                            .text()
                            .not_null(),
                    )
                    .col(ColumnDef::new(BankConnections::Institution).string().null())
                    .col(
                        ColumnDef::new(BankConnections::Status)
                            .string_len(16)
                            .not_null(),
                    )
                    .col(ColumnDef::new(BankConnections::Message).string().null())
                    .col(ColumnDef::new(BankConnections::Notices).text().not_null())
                    .col(
                        ColumnDef::new(BankConnections::LastSyncAt)
                            .timestamp()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(BankConnections::LastAttemptAt)
                            .timestamp()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(BankConnections::CreatedAt)
                            .timestamp()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(BankConnections::UpdatedAt)
                            .timestamp()
                            .not_null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-bank_connections-file_id")
                            .from(BankConnections::Table, BankConnections::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-bank_connections-file_id")
                    .table(BankConnections::Table)
                    .col(BankConnections::FileId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(BankConnections::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum BankConnections {
    #[sea_orm(iden = "bank_connections")]
    Table,
    Id,
    FileId,
    Provider,
    AccessUrlSealed,
    Institution,
    Status,
    Message,
    Notices,
    LastSyncAt,
    LastAttemptAt,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
