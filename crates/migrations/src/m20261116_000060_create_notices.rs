use sea_orm_migration::prelude::*;

/// `notices`: what went wrong in the background, for people to read. A failure that repeats
/// updates its one row (`count`, `last_seen_at`) until someone dismisses it.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Notices::Table)
                    .col(
                        ColumnDef::new(Notices::Id)
                            .big_integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Notices::CreatedAt).timestamp().not_null())
                    .col(ColumnDef::new(Notices::LastSeenAt).timestamp().not_null())
                    .col(ColumnDef::new(Notices::Severity).string_len(8).not_null())
                    .col(ColumnDef::new(Notices::Source).string_len(32).not_null())
                    .col(ColumnDef::new(Notices::Code).string_len(64).not_null())
                    .col(ColumnDef::new(Notices::Message).string_len(512).not_null())
                    .col(ColumnDef::new(Notices::FileId).string())
                    .col(ColumnDef::new(Notices::Detail).text())
                    .col(ColumnDef::new(Notices::Count).big_integer().not_null())
                    .col(ColumnDef::new(Notices::ReadAt).timestamp())
                    .col(ColumnDef::new(Notices::DismissedAt).timestamp())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-notices-file_id")
                            .from(Notices::Table, Notices::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        // The feed reads newest first; a report looks its row up by what it is about.
        manager
            .create_index(
                Index::create()
                    .name("idx-notices-last_seen_at")
                    .table(Notices::Table)
                    .col(Notices::LastSeenAt)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-notices-source-code")
                    .table(Notices::Table)
                    .col(Notices::Source)
                    .col(Notices::Code)
                    .col(Notices::FileId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Notices::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Notices {
    #[sea_orm(iden = "notices")]
    Table,
    Id,
    CreatedAt,
    LastSeenAt,
    Severity,
    Source,
    Code,
    Message,
    FileId,
    Detail,
    Count,
    ReadAt,
    DismissedAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
