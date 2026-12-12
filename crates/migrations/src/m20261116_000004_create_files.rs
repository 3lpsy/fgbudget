use sea_orm_migration::prelude::*;

/// `files`: the budget files clients uploaded. A null `group_id` is a file reset and not yet
/// uploaded again; `deleted` is a soft delete.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Files::Table)
                    .col(ColumnDef::new(Files::Id).string().not_null().primary_key())
                    .col(ColumnDef::new(Files::GroupId).string().null())
                    .col(ColumnDef::new(Files::SyncVersion).small_integer().null())
                    .col(ColumnDef::new(Files::EncryptMeta).text().null())
                    .col(ColumnDef::new(Files::Name).string().not_null())
                    .col(ColumnDef::new(Files::OwnerId).string_len(36).not_null())
                    .col(ColumnDef::new(Files::Deleted).boolean().not_null())
                    .col(ColumnDef::new(Files::CreatedAt).timestamp().not_null())
                    .col(ColumnDef::new(Files::UpdatedAt).timestamp().not_null())
                    // A user's files go to another owner before the user can be deleted.
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-files-owner_id")
                            .from(Files::Table, Files::OwnerId)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Restrict),
                    )
                    .to_owned(),
            )
            .await?;
        // A user's file list is the files they own plus the ones shared with them.
        manager
            .create_index(
                Index::create()
                    .name("idx-files-owner_id")
                    .table(Files::Table)
                    .col(Files::OwnerId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Files::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
    GroupId,
    SyncVersion,
    EncryptMeta,
    Name,
    OwnerId,
    Deleted,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "users")]
    Table,
    Id,
}
