use sea_orm_migration::prelude::*;

/// `activity_log`: who did what to a budget through a feature. Ids, a code and counts only.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(ActivityLog::Table)
                    .col(
                        ColumnDef::new(ActivityLog::Id)
                            .big_integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(ActivityLog::FileId).string().not_null())
                    .col(ColumnDef::new(ActivityLog::At).timestamp().not_null())
                    .col(ColumnDef::new(ActivityLog::Actor).string_len(16).not_null())
                    .col(ColumnDef::new(ActivityLog::UserId).string().null())
                    .col(
                        ColumnDef::new(ActivityLog::Action)
                            .string_len(64)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(ActivityLog::Subject)
                            .string_len(128)
                            .not_null(),
                    )
                    .col(ColumnDef::new(ActivityLog::Detail).text().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-activity_log-file_id")
                            .from(ActivityLog::Table, ActivityLog::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        // A file's log is read newest first; the id orders it.
        manager
            .create_index(
                Index::create()
                    .name("idx-activity_log-file_id-id")
                    .table(ActivityLog::Table)
                    .col(ActivityLog::FileId)
                    .col(ActivityLog::Id)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-activity_log-at")
                    .table(ActivityLog::Table)
                    .col(ActivityLog::At)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(ActivityLog::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum ActivityLog {
    #[sea_orm(iden = "activity_log")]
    Table,
    Id,
    FileId,
    At,
    Actor,
    UserId,
    Action,
    Subject,
    Detail,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
