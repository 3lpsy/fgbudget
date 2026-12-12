use std::cell::Cell;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use fgbudget_webui_model::BackendError;

use crate::session_work::while_current;
use crate::write::refusal;

#[test]
fn a_late_reply_cannot_start_the_next_write_or_publish_an_undo() {
    let current = Cell::new(true);
    let answered = Cell::new(false);
    let submitted = Cell::new(0);
    let activity = async {
        submitted.set(1);
        poll_fn(|_| {
            if answered.get() {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
        submitted.set(2);
    };
    let mut work = pin!(while_current(activity, || current.get()));
    let mut context = Context::from_waker(Waker::noop());
    assert!(work.as_mut().poll(&mut context).is_pending());
    assert_eq!(submitted.get(), 1);
    current.set(false);
    answered.set(true);
    assert_eq!(work.as_mut().poll(&mut context), Poll::Ready(None));
    assert_eq!(submitted.get(), 1);
}

#[test]
fn a_conflict_reads_in_the_form_words_when_the_form_has_them() {
    let taken = BackendError::Conflict("An account has that name already".into());
    assert_eq!(
        refusal(&taken, "Choose another name."),
        "Choose another name."
    );
    assert_eq!(refusal(&taken, ""), "An account has that name already");
    let invalid = BackendError::invalid("Enter a name");
    assert_eq!(refusal(&invalid, "Choose another name."), "Enter a name");
}
