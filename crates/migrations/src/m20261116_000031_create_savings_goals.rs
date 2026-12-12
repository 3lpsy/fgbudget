use sea_orm_migration::prelude::*;

/// `savings_goals`: per budget file, the category group whose budgeted money counts as saved
/// and how much the household means to put aside each month. fgbudget's own: Actual has none.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(SavingsGoals::Table)
                    .col(
                        ColumnDef::new(SavingsGoals::FileId)
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(SavingsGoals::GroupId).string().not_null())
                    .col(
                        ColumnDef::new(SavingsGoals::Target)
                            .big_integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(SavingsGoals::UpdatedAt)
                            .timestamp()
                            .not_null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-savings_goals-file_id")
                            .from(SavingsGoals::Table, SavingsGoals::FileId)
                            .to(Files::Table, Files::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(SavingsGoals::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum SavingsGoals {
    #[sea_orm(iden = "savings_goals")]
    Table,
    FileId,
    GroupId,
    Target,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
