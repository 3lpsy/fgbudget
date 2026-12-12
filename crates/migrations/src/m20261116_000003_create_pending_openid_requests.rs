use sea_orm_migration::prelude::*;

/// `pending_openid_requests`: sign-ins waiting for the provider's answer, by their `state`.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(PendingOpenidRequests::Table)
                    .col(
                        ColumnDef::new(PendingOpenidRequests::State)
                            .string_len(64)
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(PendingOpenidRequests::CodeVerifier)
                            .string_len(64)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(PendingOpenidRequests::ReturnUrl)
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(PendingOpenidRequests::ExpiresAt)
                            .timestamp()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(PendingOpenidRequests::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum PendingOpenidRequests {
    #[sea_orm(iden = "pending_openid_requests")]
    Table,
    State,
    CodeVerifier,
    ReturnUrl,
    ExpiresAt,
}
