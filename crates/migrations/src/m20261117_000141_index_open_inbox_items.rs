use sea_orm_migration::prelude::*;

const LISTED: &str = "idx-inbox_items-listed";

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    // A page of a file's open items, newest first, reads its rows from the index and stops.
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name(LISTED)
                    .table(InboxItems::Table)
                    .col(InboxItems::FileId)
                    .col(InboxItems::State)
                    .col(InboxItems::CreatedAt)
                    .col(InboxItems::Id)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(
                Index::drop()
                    .name(LISTED)
                    .table(InboxItems::Table)
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveIden)]
enum InboxItems {
    #[sea_orm(iden = "inbox_items")]
    Table,
    Id,
    FileId,
    State,
    CreatedAt,
}
