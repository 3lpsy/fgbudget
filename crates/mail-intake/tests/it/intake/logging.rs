use super::*;
use fgbudget_logging::{Level, LogBuffer, LogEntry, LogQuery};
use fgbudget_mail_rules::Reader;

fn logs(buffer: &LogBuffer) -> Vec<LogEntry> {
    let mut lines = buffer.search(&LogQuery::default(), 0, 10_000).0;
    lines.retain(|line| line.target == "fgbudget_mail_intake::observe");
    for line in &lines {
        assert_eq!(line.level, Level::Info);
        assert_eq!(line.fields["budget_id"], FILE);
        assert!(line.fields["mail_id"].as_str().is_some());
        let fields = serde_json::to_string(&line.fields).unwrap();
        for private in [
            "Corner Cafe",
            "Pelican",
            "orders@",
            "PG-10442",
            "12.40",
            "subject",
        ] {
            assert!(!fields.contains(private), "{fields}");
        }
    }
    lines.reverse();
    buffer.set_limits(0, 0);
    buffer.set_limits(10_000, 16 * 1024 * 1024);
    lines
}

#[tokio::test]
async fn skips_explain_why_no_model_was_called_and_report_ambiguous_matching() {
    let desk = desk(true).await;
    let buffer = Arc::new(LogBuffer::new(10_000, 16 * 1024 * 1024));
    let _capture = fgbudget_logging::capture(buffer.clone());
    for _ in 0..2 {
        desk.home
            .enter("2026-03-09", -1240, Some("Pelican Grocery"), None)
            .await;
    }
    let simple = RECEIPT.replace("Oat milk 6.98\nSourdough loaf 4.50\n", "");
    desk.deliver("m1", &simple);
    desk.mail.run(FILE, at("2026-03-10")).await.unwrap();
    let lines = logs(&buffer);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0].message, "mail model skipped");
    assert_eq!(lines[0].fields["reason"], "reading_complete");
    assert_eq!(lines[1].fields["state"], "attention");
    assert_eq!(lines[1].fields["reason"], "several_matches");
    assert_eq!(lines[1].fields["candidates"], 2);
    let message = desk.only_message().await;
    desk.rule(
        ConditionKind::SubjectContains,
        "receipt",
        Actions {
            reader: Reader::Patterns,
            ..Actions::default()
        },
    )
    .await;
    desk.mail
        .reprocess(FILE, &[message.id], at("2026-03-11"))
        .await
        .unwrap();
    let lines = logs(&buffer);
    assert_eq!(lines[0].fields["reason"], "patterns_only");
}

#[tokio::test]
async fn outage_probe_and_retry_are_distinct_from_messages_skipped_in_the_batch() {
    let desk = desk(true).await;
    let buffer = Arc::new(LogBuffer::new(10_000, 16 * 1024 * 1024));
    let _capture = fgbudget_logging::capture(buffer.clone());
    desk.model.fail(Some(503));
    desk.deliver("m1", NO_TOTAL);
    desk.deliver("m2", HARBOR);
    desk.mail.run(FILE, at("2026-03-10")).await.unwrap();
    let lines = logs(&buffer);
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.message == "mail model reading started")
            .count(),
        1
    );
    assert!(
        lines
            .iter()
            .any(|line| line.message == "mail model reading finished"
                && line.fields["outcome"] == "outage")
    );
    assert!(lines.iter().any(
        |line| line.message == "mail model health probe" && line.fields["outcome"] == "outage"
    ));
    assert!(lines.iter().any(|line| line.message == "mail model skipped"
        && line.fields["reason"] == "batch_model_outage"));
    desk.model.fail(None);
    desk.model.fail_containing("Corner Cafe", 500);
    desk.model
        .reply("mail_reading", harbor_reading("2026-03-09", "1.50"));
    desk.mail.run(FILE, at("2026-03-11")).await.unwrap();
    let lines = logs(&buffer);
    assert!(lines.iter().any(|line| line.message == "mail model reading started" && line.fields["attempt"] == 2));
    assert!(
        lines
            .iter()
            .any(|line| line.message == "mail model health probe"
                && line.fields["outcome"] == "available")
    );
    assert!(
        lines
            .iter()
            .any(|line| line.message == "mail model reading finished"
                && line.fields["outcome"] == "answered")
    );
}

#[tokio::test]
async fn model_use_is_logged_even_when_pattern_fields_win() {
    let desk = desk(true).await;
    let buffer = Arc::new(LogBuffer::new(10_000, 16 * 1024 * 1024));
    let _capture = fgbudget_logging::capture(buffer.clone());
    desk.model
        .reply("mail_reading", harbor_reading("2026-03-09", "1.50"));
    desk.deliver("m1", RECEIPT);
    desk.mail.run(FILE, at("2026-03-10")).await.unwrap();
    let message = desk.only_message().await;
    assert_eq!(
        message.reading.amount.unwrap().by,
        fgbudget_mail_read::Source::Pattern
    );
    let lines = logs(&buffer);
    let started = lines
        .iter()
        .find(|line| line.message == "mail model reading started")
        .unwrap();
    assert_eq!(started.fields["mail_id"], message.id);
    assert_eq!(started.fields["model"], "gemma-4-12b");
    let finished = lines
        .iter()
        .find(|line| line.message == "mail model reading finished")
        .unwrap();
    assert_eq!(finished.fields["outcome"], "answered");
    assert_eq!(finished.fields["attempt"], 1);

    desk.model.reply("mail_reading", json!({}));
    desk.mail
        .reprocess(FILE, &[message.id], at("2026-03-11"))
        .await
        .unwrap();
    let lines = logs(&buffer);
    let finished = lines
        .iter()
        .find(|line| line.message == "mail model reading finished")
        .unwrap();
    assert_eq!(finished.fields["outcome"], "failed");
}
