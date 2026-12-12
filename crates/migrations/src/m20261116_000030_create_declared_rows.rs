use sea_orm_migration::prelude::*;

/// `declared_rows`: per budget file, the row each declared account, group and category key
/// stands for.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(DeclaredRows::Table)
                    .col(ColumnDef::new(DeclaredRows::FileId).string().not_null())
                    .col(ColumnDef::new(DeclaredRows::Kind).string_len(16).not_null())
                    .col(ColumnDef::new(DeclaredRows::Key).string_len(64).not_null())
                    .col(ColumnDef::new(DeclaredRows::RowId).string().not_null())
                    .primary_key(
                        Index::create()
                            .col(DeclaredRows::FileId)
                            .col(DeclaredRows::Kind)
                            .col(DeclaredRows::Key),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-declared_rows-file_id")
                            .from(DeclaredRows::Table, DeclaredRows::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(DeclaredRows::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum DeclaredRows {
    #[sea_orm(iden = "declared_rows")]
    Table,
    FileId,
    Kind,
    Key,
    RowId,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
