use sea_orm_migration::prelude::*;

/// `distinct_transactions`: pairs of budget transactions a person said are not the same
/// purchase, by splitting a merge apart or answering "not a duplicate". Never offered again.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Pairs::Table)
                    .col(
                        ColumnDef::new(Pairs::Id)
                            .big_integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Pairs::FileId).string().not_null())
                    .col(ColumnDef::new(Pairs::LowId).string().not_null())
                    .col(ColumnDef::new(Pairs::HighId).string().not_null())
                    .col(ColumnDef::new(Pairs::Reason).string_len(16).not_null())
                    .col(ColumnDef::new(Pairs::CreatedAt).timestamp().not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-distinct_transactions-file_id")
                            .from(Pairs::Table, Pairs::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-distinct_transactions-pair")
                    .table(Pairs::Table)
                    .col(Pairs::FileId)
                    .col(Pairs::LowId)
                    .col(Pairs::HighId)
                    .unique()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Pairs::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Pairs {
    #[sea_orm(iden = "distinct_transactions")]
    Table,
    Id,
    FileId,
    LowId,
    HighId,
    Reason,
    CreatedAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
