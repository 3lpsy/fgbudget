use sea_orm::{ConnectionTrait, DatabaseConnection, DbErr};

// The comment is part of the statement SQLite stores, so it stays.
const TABLE: &str = r#"
  CREATE TABLE IF NOT EXISTS messages_pending
    (dataset TEXT NOT NULL,
     row TEXT NOT NULL,
     column TEXT NOT NULL,
     timestamp TEXT NOT NULL,
     -- Serialized string form, e.g. "S:hello" (see `serializeValue`)
     value TEXT NOT NULL,
     PRIMARY KEY (dataset, row, column));
"#;

/// 1788468782000: where a client keeps messages that name schema it does not have yet.
pub(super) async fn run(db: &DatabaseConnection) -> Result<(), DbErr> {
    db.execute_unprepared(TABLE).await.map(|_| ())
}
