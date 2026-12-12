use sea_orm_migration::prelude::*;

/// `live_copies`: per budget file, the server's peer id and whether the stored blob still
/// holds everything the server's live copy does.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(LiveCopies::Table)
                    .col(
                        ColumnDef::new(LiveCopies::FileId)
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(LiveCopies::NodeId).string_len(16).not_null())
                    .col(
                        ColumnDef::new(LiveCopies::IsBlobCurrent)
                            .boolean()
                            .not_null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-live_copies-file_id")
                            .from(LiveCopies::Table, LiveCopies::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(LiveCopies::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum LiveCopies {
    #[sea_orm(iden = "live_copies")]
    Table,
    FileId,
    NodeId,
    IsBlobCurrent,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
