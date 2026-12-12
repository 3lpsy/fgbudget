use sea_orm_migration::prelude::*;

/// `transaction_merges`: one row per merge of two budget transactions, with both rows as
/// they were before it, so a merge can be split apart again. A split-apart keeps the row.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Merges::Table)
                    .col(
                        ColumnDef::new(Merges::Id)
                            .string_len(36)
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Merges::FileId).string().not_null())
                    .col(ColumnDef::new(Merges::KeptId).string().not_null())
                    .col(ColumnDef::new(Merges::AbsorbedId).string().not_null())
                    .col(ColumnDef::new(Merges::Source).string_len(16).not_null())
                    .col(ColumnDef::new(Merges::ActorId).string_len(36).null())
                    .col(ColumnDef::new(Merges::Snapshot).text().not_null())
                    .col(ColumnDef::new(Merges::State).string_len(16).not_null())
                    .col(ColumnDef::new(Merges::CreatedAt).timestamp().not_null())
                    .col(ColumnDef::new(Merges::SplitAt).timestamp().null())
                    .col(ColumnDef::new(Merges::SplitBy).string_len(36).null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-transaction_merges-file_id")
                            .from(Merges::Table, Merges::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        // A transaction's merges, newest first, are read by its kept id.
        manager
            .create_index(
                Index::create()
                    .name("idx-transaction_merges-kept")
                    .table(Merges::Table)
                    .col(Merges::FileId)
                    .col(Merges::KeptId)
                    .col(Merges::State)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-transaction_merges-absorbed")
                    .table(Merges::Table)
                    .col(Merges::FileId)
                    .col(Merges::AbsorbedId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Merges::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Merges {
    #[sea_orm(iden = "transaction_merges")]
    Table,
    Id,
    FileId,
    KeptId,
    AbsorbedId,
    Source,
    ActorId,
    Snapshot,
    State,
    CreatedAt,
    SplitAt,
    SplitBy,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
