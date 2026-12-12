use dioxus::prelude::*;
use fgbudget_webui_model::{AssistantMessage, BackendError, Turn, TurnUpdate};
use fgbudget_webui_provider_backend::Api;
use futures_util::future::{AbortHandle, Abortable};
use std::rc::Rc;

/// The open conversation's id, the last turn's answer, the words on their way and the draft.
#[derive(Clone, Copy)]
pub(crate) struct Talk {
    pub(crate) open: Signal<Option<String>>,
    pub(crate) last: Signal<Option<Turn>>,
    pub(crate) pending: Signal<Option<String>>,
    pub(crate) draft: Signal<String>,
    pub(crate) problem: Signal<String>,
    pub(crate) stream_id: Signal<Option<String>>,
    pub(crate) steps: Signal<Vec<AssistantMessage>>,
    pub(crate) text: Signal<String>,
    pub(crate) cancel: Signal<Option<AbortHandle>>,
}

/// A component's conversation state, empty at first.
pub(crate) fn use_talk() -> Talk {
    Talk {
        open: use_signal(|| None),
        last: use_signal(|| None),
        pending: use_signal(|| None),
        draft: use_signal(String::new),
        problem: use_signal(String::new),
        stream_id: use_signal(|| None),
        steps: use_signal(Vec::new),
        text: use_signal(String::new),
        cancel: use_signal(|| None),
    }
}

/// Sends a message on the open conversation and streams the answer into `talk`.
pub(crate) fn use_send(mut talk: Talk, api: Api) -> Callback<String> {
    // The drawer stays mounted when hidden, so only Stop cancels this request.
    use_callback(move |text: String| {
        if talk.pending.peek().is_some() {
            return;
        }
        let backend = api.backend();
        let open = talk.open.peek().clone();
        talk.pending.set(Some(text.clone()));
        talk.problem.set(String::new());
        talk.steps.set(Vec::new());
        talk.text.set(String::new());
        talk.stream_id.set(open.clone());
        spawn(async move {
            let update = Rc::new(move |event| {
                let mut talk = talk;
                match event {
                    TurnUpdate::Started(id) => talk.stream_id.set(Some(id)),
                    TurnUpdate::Text(words) => talk.text.write().push_str(&words),
                    TurnUpdate::Step(step) => {
                        talk.steps.write().push(step);
                        talk.text.set(String::new());
                    }
                }
            });
            let (stop, registration) = AbortHandle::new_pair();
            talk.cancel.set(Some(stop));
            let answer = Abortable::new(
                backend.stream_turn(open.as_deref(), &text, update),
                registration,
            )
            .await;
            talk.cancel.set(None);
            let Ok(answer) = answer else {
                talk.pending.set(None);
                let id = talk.stream_id.peek().clone();
                if let Some(id) = id {
                    talk.open.set(Some(id.clone()));
                    // Cancellation reaches the server after fetch aborts. Read the committed outcome.
                    for wait in [0, 100, 250, 500, 1000] {
                        if wait > 0 {
                            fgbudget_webui_provider_backend::sleep(wait).await;
                        }
                        let Ok(detail) = backend.conversation(&id).await else {
                            break;
                        };
                        if detail.messages.last().is_some_and(|m| m.ended.is_some()) {
                            break;
                        }
                    }
                }
                api.changed();
                return;
            };
            talk.pending.set(None);
            match answer {
                Ok(turn) => {
                    talk.open.set(Some(turn.conversation.id.clone()));
                    talk.last.set(Some(turn));
                    api.changed();
                }
                Err(error) => {
                    talk.draft.set(text);
                    if error == BackendError::Unauthenticated {
                        api.handle_error(&error);
                    } else {
                        talk.problem.set(error.to_string());
                    }
                    if error.is_not_found() {
                        api.changed();
                    }
                }
            }
        });
    })
}
