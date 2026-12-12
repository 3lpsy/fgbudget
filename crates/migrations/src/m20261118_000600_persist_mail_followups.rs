use sea_orm_migration::prelude::*;

/// Pending follow-ups are recorded with the transaction tie. Historical offers and
/// decisions are left alone: an older message does not record whether it asked for one.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for (column, index) in [
            (Messages::PendingProposal, "ix-mail-pending-proposal"),
            (Messages::PendingReceipt, "ix-mail-pending-receipt"),
        ] {
            manager
                .alter_table(
                    Table::alter()
                        .table(Messages::Table)
                        .add_column(ColumnDef::new(column).boolean().not_null().default(false))
                        .to_owned(),
                )
                .await?;
            manager
                .create_index(
                    Index::create()
                        .name(index)
                        .table(Messages::Table)
                        .col(column)
                        .col(Messages::Id)
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }
    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for (column, index) in [
            (Messages::PendingReceipt, "ix-mail-pending-receipt"),
            (Messages::PendingProposal, "ix-mail-pending-proposal"),
        ] {
            manager
                .drop_index(Index::drop().name(index).table(Messages::Table).to_owned())
                .await?;
            manager
                .alter_table(
                    Table::alter()
                        .table(Messages::Table)
                        .drop_column(column)
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, DeriveIden)]
enum Messages {
    #[sea_orm(iden = "mail_messages")]
    Table,
    Id,
    PendingProposal,
    PendingReceipt,
}
