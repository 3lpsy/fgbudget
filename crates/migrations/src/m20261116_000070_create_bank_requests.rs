use sea_orm_migration::prelude::*;

/// `bank_requests`: one row per request sent to the bridge with a connection's access URL,
/// kept for a day. The rows of the last 24 hours are the connection's rolling request count.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(BankRequests::Table)
                    .col(
                        ColumnDef::new(BankRequests::Id)
                            .big_integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(BankRequests::ConnectionId)
                            .string_len(36)
                            .not_null(),
                    )
                    .col(ColumnDef::new(BankRequests::SentAt).timestamp().not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-bank_requests-connection_id")
                            .from(BankRequests::Table, BankRequests::ConnectionId)
                            .to(BankConnections::Table, BankConnections::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-bank_requests-connection-sent")
                    .table(BankRequests::Table)
                    .col(BankRequests::ConnectionId)
                    .col(BankRequests::SentAt)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(BankRequests::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum BankRequests {
    #[sea_orm(iden = "bank_requests")]
    Table,
    Id,
    ConnectionId,
    SentAt,
}

#[derive(DeriveIden)]
enum BankConnections {
    #[sea_orm(iden = "bank_connections")]
    Table,
    Id,
}
