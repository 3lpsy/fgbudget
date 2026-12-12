use std::rc::Rc;

use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};

use super::listing::{MOST_ROWS, PickOption, Row, listed};
use super::recent::{recent, remember, show};

/// A choice from a long list: a field that opens the list under a search box. Typing
/// narrows it, the best match is highlighted so Enter picks it, the arrow keys move and
/// Escape closes. `recent` names what was picked before (such as `category`), listed first
/// while nothing is typed. `is_bare` drops the frame, as for `Select`.
#[component]
pub fn Picker(
    #[props(into)] id: String,
    #[props(into)] label: String,
    options: Vec<PickOption>,
    #[props(into)] value: String,
    #[props(default = "Choose".to_owned(), into)] placeholder: String,
    #[props(default, into)] recent_name: String,
    #[props(default)] is_bare: bool,
    onchange: EventHandler<String>,
) -> Element {
    let mut is_open = use_signal(|| false);
    let mut query = use_signal(String::new);
    let mut active = use_signal(|| 0_usize);
    let mut field = use_signal(|| None::<Rc<MountedData>>);
    let chosen = options.iter().find(|option| option.value == value);
    let shown = chosen.map_or(placeholder, |option| option.label.clone());
    let rows = if is_open() {
        listed(&options, &query(), &recent(&recent_name))
    } else {
        Vec::new()
    };
    let found: Vec<usize> = rows
        .iter()
        .filter_map(|row| match row {
            Row::Option(index) => Some(*index),
            Row::Heading(_) => None,
        })
        .take(MOST_ROWS)
        .collect();
    let is_cut = rows.len() > found.len() && found.len() == MOST_ROWS;
    let at = active().min(found.len().saturating_sub(1));
    let mut close = move || {
        is_open.set(false);
        query.set(String::new());
        // The keyboard goes back to the field, as after a native select.
        if let Some(field) = field() {
            spawn(async move {
                let _ = field.set_focus(true).await;
            });
        }
    };
    let pick = {
        let (options, name) = (options.clone(), recent_name.clone());
        use_callback(move |index: usize| {
            if let Some(option) = options.get(index) {
                remember(&name, &option.value);
                onchange.call(option.value.clone());
            }
            close();
        })
    };
    let (list_id, active_id) = (format!("{id}-list"), format!("{id}-opt-{at}"));
    let highlighted = active_id.clone();
    use_effect(use_reactive!(|highlighted| show(&highlighted)));
    let open = {
        let (options, value) = (options.clone(), value.clone());
        move |_| {
            // With nothing typed the list is as given, so the chosen one is where it starts.
            let rows = listed(&options, "", &[]);
            let ahead = rows.iter().filter_map(|row| match row {
                Row::Option(index) => Some(*index),
                Row::Heading(_) => None,
            });
            let own = ahead
                .take(MOST_ROWS)
                .position(|index| options[index].value == value);
            active.set(if recent(&recent_name).is_empty() {
                own.unwrap_or(0)
            } else {
                0
            });
            is_open.set(true);
        }
    };
    let last = found.len().saturating_sub(1);
    let chosen_index = found.get(at).copied();
    let mut position = 0_usize;
    rsx! {
        div { class: if is_bare { "pkw" } else { "pkw inp" },
            button {
                class: "pkf",
                id: "{id}",
                r#type: "button",
                role: "combobox",
                "aria-haspopup": "listbox",
                "aria-expanded": "{is_open()}",
                "aria-label": "{label}: {shown}",
                onmounted: move |element| field.set(Some(element.data())),
                onclick: open,
                span { class: "trunc", "{shown}" }
                if !is_bare {
                    Glyph { icon: Icon::Down, size: IconSize::Small }
                }
            }
            if is_open() {
                div { class: "pks", onclick: move |_| close() }
                div {
                    class: "pk",
                    role: "dialog",
                    "aria-label": "{label}",
                    // A key or a press here is the picker's own, not the sheet's around it.
                    onclick: move |event| event.stop_propagation(),
                    div { class: "pkh",
                        div { class: "inp",
                            Glyph { icon: Icon::Search, size: IconSize::Small }
                            input {
                                id: "{id}-search",
                                r#type: "text",
                                role: "combobox",
                                autocomplete: "off",
                                autocapitalize: "off",
                                spellcheck: "false",
                                enterkeyhint: "done",
                                placeholder: "Search",
                                "aria-label": "Search {label}",
                                "aria-expanded": "true",
                                "aria-autocomplete": "list",
                                "aria-controls": "{list_id}",
                                "aria-activedescendant": "{active_id}",
                                value: "{query}",
                                onmounted: move |element| async move {
                                    let _ = element.set_focus(true).await;
                                },
                                oninput: move |event| {
                                    query.set(event.value());
                                    active.set(0);
                                },
                                onkeydown: move |event| match event.key() {
                                    Key::ArrowDown => {
                                        event.prevent_default();
                                        active.set((at + 1).min(last));
                                    }
                                    Key::ArrowUp => {
                                        event.prevent_default();
                                        active.set(at.saturating_sub(1));
                                    }
                                    Key::Enter => {
                                        event.prevent_default();
                                        event.stop_propagation();
                                        if let Some(index) = chosen_index {
                                            pick.call(index);
                                        }
                                    }
                                    Key::Escape => {
                                        event.stop_propagation();
                                        close();
                                    }
                                    Key::Tab => close(),
                                    _ => {}
                                },
                            }
                        }
                        button { class: "x", r#type: "button", onclick: move |_| close(), "Cancel" }
                    }
                    div { class: "pkl", id: "{list_id}", role: "listbox", "aria-label": "{label}",
                        for row in rows.iter() {
                            match row {
                                Row::Heading(name) => rsx! {
                                    div { key: "h-{name}", class: "pkg", role: "presentation", "{name}" }
                                },
                                Row::Option(index) => {
                                    let (index, place) = (*index, position);
                                    position += 1;
                                    let option = &options[index];
                                    rsx! {
                                        if place < MOST_ROWS {
                                            div {
                                                key: "o-{place}",
                                                class: if place == at { "pko on" } else { "pko" },
                                                id: "{id}-opt-{place}",
                                                role: "option",
                                                "aria-selected": "{option.value == value}",
                                                onclick: move |_| pick.call(index),
                                                span { class: "trunc", "{option.label}" }
                                                if !query().trim().is_empty() && !option.group.is_empty() {
                                                    span { class: "faint", "{option.group}" }
                                                }
                                                if option.value == value {
                                                    Glyph { icon: Icon::Check, size: IconSize::Small }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if found.is_empty() {
                            p { class: "pkn", role: "status", "Nothing matches" }
                        }
                        if is_cut {
                            p { class: "pkn", role: "status", "Type to see more" }
                        }
                    }
                }
            }
        }
    }
}
