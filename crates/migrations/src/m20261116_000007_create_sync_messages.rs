use sea_orm_migration::prelude::*;

/// `sync_messages`: every sync group's message log. The primary key is the dedup rule clients
/// rely on, one message per timestamp string in a group, and serves the `timestamp > since` read.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(SyncMessages::Table)
                    .col(ColumnDef::new(SyncMessages::GroupId).string().not_null())
                    .col(ColumnDef::new(SyncMessages::Timestamp).string().not_null())
                    .col(
                        ColumnDef::new(SyncMessages::IsEncrypted)
                            .boolean()
                            .not_null(),
                    )
                    .col(ColumnDef::new(SyncMessages::Content).blob().not_null())
                    .primary_key(
                        Index::create()
                            .col(SyncMessages::GroupId)
                            .col(SyncMessages::Timestamp),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(SyncMessages::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum SyncMessages {
    #[sea_orm(iden = "sync_messages")]
    Table,
    GroupId,
    Timestamp,
    IsEncrypted,
    Content,
}
