use sea_orm_migration::prelude::*;

/// `mail_contents` and `mail_attachments`: a message's text and files, which retention
/// removes while the message's row stays.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Contents::Table)
                    .col(
                        ColumnDef::new(Contents::MailId)
                            .string_len(36)
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Contents::Text).text().not_null())
                    .col(ColumnDef::new(Contents::CreatedAt).timestamp().not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-mail_contents-mail_id")
                            .from(Contents::Table, Contents::MailId)
                            .to(Messages::Table, Messages::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;
        // Retention finds the oldest texts without reading them.
        manager
            .create_index(
                Index::create()
                    .name("idx-mail_contents-created_at")
                    .table(Contents::Table)
                    .col(Contents::CreatedAt)
                    .to_owned(),
            )
            .await?;
        manager
            .create_table(
                Table::create()
                    .table(Attachments::Table)
                    .col(
                        ColumnDef::new(Attachments::MailId)
                            .string_len(36)
                            .not_null(),
                    )
                    .col(ColumnDef::new(Attachments::Idx).integer().not_null())
                    .col(ColumnDef::new(Attachments::Name).string().not_null())
                    .col(ColumnDef::new(Attachments::ContentType).string().not_null())
                    .col(ColumnDef::new(Attachments::Size).big_integer().not_null())
                    .col(ColumnDef::new(Attachments::Bytes).blob().null())
                    .primary_key(
                        Index::create()
                            .col(Attachments::MailId)
                            .col(Attachments::Idx),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk-mail_attachments-mail_id")
                            .from(Attachments::Table, Attachments::MailId)
                            .to(Messages::Table, Messages::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Attachments::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(Contents::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Contents {
    #[sea_orm(iden = "mail_contents")]
    Table,
    MailId,
    Text,
    CreatedAt,
}

#[derive(DeriveIden)]
enum Attachments {
    #[sea_orm(iden = "mail_attachments")]
    Table,
    MailId,
    Idx,
    Name,
    ContentType,
    Size,
    Bytes,
}

#[derive(DeriveIden)]
enum Messages {
    #[sea_orm(iden = "mail_messages")]
    Table,
    Id,
}
