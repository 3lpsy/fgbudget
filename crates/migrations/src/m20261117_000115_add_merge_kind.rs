use sea_orm_migration::prelude::*;

/// `transaction_merges.kind`: `merge` for two rows made one, `transfer` for two rows of two
/// accounts linked as one transfer. Every record made before this column is a merge.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Merges::Table)
                    .add_column(
                        ColumnDef::new(Merges::Kind)
                            .string_len(16)
                            .not_null()
                            .default("merge"),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Merges::Table)
                    .drop_column(Merges::Kind)
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveIden)]
enum Merges {
    #[sea_orm(iden = "transaction_merges")]
    Table,
    Kind,
}
