use sea_orm_migration::prelude::*;

/// `bank_account_links.balance_date` and `last_change_at`: how fresh the bridge's data was at
/// the last sync, and when a sync last added or changed a row. Both empty until a sync fills them.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for column in [
            BankAccountLinks::BalanceDate,
            BankAccountLinks::LastChangeAt,
        ] {
            manager
                .alter_table(
                    Table::alter()
                        .table(BankAccountLinks::Table)
                        .add_column(ColumnDef::new(column).timestamp().null())
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for column in [
            BankAccountLinks::BalanceDate,
            BankAccountLinks::LastChangeAt,
        ] {
            manager
                .alter_table(
                    Table::alter()
                        .table(BankAccountLinks::Table)
                        .drop_column(column)
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }
}

#[derive(DeriveIden, Clone, Copy)]
enum BankAccountLinks {
    #[sea_orm(iden = "bank_account_links")]
    Table,
    BalanceDate,
    LastChangeAt,
}
