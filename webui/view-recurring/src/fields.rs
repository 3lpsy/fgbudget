use dioxus::prelude::*;
use fgbudget_webui_component_kit::{
    AmountInput, DateInput, Field, Options, Picker, Picks, Select, TextInput, Toggle,
};
use fgbudget_webui_model::RecurringCadence;

use crate::draft::Draft;

/// The cadences a person can choose, and the item's own when it is none of them.
fn cadences(current: RecurringCadence) -> Options {
    let mut choices: Vec<RecurringCadence> = RecurringCadence::CHOICES.to_vec();
    if !choices.contains(&current) {
        choices.push(current);
    }
    choices
        .into_iter()
        .map(|cadence| (cadence.as_str().to_owned(), cadence.label().to_owned()))
        .collect()
}

fn cadence_of(value: &str, fallback: RecurringCadence) -> RecurringCadence {
    RecurringCadence::CHOICES
        .into_iter()
        .find(|cadence| cadence.as_str() == value)
        .unwrap_or(fallback)
}

/// One amount, or both ends of a range while "Varies" is on. Both share one row, so turning
/// it on or off moves nothing below.
#[component]
fn AmountRow(draft: Signal<Draft>, onedit: EventHandler<()>, onenter: EventHandler<()>) -> Element {
    let mut draft = draft;
    let current = draft();
    rsx! {
        div { class: "rfa",
            if current.varies {
                Field { label: "From", for_id: "rf-low",
                    AmountInput {
                        id: "rf-low",
                        value: current.low.clone(),
                        label: "From",
                        oninput: move |text: String| {
                            onedit.call(());
                            draft.write().low = text;
                        },
                        oncommit: move |()| onenter.call(()),
                    }
                }
                Field { label: "To", for_id: "rf-high",
                    AmountInput {
                        id: "rf-high",
                        value: current.high.clone(),
                        label: "To",
                        oninput: move |text: String| {
                            onedit.call(());
                            draft.write().high = text;
                        },
                        oncommit: move |()| onenter.call(()),
                    }
                }
            } else {
                div { class: "one",
                    Field { label: "Amount", for_id: "rf-amount",
                        AmountInput {
                            id: "rf-amount",
                            value: current.amount.clone(),
                            label: "Amount",
                            oninput: move |text: String| {
                                onedit.call(());
                                draft.write().amount = text;
                            },
                            oncommit: move |()| onenter.call(()),
                        }
                    }
                }
            }
            div { class: "field rfv",
                span { class: "lab", "Varies" }
                Toggle {
                    label: "Varies",
                    is_on: current.varies,
                    onchange: move |on: bool| {
                        onedit.call(());
                        draft.write().set_varies(on);
                    },
                }
            }
        }
    }
}

/// The fields an item has, shared by the add and the edit sheet. `children` sit under the
/// name: the payee and account, which only a new item chooses.
#[component]
pub(crate) fn DraftFields(
    draft: Signal<Draft>,
    categories: Picks,
    #[props(into)] date_label: String,
    /// Called on every edit: an old refusal no longer describes the form.
    onedit: EventHandler<()>,
    onenter: EventHandler<()>,
    children: Element,
) -> Element {
    let mut draft = draft;
    let current = draft();
    rsx! {
        div { class: "rform",
            Field { label: "Name", for_id: "rf-name",
                TextInput {
                    id: "rf-name",
                    value: current.name.clone(),
                    placeholder: "The payee's name when empty",
                    oninput: move |text: String| {
                        onedit.call(());
                        draft.write().name = text;
                    },
                    onenter: move |()| onenter.call(()),
                }
            }
            {children}
            div { class: "rf2",
                Field { label: "Category", for_id: "rf-category",
                    Picker {
                        id: "rf-category",
                        label: "Category",
                        options: categories,
                        value: current.category_id.clone(),
                        recent_name: "category",
                        onchange: move |id: String| {
                            onedit.call(());
                            draft.write().category_id = id;
                        },
                    }
                }
                Field { label: "Cadence", for_id: "rf-cadence",
                    Select {
                        id: "rf-cadence",
                        label: "Cadence",
                        options: cadences(current.cadence),
                        value: current.cadence.as_str(),
                        onchange: move |value: String| {
                            onedit.call(());
                            let mut held = draft.write();
                            held.cadence = cadence_of(&value, held.cadence);
                        },
                    }
                }
            }
            AmountRow { draft, onedit, onenter }
            div { class: "rf2",
                Field { label: date_label.clone(), for_id: "rf-date",
                    DateInput {
                        id: "rf-date",
                        value: current.date.clone(),
                        oninput: move |text: String| {
                            onedit.call(());
                            draft.write().date = text;
                        },
                    }
                }
                div { class: "field rfv",
                    span { class: "lab", "Set aside" }
                    Toggle {
                        label: "Set aside monthly",
                        is_on: current.set_aside,
                        onchange: move |on: bool| {
                            onedit.call(());
                            draft.write().set_aside = on;
                        },
                    }
                }
            }
        }
    }
}
