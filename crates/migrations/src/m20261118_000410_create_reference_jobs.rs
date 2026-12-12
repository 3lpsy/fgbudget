use sea_orm_migration::prelude::*;

/// `reference_jobs`: one run of a document over a budget's transactions, which ends with
/// proposals. The scope, rules, counts and results are JSON the server wrote.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Jobs::Table)
                    .col(
                        ColumnDef::new(Jobs::Id)
                            .string_len(36)
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Jobs::FileId).string().not_null())
                    .col(ColumnDef::new(Jobs::DocumentId).string_len(36).not_null())
                    .col(ColumnDef::new(Jobs::State).string().not_null())
                    .col(ColumnDef::new(Jobs::Failure).string().null())
                    .col(ColumnDef::new(Jobs::Scope).text().not_null())
                    .col(ColumnDef::new(Jobs::Rules).text().not_null())
                    .col(ColumnDef::new(Jobs::Counts).text().not_null())
                    .col(ColumnDef::new(Jobs::ProposalIds).text().not_null())
                    .col(ColumnDef::new(Jobs::Results).text().not_null())
                    .col(ColumnDef::new(Jobs::CreatedBy).string().null())
                    .col(ColumnDef::new(Jobs::StartedAt).timestamp().not_null())
                    .col(ColumnDef::new(Jobs::FinishedAt).timestamp().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-reference_jobs-file_id")
                            .from(Jobs::Table, Jobs::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-reference_jobs-document_id")
                            .from(Jobs::Table, Jobs::DocumentId)
                            .to(Documents::Table, Documents::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-reference_jobs-document")
                    .table(Jobs::Table)
                    .col(Jobs::DocumentId)
                    .col(Jobs::StartedAt)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-reference_jobs-state")
                    .table(Jobs::Table)
                    .col(Jobs::State)
                    .col(Jobs::FileId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Jobs::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden, Clone, Copy)]
enum Jobs {
    #[sea_orm(iden = "reference_jobs")]
    Table,
    Id,
    FileId,
    DocumentId,
    State,
    Failure,
    Scope,
    Rules,
    Counts,
    ProposalIds,
    Results,
    CreatedBy,
    StartedAt,
    FinishedAt,
}

#[derive(DeriveIden)]
enum Documents {
    #[sea_orm(iden = "reference_documents")]
    Table,
    Id,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
