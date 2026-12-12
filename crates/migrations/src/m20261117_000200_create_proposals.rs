use sea_orm_migration::prelude::*;

/// `proposals`: changes that wait for a person's approval. A budget is not touched by one
/// until it is approved.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Proposals::Table)
                    .col(
                        ColumnDef::new(Proposals::Id)
                            .string_len(36)
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Proposals::FileId).string().not_null())
                    .col(ColumnDef::new(Proposals::Origin).string_len(16).not_null())
                    .col(ColumnDef::new(Proposals::OriginRef).string_len(128).null())
                    .col(ColumnDef::new(Proposals::UserId).string().null())
                    .col(ColumnDef::new(Proposals::Kind).string_len(32).not_null())
                    .col(ColumnDef::new(Proposals::Action).text().not_null())
                    .col(ColumnDef::new(Proposals::Preview).text().not_null())
                    .col(ColumnDef::new(Proposals::Basis).string_len(64).not_null())
                    .col(ColumnDef::new(Proposals::Note).string_len(2000).not_null())
                    .col(ColumnDef::new(Proposals::State).string_len(16).not_null())
                    .col(ColumnDef::new(Proposals::Reason).string_len(512).null())
                    .col(ColumnDef::new(Proposals::Undo).text().null())
                    .col(ColumnDef::new(Proposals::CreatedAt).timestamp().not_null())
                    .col(ColumnDef::new(Proposals::RevisedAt).timestamp().null())
                    .col(ColumnDef::new(Proposals::ExpiresAt).timestamp().not_null())
                    .col(ColumnDef::new(Proposals::DecidedAt).timestamp().null())
                    .col(ColumnDef::new(Proposals::DecidedBy).string().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-proposals-file_id")
                            .from(Proposals::Table, Proposals::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        // A page of a file's proposals in one state, newest first, reads from the index.
        manager
            .create_index(
                Index::create()
                    .name("idx-proposals-listed")
                    .table(Proposals::Table)
                    .col(Proposals::FileId)
                    .col(Proposals::State)
                    .col(Proposals::CreatedAt)
                    .col(Proposals::Id)
                    .to_owned(),
            )
            .await?;
        // Upkeep finds what is due by state and time, across files.
        manager
            .create_index(
                Index::create()
                    .name("idx-proposals-state-expires_at")
                    .table(Proposals::Table)
                    .col(Proposals::State)
                    .col(Proposals::ExpiresAt)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Proposals::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Proposals {
    #[sea_orm(iden = "proposals")]
    Table,
    Id,
    FileId,
    Origin,
    OriginRef,
    UserId,
    Kind,
    Action,
    Preview,
    Basis,
    Note,
    State,
    Reason,
    Undo,
    CreatedAt,
    RevisedAt,
    ExpiresAt,
    DecidedAt,
    DecidedBy,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
