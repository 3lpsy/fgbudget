use sea_orm_migration::prelude::*;

/// `transaction_details`: a transaction's long text, the server's alone.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Details::Table)
                    .col(ColumnDef::new(Details::FileId).string().not_null())
                    .col(ColumnDef::new(Details::TransactionId).string().not_null())
                    .col(ColumnDef::new(Details::Text).text().not_null())
                    .col(ColumnDef::new(Details::UpdatedAt).timestamp().not_null())
                    .primary_key(
                        Index::create()
                            .col(Details::FileId)
                            .col(Details::TransactionId),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-transaction_details-file_id")
                            .from(Details::Table, Details::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Details::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Details {
    #[sea_orm(iden = "transaction_details")]
    Table,
    FileId,
    TransactionId,
    Text,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
