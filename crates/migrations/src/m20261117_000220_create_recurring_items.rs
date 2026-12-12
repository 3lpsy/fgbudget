use sea_orm_migration::prelude::*;

/// `recurring_items`: what fgbudget knows about a schedule of a budget that the budget file
/// has no place for. The schedule itself is in the budget.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(RecurringItems::Table)
                    .col(ColumnDef::new(RecurringItems::FileId).string().not_null())
                    .col(
                        ColumnDef::new(RecurringItems::ScheduleId)
                            .string_len(128)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(RecurringItems::Status)
                            .string_len(16)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(RecurringItems::Origin)
                            .string_len(16)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(RecurringItems::CategoryId)
                            .string_len(128)
                            .null(),
                    )
                    .col(
                        ColumnDef::new(RecurringItems::SetAside)
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(RecurringItems::CreatedAt)
                            .timestamp()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(RecurringItems::UpdatedAt)
                            .timestamp()
                            .not_null(),
                    )
                    .primary_key(
                        Index::create()
                            .col(RecurringItems::FileId)
                            .col(RecurringItems::ScheduleId),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-recurring_items-file_id")
                            .from(RecurringItems::Table, RecurringItems::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(RecurringItems::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum RecurringItems {
    #[sea_orm(iden = "recurring_items")]
    Table,
    FileId,
    ScheduleId,
    Status,
    Origin,
    CategoryId,
    SetAside,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
