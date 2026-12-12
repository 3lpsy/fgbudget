use sea_orm_migration::prelude::*;

/// `recurring_suggestions`: series detection found in a budget's history, waiting for a
/// person. One row per file and fingerprint, so a dismissed series is not suggested again.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Suggestions::Table)
                    .col(
                        ColumnDef::new(Suggestions::Id)
                            .string_len(36)
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Suggestions::FileId).string().not_null())
                    .col(
                        ColumnDef::new(Suggestions::Fingerprint)
                            .string_len(512)
                            .not_null(),
                    )
                    .col(ColumnDef::new(Suggestions::State).string_len(16).not_null())
                    .col(ColumnDef::new(Suggestions::Confidence).integer().not_null())
                    .col(ColumnDef::new(Suggestions::Payload).text().not_null())
                    .col(
                        ColumnDef::new(Suggestions::CreatedAt)
                            .timestamp()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Suggestions::UpdatedAt)
                            .timestamp()
                            .not_null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-recurring_suggestions-file_id")
                            .from(Suggestions::Table, Suggestions::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-recurring_suggestions-file_id-fingerprint")
                    .table(Suggestions::Table)
                    .col(Suggestions::FileId)
                    .col(Suggestions::Fingerprint)
                    .unique()
                    .to_owned(),
            )
            .await?;
        // A page of a file's open suggestions, surest first, reads from the index.
        manager
            .create_index(
                Index::create()
                    .name("idx-recurring_suggestions-listed")
                    .table(Suggestions::Table)
                    .col(Suggestions::FileId)
                    .col(Suggestions::State)
                    .col(Suggestions::Confidence)
                    .col(Suggestions::Id)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Suggestions::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Suggestions {
    #[sea_orm(iden = "recurring_suggestions")]
    Table,
    Id,
    FileId,
    Fingerprint,
    State,
    Confidence,
    Payload,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
