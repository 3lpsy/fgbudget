use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;

/// A detached write may outlive its form. Check the initiating session on every wake so
/// the next request in a multi-step undo cannot be sent against a newly selected budget.
pub(crate) async fn while_current<F: Future>(
    work: F,
    current: impl Fn() -> bool,
) -> Option<F::Output> {
    let mut work = pin!(work);
    poll_fn(|cx| {
        if !current() {
            return Poll::Ready(None);
        }
        work.as_mut()
            .poll(cx)
            .map(|answer| current().then_some(answer))
    })
    .await
}
