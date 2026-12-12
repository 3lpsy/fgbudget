use sea_orm_migration::prelude::*;

/// `declared_rows`: what the declaration last applied to each key's row, and whether a person
/// deleted the row. A row recorded before this has no `applied_name` until its next apply.
#[derive(DeriveMigrationName)]
pub struct Migration;

fn columns() -> Vec<ColumnDef> {
    vec![
        ColumnDef::new(DeclaredRows::Removed)
            .boolean()
            .not_null()
            .default(false)
            .to_owned(),
        ColumnDef::new(DeclaredRows::AppliedName)
            .string()
            .null()
            .to_owned(),
        ColumnDef::new(DeclaredRows::AppliedGroup)
            .string_len(64)
            .null()
            .to_owned(),
        ColumnDef::new(DeclaredRows::AppliedAfter)
            .string_len(64)
            .null()
            .to_owned(),
        ColumnDef::new(DeclaredRows::AppliedHidden)
            .boolean()
            .null()
            .to_owned(),
        ColumnDef::new(DeclaredRows::AppliedKind)
            .string_len(16)
            .null()
            .to_owned(),
        ColumnDef::new(DeclaredRows::AppliedOffBudget)
            .boolean()
            .null()
            .to_owned(),
    ]
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // SQLite adds one column per statement.
        for column in columns() {
            let add = Table::alter()
                .table(DeclaredRows::Table)
                .add_column(column)
                .to_owned();
            manager.alter_table(add).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let added = [
            DeclaredRows::Removed,
            DeclaredRows::AppliedName,
            DeclaredRows::AppliedGroup,
            DeclaredRows::AppliedAfter,
            DeclaredRows::AppliedHidden,
            DeclaredRows::AppliedKind,
            DeclaredRows::AppliedOffBudget,
        ];
        for column in added {
            let drop = Table::alter()
                .table(DeclaredRows::Table)
                .drop_column(column)
                .to_owned();
            manager.alter_table(drop).await?;
        }
        Ok(())
    }
}

#[derive(DeriveIden)]
enum DeclaredRows {
    #[sea_orm(iden = "declared_rows")]
    Table,
    Removed,
    AppliedName,
    AppliedGroup,
    AppliedAfter,
    AppliedHidden,
    AppliedKind,
    AppliedOffBudget,
}
