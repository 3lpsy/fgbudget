//! Work handed to another task or thread keeps the trace and the log fields it was handed over in.

use opentelemetry::Context;
use opentelemetry::trace::TraceContextExt;

use super::line::{LINES, capture, lines, text};
use crate::{
    Carried, Operation, Unit, current_identity, in_current_context, in_current_context_blocking,
    parse_parent,
};

const TRACE: &str = "0af7651916cd43dd8448eb211c80319c";

fn remote_parent() -> Context {
    let parent = parse_parent(&format!("00-{TRACE}-b7ad6b7169203331-01")).expect("a valid parent");
    Context::new().with_remote_span_context(parent)
}

#[tokio::test]
async fn carried_work_continues_the_trace_and_the_fields_it_was_handed_over_in() {
    let _turn = LINES.lock().await;
    let (buffer, _guard) = capture();
    let attached = remote_parent().attach();
    let request = tracing::info_span!("request", request_id = "req-1");
    let carried = request.in_scope(Carried::current);
    drop(attached);
    let later = tokio::spawn(carried.run(async {
        tracing::info!("sent later");
        current_identity().map(|identity| identity.trace_id)
    }));
    assert_eq!(later.await.unwrap().as_deref(), Some(TRACE));
    let lines = lines(&buffer);
    let line = lines.iter().find(|line| line.message == "sent later");
    let line = line.expect("the later task logged");
    assert_eq!(text(line, "request_id").as_deref(), Some("req-1"));
}

#[tokio::test]
async fn a_spawned_task_keeps_the_unit_it_was_spawned_in() {
    let _turn = LINES.lock().await;
    let (buffer, _guard) = capture();
    let _attached = remote_parent().attach();
    let mut detached = None;
    Unit::new(Operation::SyncApply)
        .with_budget("budget-1")
        .run(async {
            detached = Some(tokio::spawn(in_current_context(async {
                tracing::warn!("applied later");
                current_identity().map(|identity| identity.trace_id)
            })));
        })
        .await;
    let identity = detached.expect("spawned").await.unwrap();
    assert_eq!(identity.as_deref(), Some(TRACE));
    let lines = lines(&buffer);
    let line = lines.iter().find(|line| line.message == "applied later");
    let line = line.expect("the spawned task logged");
    assert_eq!(text(line, "op").as_deref(), Some("sync.apply"));
    assert_eq!(text(line, "budget_id").as_deref(), Some("budget-1"));
}

#[tokio::test]
async fn blocking_work_keeps_the_trace_and_the_unit_span() {
    let _turn = LINES.lock().await;
    let (buffer, _guard) = capture();
    let _attached = remote_parent().attach();
    // The process's subscriber is global; this test's is the thread's, so it is handed over.
    let dispatch = tracing::dispatcher::get_default(Clone::clone);
    let identity = Unit::new(Operation::SyncPack)
        .run(async {
            let work = in_current_context_blocking(|| {
                tracing::info!("packed off the async threads");
                current_identity().map(|identity| identity.trace_id)
            });
            let on_thread = move || tracing::dispatcher::with_default(&dispatch, work);
            tokio::task::spawn_blocking(on_thread).await.unwrap()
        })
        .await;
    assert_eq!(identity.as_deref(), Some(TRACE));
    let lines = lines(&buffer);
    let line = lines
        .iter()
        .find(|line| line.message == "packed off the async threads");
    let line = line.expect("the blocking thread logged");
    assert_eq!(text(line, "op").as_deref(), Some("sync.pack"));
    assert_eq!(text(line, "trace_id").as_deref(), Some(TRACE));
}
