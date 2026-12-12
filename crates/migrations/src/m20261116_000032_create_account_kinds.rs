use sea_orm_migration::prelude::*;

/// `account_kinds`: what kind of account each account of a budget file is. fgbudget's own:
/// Actual's schema only knows on and off budget.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(AccountKinds::Table)
                    .col(ColumnDef::new(AccountKinds::FileId).string().not_null())
                    .col(ColumnDef::new(AccountKinds::AccountId).string().not_null())
                    .col(ColumnDef::new(AccountKinds::Kind).string_len(16).not_null())
                    .primary_key(
                        Index::create()
                            .col(AccountKinds::FileId)
                            .col(AccountKinds::AccountId),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-account_kinds-file_id")
                            .from(AccountKinds::Table, AccountKinds::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(AccountKinds::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum AccountKinds {
    #[sea_orm(iden = "account_kinds")]
    Table,
    FileId,
    AccountId,
    Kind,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
