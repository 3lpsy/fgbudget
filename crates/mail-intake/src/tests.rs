use std::sync::Arc;

use fgbudget_bridge_fixtures::{FILE, Home, at};
use fgbudget_mail::{delete_messages, find_messages};

use crate::{Mail, MailSettings};

#[tokio::test]
async fn reading_again_skips_a_message_deleted_meanwhile_and_reads_the_rest() {
    let home = Home::new().await;
    let settings = MailSettings::new(7, 0).expect("settings");
    let budgets = Arc::clone(&home.budgets);
    let (mail, _wishes) = Mail::new(home.db.clone(), budgets, settings, None, None);
    let day = at("2026-03-10");
    let mut ids = Vec::new();
    for text in ["Total 4.50", "Total 6.25"] {
        let pasted = ("Receipt", Some("hello@cornercafe.test"), text);
        let message = mail.paste(FILE, pasted, day).await.expect("pasted");
        ids.push(message.id);
    }
    let taken = find_messages(&home.db, FILE, &ids).await.expect("found");
    assert_eq!(taken.len(), 2);
    delete_messages(&home.db, FILE, &ids[..1])
        .await
        .expect("deleted");
    let done = mail.read_again(FILE, taken, day).await.expect("read again");
    assert_eq!(done.changed, 1);
    let skipped: Vec<(&str, &str)> = done
        .skipped
        .iter()
        .map(|skip| (skip.id.as_str(), skip.reason))
        .collect();
    assert_eq!(skipped, [(ids[0].as_str(), "Not found")]);
}
