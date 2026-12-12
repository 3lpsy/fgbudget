use sea_orm_migration::prelude::*;

/// `mail_rules` and `mail_settings`: how a budget's mail is sorted, and the account a
/// transaction made from mail goes in.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Rules::Table)
                    .col(
                        ColumnDef::new(Rules::Id)
                            .string_len(36)
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Rules::FileId).string().not_null())
                    .col(ColumnDef::new(Rules::Name).string().not_null())
                    .col(ColumnDef::new(Rules::Position).integer().not_null())
                    .col(ColumnDef::new(Rules::Conditions).text().not_null())
                    .col(ColumnDef::new(Rules::Actions).text().not_null())
                    .col(ColumnDef::new(Rules::CreatedAt).timestamp().not_null())
                    .col(ColumnDef::new(Rules::UpdatedAt).timestamp().not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-mail_rules-file_id")
                            .from(Rules::Table, Rules::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-mail_rules-ordered")
                    .table(Rules::Table)
                    .col(Rules::FileId)
                    .col(Rules::Position)
                    .col(Rules::Id)
                    .to_owned(),
            )
            .await?;
        manager
            .create_table(
                Table::create()
                    .table(Settings::Table)
                    .col(
                        ColumnDef::new(Settings::FileId)
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Settings::AccountId).string().null())
                    .col(ColumnDef::new(Settings::UpdatedAt).timestamp().not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-mail_settings-file_id")
                            .from(Settings::Table, Settings::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Settings::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(Rules::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden, Clone, Copy)]
enum Rules {
    #[sea_orm(iden = "mail_rules")]
    Table,
    Id,
    FileId,
    Name,
    Position,
    Conditions,
    Actions,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Settings {
    #[sea_orm(iden = "mail_settings")]
    Table,
    FileId,
    AccountId,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
