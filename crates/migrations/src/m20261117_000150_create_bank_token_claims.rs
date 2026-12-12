use sea_orm_migration::prelude::*;

/// `bank_token_claims`: the connection each claimed setup token was stored as, by the
/// token's hash. A token is claimed once, so one sent again finds its connection here
/// instead of being refused by the bridge.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(BankTokenClaims::Table)
                    .col(
                        ColumnDef::new(BankTokenClaims::TokenHash)
                            .string_len(64)
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(BankTokenClaims::FileId).string().not_null())
                    .col(
                        ColumnDef::new(BankTokenClaims::ConnectionId)
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(BankTokenClaims::CreatedAt)
                            .timestamp()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(BankTokenClaims::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum BankTokenClaims {
    #[sea_orm(iden = "bank_token_claims")]
    Table,
    TokenHash,
    FileId,
    ConnectionId,
    CreatedAt,
}
