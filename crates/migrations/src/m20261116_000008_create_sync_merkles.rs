use sea_orm_migration::prelude::*;

/// `sync_merkles`: one merkle trie per sync group, as the JSON text a sync response carries.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(SyncMerkles::Table)
                    .col(
                        ColumnDef::new(SyncMerkles::GroupId)
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(SyncMerkles::Merkle).text().not_null())
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(SyncMerkles::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum SyncMerkles {
    #[sea_orm(iden = "sync_merkles")]
    Table,
    GroupId,
    Merkle,
}
