//! How a unit's closing line says it ended when its error is private or it panicked.

use fgbudget_logging::Level;

use super::line::{LINES, capture, lines, text};
use crate::{Operation, Unit, note_peer, note_status};

#[tokio::test]
async fn a_reported_failure_names_its_kind_and_never_quotes_the_error() {
    let _turn = LINES.lock().await;
    let (buffer, _guard) = capture();
    let reason = |_: &String| "the bridge refused the claim";
    let failed: Result<(), String> = Unit::new(Operation::SimplefinClaim)
        .run_reported(
            async {
                note_peer("bridge.example", None);
                note_status(403);
                Err("refused https://bridge.example/claim/planted-token".to_owned())
            },
            reason,
        )
        .await;
    // The caller keeps the whole error for itself.
    assert!(failed.unwrap_err().contains("planted"));
    let lines = lines(&buffer);
    let [line] = &lines[..] else {
        panic!("one call is one line: {lines:?}");
    };
    assert_eq!(
        (line.level, line.message.as_str()),
        (Level::Warn, "outbound call failed")
    );
    assert_eq!(
        text(line, "error").as_deref(),
        Some("the bridge refused the claim")
    );
    assert_eq!(line.fields["status"], 403);
    assert!(!format!("{:?}", line.fields).contains("planted"));
}

#[tokio::test]
async fn a_unit_dropped_by_a_panic_failed_and_one_dropped_by_its_caller_was_cancelled() {
    let _turn = LINES.lock().await;
    let (buffer, _guard) = capture();
    let panicked = tokio::spawn(Unit::new(Operation::ModelChat).run(async {
        note_peer("models.example", Some("/v1/chat/completions"));
        panic!("the model client broke");
    }));
    assert!(panicked.await.unwrap_err().is_panic());
    let pending = Unit::new(Operation::ModelChat).run(std::future::pending::<()>());
    let gave_up = tokio::time::timeout(std::time::Duration::from_millis(1), pending).await;
    assert!(gave_up.is_err());
    let lines = lines(&buffer);
    let [failed, cancelled] = &lines[..] else {
        panic!("two calls are two lines: {lines:?}");
    };
    assert_eq!(
        (failed.level, failed.message.as_str()),
        (Level::Warn, "outbound call failed")
    );
    assert_eq!(text(failed, "error").as_deref(), Some("the unit panicked"));
    assert_eq!(
        (cancelled.level, cancelled.message.as_str()),
        (Level::Warn, "outbound call cancelled")
    );
}

#[test]
fn an_outbound_call_is_answered_only_in_2xx() {
    for operation in Operation::ALL {
        assert!(operation.is_answer(200) && operation.is_answer(204));
        assert!(!operation.is_answer(304) && !operation.is_answer(404));
    }
}
