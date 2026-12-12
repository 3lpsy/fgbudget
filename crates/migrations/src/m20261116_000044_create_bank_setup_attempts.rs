use sea_orm_migration::prelude::*;

/// `bank_setup_attempts`: the setup tokens a server tried to claim from its configuration,
/// by hash. A token is claimed once, so one that was tried is never sent again.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(BankSetupAttempts::Table)
                    .col(
                        ColumnDef::new(BankSetupAttempts::TokenHash)
                            .string_len(64)
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(BankSetupAttempts::FileId)
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(BankSetupAttempts::Claimed)
                            .boolean()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(BankSetupAttempts::CreatedAt)
                            .timestamp()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(BankSetupAttempts::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum BankSetupAttempts {
    #[sea_orm(iden = "bank_setup_attempts")]
    Table,
    TokenHash,
    FileId,
    Claimed,
    CreatedAt,
}
