use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, RangeSheet};
use fgbudget_webui_model::Clock;

use crate::offset::offset_at;
use crate::range::{QuickPick, field_bound, to_field};

/// The range of time the log is read in: one press for the usual ones, or exact ends in the
/// viewer's time. Either end may stay open. `onset` gets the ends in Unix milliseconds.
#[component]
pub(crate) fn LogRange(
    since_ms: Option<i64>,
    until_ms: Option<i64>,
    clock: Clock,
    onset: EventHandler<(Option<i64>, Option<i64>)>,
    onclose: EventHandler<()>,
) -> Element {
    let field = move |at_ms: Option<i64>| {
        at_ms
            .map(|at_ms| to_field(at_ms, offset_at))
            .unwrap_or_default()
    };
    let mut from = use_signal(|| field(since_ms));
    let mut to = use_signal(|| field(until_ms));
    let is_backwards = match (
        field_bound(&from(), since_ms, false, offset_at),
        field_bound(&to(), until_ms, true, offset_at),
    ) {
        (Some(since), Some(until)) => since > until,
        _ => false,
    };
    let message = if is_backwards {
        "This is before the start."
    } else {
        ""
    };
    let apply = move |_| {
        let since = field_bound(&from.peek(), since_ms, false, offset_at);
        let until = field_bound(&to.peek(), until_ms, true, offset_at);
        onset.call((since, until));
    };
    rsx! {
        RangeSheet {
            title: "Time range",
            id: "log",
            kind: "datetime-local",
            from: from(),
            to: to(),
            message: message.to_owned(),
            onfrom: move |typed| from.set(typed),
            onto: move |typed| to.set(typed),
            onclose: move |()| onclose.call(()),
            quick: rsx! {
                for pick in QuickPick::ALL {
                    Button {
                        key: "{pick.label()}",
                        kind: ButtonKind::Quiet,
                        onclick: move |_| onset.call((Some(pick.since_ms(clock.now, offset_at)), None)),
                        "{pick.label()}"
                    }
                }
            },
            foot: rsx! {
                if since_ms.is_some() || until_ms.is_some() {
                    Button {
                        kind: ButtonKind::Quiet,
                        onclick: move |_| onset.call((None, None)),
                        "Any time"
                    }
                }
                Button { is_disabled: is_backwards, onclick: apply, "Show" }
            },
        }
    }
}
