use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Ignored::Table)
                    .col(
                        ColumnDef::new(Ignored::Id)
                            .big_integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Ignored::FileId).string().not_null())
                    .col(ColumnDef::new(Ignored::GroupId).string().not_null())
                    .col(ColumnDef::new(Ignored::RootId).string().not_null())
                    .col(ColumnDef::new(Ignored::Members).text().not_null())
                    .col(ColumnDef::new(Ignored::Date).string().not_null())
                    .col(ColumnDef::new(Ignored::AccountName).text().not_null())
                    .col(ColumnDef::new(Ignored::PayeeName).text().not_null())
                    .col(ColumnDef::new(Ignored::Amount).big_integer().not_null())
                    .col(ColumnDef::new(Ignored::At).big_integer().not_null())
                    .col(ColumnDef::new(Ignored::MemberCount).integer().not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .from(Ignored::Table, Ignored::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_ignored_transactions_root")
                    .table(Ignored::Table)
                    .col(Ignored::FileId)
                    .col(Ignored::GroupId)
                    .col(Ignored::RootId)
                    .unique()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_ignored_transactions_page")
                    .table(Ignored::Table)
                    .col(Ignored::FileId)
                    .col(Ignored::GroupId)
                    .col(Ignored::Id)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Ignored::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Ignored {
    #[sea_orm(iden = "ignored_transactions")]
    Table,
    Id,
    FileId,
    GroupId,
    RootId,
    Members,
    Date,
    AccountName,
    PayeeName,
    Amount,
    #[sea_orm(iden = "ignored_at")]
    At,
    MemberCount,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
