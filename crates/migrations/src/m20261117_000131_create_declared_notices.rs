use sea_orm_migration::prelude::*;

/// `declared_notices`: per budget file, which declared rows people were last told are not
/// applied, so the notice is filed when that changes and not at every apply.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(DeclaredNotices::Table)
                    .col(
                        ColumnDef::new(DeclaredNotices::FileId)
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(DeclaredNotices::Told).text().not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-declared_notices-file_id")
                            .from(DeclaredNotices::Table, DeclaredNotices::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(DeclaredNotices::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum DeclaredNotices {
    #[sea_orm(iden = "declared_notices")]
    Table,
    FileId,
    Told,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
