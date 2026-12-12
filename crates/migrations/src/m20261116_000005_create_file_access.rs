use sea_orm_migration::prelude::*;

/// `file_access`: who, besides its owner, may open a file.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(FileAccess::Table)
                    .col(ColumnDef::new(FileAccess::FileId).string().not_null())
                    .col(ColumnDef::new(FileAccess::UserId).string_len(36).not_null())
                    .col(ColumnDef::new(FileAccess::CreatedAt).timestamp().not_null())
                    .primary_key(
                        Index::create()
                            .col(FileAccess::FileId)
                            .col(FileAccess::UserId),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-file_access-file_id")
                            .from(FileAccess::Table, FileAccess::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-file_access-user_id")
                            .from(FileAccess::Table, FileAccess::UserId)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        // The primary key leads with the file; a user's file list asks by user.
        manager
            .create_index(
                Index::create()
                    .name("idx-file_access-user_id")
                    .table(FileAccess::Table)
                    .col(FileAccess::UserId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(FileAccess::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum FileAccess {
    #[sea_orm(iden = "file_access")]
    Table,
    FileId,
    UserId,
    CreatedAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Users {
    #[sea_orm(iden = "users")]
    Table,
    Id,
}
