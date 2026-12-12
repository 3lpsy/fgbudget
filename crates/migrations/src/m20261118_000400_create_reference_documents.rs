use sea_orm_migration::prelude::*;

/// `reference_documents`: text a person supplied for a budget, with how long it is used.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Documents::Table)
                    .col(
                        ColumnDef::new(Documents::Id)
                            .string_len(36)
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Documents::FileId).string().not_null())
                    .col(ColumnDef::new(Documents::Title).string().not_null())
                    .col(ColumnDef::new(Documents::Source).string().not_null())
                    .col(ColumnDef::new(Documents::FileName).string().null())
                    .col(ColumnDef::new(Documents::Text).text().not_null())
                    .col(ColumnDef::new(Documents::Chars).integer().not_null())
                    .col(ColumnDef::new(Documents::Lines).integer().not_null())
                    .col(ColumnDef::new(Documents::Lifespan).string().not_null())
                    .col(ColumnDef::new(Documents::KeepUntil).string().null())
                    .col(ColumnDef::new(Documents::ContextTerms).text().not_null())
                    .col(ColumnDef::new(Documents::CreatedBy).string().null())
                    .col(ColumnDef::new(Documents::CreatedAt).timestamp().not_null())
                    .col(ColumnDef::new(Documents::UpdatedAt).timestamp().not_null())
                    .col(ColumnDef::new(Documents::DoneAt).timestamp().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-reference_documents-file_id")
                            .from(Documents::Table, Documents::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-reference_documents-newest")
                    .table(Documents::Table)
                    .col(Documents::FileId)
                    .col(Documents::CreatedAt)
                    .col(Documents::Id)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Documents::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden, Clone, Copy)]
enum Documents {
    #[sea_orm(iden = "reference_documents")]
    Table,
    Id,
    FileId,
    Title,
    Source,
    FileName,
    Text,
    Chars,
    Lines,
    Lifespan,
    KeepUntil,
    ContextTerms,
    CreatedBy,
    CreatedAt,
    UpdatedAt,
    DoneAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
