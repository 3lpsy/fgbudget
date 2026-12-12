use sea_orm_migration::prelude::*;

/// `mail_messages`: every received message of a budget and what became of it.
#[derive(DeriveMigrationName)]
pub struct Migration;

fn text(column: Messages) -> ColumnDef {
    ColumnDef::new(column).string().null().to_owned()
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let id = ColumnDef::new(Messages::Id)
            .string_len(36)
            .not_null()
            .primary_key()
            .to_owned();
        let mut table = Table::create();
        table
            .table(Messages::Table)
            .col(id)
            .col(ColumnDef::new(Messages::FileId).string().not_null())
            .col(text(Messages::ObjectKey))
            .col(text(Messages::MessageId))
            .col(ColumnDef::new(Messages::ReceivedAt).timestamp().not_null());
        for column in [
            Messages::Sender,
            Messages::SenderName,
            Messages::Forwarder,
            Messages::Recipient,
        ] {
            table.col(text(column));
        }
        table
            .col(ColumnDef::new(Messages::Subject).string().not_null())
            .col(ColumnDef::new(Messages::State).string_len(16).not_null());
        for column in [Messages::Reason, Messages::IgnoredBy, Messages::Merchant] {
            table.col(text(column));
        }
        table.col(ColumnDef::new(Messages::Amount).big_integer().null());
        for column in [
            Messages::Date,
            Messages::OrderNumber,
            Messages::MerchantBy,
            Messages::AmountBy,
            Messages::DateBy,
        ] {
            table.col(text(column));
        }
        table.col(ColumnDef::new(Messages::Lines).text().null());
        for column in [
            Messages::PayeeId,
            Messages::CategoryId,
            Messages::AccountId,
            Messages::ChosenBy,
            Messages::RuleId,
            Messages::TransactionId,
            Messages::ProposalId,
        ] {
            table.col(text(column));
        }
        table
            .col(ColumnDef::new(Messages::Candidates).text().null())
            .col(
                ColumnDef::new(Messages::Attempts)
                    .integer()
                    .not_null()
                    .default(0),
            )
            .col(
                ColumnDef::new(Messages::AttachmentCount)
                    .integer()
                    .not_null()
                    .default(0),
            )
            .col(ColumnDef::new(Messages::CreatedAt).timestamp().not_null())
            .col(ColumnDef::new(Messages::UpdatedAt).timestamp().not_null())
            .foreign_key(
                ForeignKey::create()
                    .name("fk-mail_messages-file_id")
                    .from(Messages::Table, Messages::FileId)
                    .to(Files::Table, Files::Id)
                    .on_delete(ForeignKeyAction::Cascade),
            );
        manager.create_table(table.to_owned()).await?;
        let indexes = [
            (
                "idx-mail_messages-object_key",
                vec![Messages::ObjectKey],
                true,
            ),
            (
                "idx-mail_messages-message_id",
                vec![Messages::FileId, Messages::MessageId],
                true,
            ),
            // A page of a file's messages, newest first, of one state or all.
            (
                "idx-mail_messages-listed",
                vec![Messages::FileId, Messages::ReceivedAt, Messages::Id],
                false,
            ),
            (
                "idx-mail_messages-state",
                vec![
                    Messages::FileId,
                    Messages::State,
                    Messages::ReceivedAt,
                    Messages::Id,
                ],
                false,
            ),
            (
                "idx-mail_messages-transaction",
                vec![Messages::FileId, Messages::TransactionId],
                false,
            ),
        ];
        for (name, columns, is_unique) in indexes {
            let mut index = Index::create();
            index.name(name).table(Messages::Table);
            for column in columns {
                index.col(column);
            }
            if is_unique {
                index.unique();
            }
            manager.create_index(index.to_owned()).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Messages::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden, Clone, Copy)]
enum Messages {
    #[sea_orm(iden = "mail_messages")]
    Table,
    Id,
    FileId,
    ObjectKey,
    MessageId,
    ReceivedAt,
    Sender,
    SenderName,
    Forwarder,
    Recipient,
    Subject,
    State,
    Reason,
    IgnoredBy,
    Merchant,
    Amount,
    Date,
    OrderNumber,
    MerchantBy,
    AmountBy,
    DateBy,
    Lines,
    PayeeId,
    CategoryId,
    AccountId,
    ChosenBy,
    RuleId,
    TransactionId,
    ProposalId,
    Candidates,
    Attempts,
    AttachmentCount,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Files {
    #[sea_orm(iden = "files")]
    Table,
    Id,
}
