use sea_orm_migration::prelude::*;

/// The retired intake has no pending action for its old notices. Its receipt history stays in place.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let notices = Query::delete()
            .from_table(Notices::Table)
            .and_where(Expr::col(Notices::Source).eq("receipts"))
            .to_owned();
        manager.exec_stmt(notices).await
    }

    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}

#[derive(DeriveIden)]
enum Notices {
    #[sea_orm(iden = "notices")]
    Table,
    Source,
}
