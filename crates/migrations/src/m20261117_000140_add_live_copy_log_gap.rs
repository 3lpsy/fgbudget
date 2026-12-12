use sea_orm_migration::prelude::*;

/// `live_copies.log_gap`: the copy's trie root XOR the group log's, taken when the copy held
/// the whole log. While the two roots still differ by it, an open skips replaying the log.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(LiveCopies::Table)
                    .add_column(ColumnDef::new(LiveCopies::LogGap).integer().null())
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(LiveCopies::Table)
                    .drop_column(LiveCopies::LogGap)
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveIden)]
enum LiveCopies {
    #[sea_orm(iden = "live_copies")]
    Table,
    LogGap,
}
