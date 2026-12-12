use sea_orm_migration::prelude::*;

/// `bank_account_links.starting_balance_at`: when a link's budget account was brought to the
/// bank's balance. Set once, so no sync adds a second starting balance.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(BankAccountLinks::Table)
                    .add_column(
                        ColumnDef::new(BankAccountLinks::StartingBalanceAt)
                            .timestamp()
                            .null(),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(BankAccountLinks::Table)
                    .drop_column(BankAccountLinks::StartingBalanceAt)
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveIden)]
enum BankAccountLinks {
    #[sea_orm(iden = "bank_account_links")]
    Table,
    StartingBalanceAt,
}
