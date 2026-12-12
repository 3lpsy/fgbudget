use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon};
use fgbudget_webui_component_kit::{IconButton, MenuItem, MoreMenu};
use fgbudget_webui_model::{Id, MailRule};

use crate::choices::Choices;
use crate::rule_draft::sentence;

/// A move asked of the list: the rule and the place it goes, from 0.
pub(crate) type Move = (Id, u32);

/// One button that moves a rule a place; it stays, greyed, where there is nowhere to go.
#[component]
fn Step(
    icon: Icon,
    #[props(into)] label: String,
    is_off: bool,
    onclick: EventHandler<()>,
) -> Element {
    rsx! {
        button {
            class: "icbtn",
            r#type: "button",
            "aria-label": "{label}",
            title: "{label}",
            disabled: is_off,
            onclick: move |_| onclick.call(()),
            Glyph { icon }
        }
    }
}

/// A rule in its place: the name over what it does, said as a sentence. A writer moves it a
/// place at a time, edits it with the pencil, and finds the rest under "...".
#[component]
pub(crate) fn RuleRow(
    rule: MailRule,
    /// Its place, from 0, among `count`.
    index: usize,
    count: usize,
    choices: Choices,
    can_write: bool,
    onedit: EventHandler<MailRule>,
    onmove: EventHandler<Move>,
    ondelete: EventHandler<Id>,
) -> Element {
    let said = sentence(&rule.conditions, &rule.actions, |id| choices.name_of(id));
    let place = u32::try_from(index).unwrap_or(u32::MAX);
    let last = u32::try_from(count.saturating_sub(1)).unwrap_or(u32::MAX);
    let (is_first, is_last) = (index == 0, index + 1 >= count);
    let id = rule.id.clone();
    let go = use_callback(move |position: u32| onmove.call((id.clone(), position)));
    let up = use_callback(move |()| go.call(place.saturating_sub(1)));
    let down = use_callback(move |()| go.call(place.saturating_add(1).min(last)));
    let top = use_callback(move |()| go.call(0));
    let bottom = use_callback(move |()| go.call(last));
    let gone = rule.id.clone();
    let delete = use_callback(move |()| ondelete.call(gone.clone()));
    let mut menu = Vec::new();
    if !is_first {
        menu.push(MenuItem::new("Move up", up));
        menu.push(MenuItem::new("Move to top", top));
    }
    if !is_last {
        menu.push(MenuItem::new("Move down", down));
        menu.push(MenuItem::new("Move to bottom", bottom));
    }
    menu.push(MenuItem::danger("Delete", delete));
    let (name, number) = (rule.name.clone(), index + 1);
    rsx! {
        div { class: "mrule", role: "listitem",
            span { class: "mpos", "{number}" }
            div { class: "mrb",
                div { class: "p trunc", "{name}" }
                div { class: "c", "{said}" }
            }
            if can_write {
                div { class: "rha mra",
                    span { class: "mmv",
                        Step { icon: Icon::Up, label: "Move {name} up", is_off: is_first, onclick: up }
                        Step { icon: Icon::Down, label: "Move {name} down", is_off: is_last, onclick: down }
                    }
                    IconButton { icon: Icon::Edit, label: "Edit {name}", onclick: move |_| onedit.call(rule.clone()) }
                    MoreMenu { label: "More for {name}", items: menu }
                }
            }
        }
    }
}
