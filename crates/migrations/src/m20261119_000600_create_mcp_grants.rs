use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Grants::Table)
                    .col(
                        ColumnDef::new(Grants::Id)
                            .string_len(36)
                            .primary_key()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Grants::UserId).string_len(36).not_null())
                    .col(ColumnDef::new(Grants::Subject).string_len(255).not_null())
                    .col(ColumnDef::new(Grants::ClientId).string_len(255).not_null())
                    .col(ColumnDef::new(Grants::RedirectUri).text().not_null())
                    .col(ColumnDef::new(Grants::Resource).text().not_null())
                    .col(ColumnDef::new(Grants::Challenge).string_len(43).not_null())
                    .col(ColumnDef::new(Grants::Scope).text().not_null())
                    .col(ColumnDef::new(Grants::MayWrite).boolean().not_null())
                    .col(ColumnDef::new(Grants::CreatedAt).timestamp().not_null())
                    .col(ColumnDef::new(Grants::ExpiresAt).timestamp().not_null())
                    .col(ColumnDef::new(Grants::RevokedAt).timestamp().null())
                    .foreign_key(
                        ForeignKey::create()
                            .from(Grants::Table, Grants::UserId)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-mcp-grants-user")
                    .table(Grants::Table)
                    .col(Grants::UserId)
                    .to_owned(),
            )
            .await?;
        manager
            .create_table(
                Table::create()
                    .table(Credentials::Table)
                    .col(
                        ColumnDef::new(Credentials::Hash)
                            .string_len(64)
                            .primary_key()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Credentials::GrantId)
                            .string_len(36)
                            .not_null(),
                    )
                    .col(ColumnDef::new(Credentials::Kind).string_len(12).not_null())
                    .col(ColumnDef::new(Credentials::Sealed).text().not_null())
                    .col(
                        ColumnDef::new(Credentials::ExpiresAt)
                            .timestamp()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Credentials::Spent).boolean().not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .from(Credentials::Table, Credentials::GrantId)
                            .to(Grants::Table, Grants::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-mcp-credentials-grant")
                    .table(Credentials::Table)
                    .col(Credentials::GrantId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Credentials::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(Grants::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Grants {
    #[sea_orm(iden = "mcp_grants")]
    Table,
    Id,
    UserId,
    Subject,
    ClientId,
    RedirectUri,
    Resource,
    Challenge,
    Scope,
    MayWrite,
    CreatedAt,
    ExpiresAt,
    RevokedAt,
}

#[derive(DeriveIden)]
enum Credentials {
    #[sea_orm(iden = "mcp_credentials")]
    Table,
    Hash,
    GrantId,
    Kind,
    Sealed,
    ExpiresAt,
    Spent,
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "users")]
    Table,
    Id,
}
