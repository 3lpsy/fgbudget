use sea_orm_migration::prelude::*;

/// `inbox_items`: the findings that wait for a person. The unique index covers answered items
/// too, so a finding once answered is never asked again.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(InboxItems::Table)
                    .col(
                        ColumnDef::new(InboxItems::Id)
                            .string_len(36)
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(InboxItems::FileId).string().not_null())
                    .col(ColumnDef::new(InboxItems::Kind).string_len(16).not_null())
                    .col(
                        ColumnDef::new(InboxItems::TransactionId)
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(InboxItems::OtherId).string().not_null())
                    .col(ColumnDef::new(InboxItems::Payload).text().not_null())
                    .col(ColumnDef::new(InboxItems::State).string_len(16).not_null())
                    .col(ColumnDef::new(InboxItems::Resolution).string().null())
                    .col(ColumnDef::new(InboxItems::CreatedAt).timestamp().not_null())
                    .col(ColumnDef::new(InboxItems::ResolvedAt).timestamp().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-inbox_items-file_id")
                            .from(InboxItems::Table, InboxItems::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx-inbox_items-finding")
                    .table(InboxItems::Table)
                    .col(InboxItems::FileId)
                    .col(InboxItems::Kind)
                    .col(InboxItems::TransactionId)
                    .col(InboxItems::OtherId)
                    .unique()
                    .to_owned(),
            )
            .await?;
        // The inbox lists a file's open items.
        manager
            .create_index(
                Index::create()
                    .name("idx-inbox_items-state")
                    .table(InboxItems::Table)
                    .col(InboxItems::FileId)
                    .col(InboxItems::State)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(InboxItems::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum InboxItems {
    #[sea_orm(iden = "inbox_items")]
    Table,
    Id,
    FileId,
    Kind,
    TransactionId,
    OtherId,
    Payload,
    State,
    Resolution,
    CreatedAt,
    ResolvedAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
