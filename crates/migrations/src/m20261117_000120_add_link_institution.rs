use sea_orm_migration::prelude::*;

/// `bank_account_links.institution_name` and `institution_domain`: the institution each
/// linked account belongs to, since one connection may reach several. A sync fills them.
#[derive(DeriveMigrationName)]
pub struct Migration;

// SQLite alters one column per statement.
const COLUMNS: [BankAccountLinks; 2] = [
    BankAccountLinks::InstitutionName,
    BankAccountLinks::InstitutionDomain,
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for column in COLUMNS {
            manager
                .alter_table(
                    Table::alter()
                        .table(BankAccountLinks::Table)
                        .add_column(ColumnDef::new(column).string().null())
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for column in COLUMNS {
            manager
                .alter_table(
                    Table::alter()
                        .table(BankAccountLinks::Table)
                        .drop_column(column)
                        .to_owned(),
                )
                .await?;
        }
        Ok(())
    }
}

#[derive(DeriveIden, Clone, Copy)]
enum BankAccountLinks {
    #[sea_orm(iden = "bank_account_links")]
    Table,
    InstitutionName,
    InstitutionDomain,
}
