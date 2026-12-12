use sea_orm_migration::prelude::*;

/// `bank_account_links`: which account at the bank feeds which budget account. An account at
/// the bank is linked once per connection, and a budget account is fed by one of them.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(BankAccountLinks::Table)
                    .col(
                        ColumnDef::new(BankAccountLinks::Id)
                            .string_len(36)
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(BankAccountLinks::ConnectionId)
                            .string_len(36)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(BankAccountLinks::ExternalId)
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(BankAccountLinks::ExternalName)
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(BankAccountLinks::AccountId)
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(BankAccountLinks::SyncStart)
                            .string_len(10)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(BankAccountLinks::LastBalance)
                            .big_integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(BankAccountLinks::LastBalanceAt)
                            .timestamp()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(BankAccountLinks::CreatedAt)
                            .timestamp()
                            .not_null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-bank_account_links-connection_id")
                            .from(BankAccountLinks::Table, BankAccountLinks::ConnectionId)
                            .to(BankConnections::Table, BankConnections::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-bank_account_links-external")
                    .table(BankAccountLinks::Table)
                    .col(BankAccountLinks::ConnectionId)
                    .col(BankAccountLinks::ExternalId)
                    .unique()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-bank_account_links-account")
                    .table(BankAccountLinks::Table)
                    .col(BankAccountLinks::ConnectionId)
                    .col(BankAccountLinks::AccountId)
                    .unique()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(BankAccountLinks::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum BankAccountLinks {
    #[sea_orm(iden = "bank_account_links")]
    Table,
    Id,
    ConnectionId,
    ExternalId,
    ExternalName,
    AccountId,
    SyncStart,
    LastBalance,
    LastBalanceAt,
    CreatedAt,
}

#[derive(DeriveIden)]
enum BankConnections {
    #[sea_orm(iden = "bank_connections")]
    Table,
    Id,
}
