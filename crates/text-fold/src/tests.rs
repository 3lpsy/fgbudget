use std::borrow::Cow;

use sea_orm::sqlx::sqlite::SqliteConnection;
use sea_orm::sqlx::{self, Connection};

use crate::{fold, register};

#[test]
fn fold_ignores_case_and_accents_as_upstream_does() {
    let cases = [
        ("École", "ecole"),
        ("ÉCOLE", "ecole"),
        ("naïve Café", "naive cafe"),
        ("Ελλάδα", "ελλαδα"),
        ("Ёлка", "елка"),
        ("İstanbul", "istanbul"),
        ("Straße", "straße"),
        ("Cafe\u{301}", "cafe"),
    ];
    for (text, folded) in cases {
        assert_eq!(fold(text), folded, "{text}");
    }
}

#[test]
fn fold_of_lowercase_ascii_borrows() {
    assert!(matches!(fold("payee 0042"), Cow::Borrowed("payee 0042")));
    assert_eq!(fold("Payee 0042"), "payee 0042");
}

#[tokio::test]
async fn fold_in_sql_is_the_fold_and_keeps_null() {
    let mut db = SqliteConnection::connect("sqlite::memory:").await.unwrap();
    register(&mut db).await.unwrap();
    let folded: Option<String> = sqlx::query_scalar("SELECT fgb_fold(?)")
        .bind("Café LUMIÈRE")
        .fetch_one(&mut db)
        .await
        .unwrap();
    assert_eq!(folded.as_deref(), Some("cafe lumiere"));
    let none: Option<String> = sqlx::query_scalar("SELECT fgb_fold(NULL)")
        .fetch_one(&mut db)
        .await
        .unwrap();
    assert_eq!(none, None);
    let found: i64 = sqlx::query_scalar("SELECT instr(fgb_fold('École Lumière'), ?) > 0")
        .bind(fold("LUMIERE").into_owned())
        .fetch_one(&mut db)
        .await
        .unwrap();
    assert_eq!(found, 1);
}
