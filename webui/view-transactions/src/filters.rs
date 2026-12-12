use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Chip, Options, Picker, Picks, Select, TextInput, Toolbar, picks_after,
};
use fgbudget_webui_component_transactions::{SelectToggle, use_selection};
use fgbudget_webui_hook_resource::use_debounced;
use fgbudget_webui_model::{Date, Month, TransactionQuery};

/// What the filter row holds, as typed and chosen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Filters {
    pub search: String,
    pub account_id: String,
    pub category_id: String,
    pub uncategorized: bool,
    pub uncleared: bool,
    /// The months the address narrows the list to, both included.
    pub period: Option<(Month, Month)>,
}

/// How a period reads on its chip: one month, or the first and the last.
pub(crate) fn period_words(from: Month, to: Month) -> String {
    if from == to {
        from.title()
    } else {
        format!("{} to {}", from.title(), to.title())
    }
}

impl Filters {
    /// The query to send. A page about one account pins the account whatever the row says.
    pub fn query(&self, pinned_account: Option<&str>) -> TransactionQuery {
        let chosen = |id: &str| (!id.is_empty()).then(|| id.to_owned());
        TransactionQuery {
            account_id: pinned_account
                .map(str::to_owned)
                .or_else(|| chosen(&self.account_id)),
            // "Needs a category" and a category cannot both hold; the narrower one wins.
            category_id: if self.uncategorized {
                None
            } else {
                chosen(&self.category_id)
            },
            category_group_id: None,
            payee_id: None,
            search: self.search.trim().to_owned(),
            uncategorized: self.uncategorized,
            uncleared: self.uncleared,
            from: self.period.map(|(from, _)| Date::first_of(from)),
            to: self.period.map(|(_, to)| Date::last_of(to)),
            ..Default::default()
        }
    }

    pub fn is_active(&self) -> bool {
        *self != Self::default()
    }
}

/// Changes one filter. The list then starts again from its first page, as for any new query.
fn narrow(mut filters: Signal<Filters>, change: impl FnOnce(&mut Filters)) {
    change(&mut filters.write());
}

/// Search and the narrowing chips. The account chip is left out on a page about one account.
/// `typed` is the search box as typed, ahead of `filters` until the typing pauses.
#[component]
pub(crate) fn FilterRow(
    filters: Signal<Filters>,
    typed: Signal<String>,
    accounts: Options,
    categories: Picks,
    is_pinned: bool,
) -> Element {
    let selection = use_selection();
    let settle = use_callback(move |text: String| narrow(filters, |held| held.search = text));
    let oninput = use_debounced(typed, settle);
    let current = filters();
    let with_all = |all: &str, list: &Options| -> Options {
        std::iter::once((String::new(), all.to_owned()))
            .chain(list.iter().cloned())
            .collect()
    };
    rsx! {
        Toolbar {
            search: rsx! {
                TextInput {
                    id: "tx-search",
                    kind: "search",
                    value: typed(),
                    placeholder: "Search",
                    icon: Icon::Search,
                    label: "Search transactions",
                    oninput,
                }
            },
            actions: rsx! {
                SelectToggle { selection }
            },
            if !is_pinned {
                span { class: if current.account_id.is_empty() { "chip" } else { "chip on" },
                    Select {
                        id: "tx-filter-account",
                        label: "Account",
                        options: with_all("All accounts", &accounts),
                        value: current.account_id.clone(),
                        is_bare: true,
                        onchange: move |id| narrow(filters, |held| held.account_id = id),
                    }
                }
            }
            span { class: if current.category_id.is_empty() { "chip" } else { "chip on" },
                Picker {
                    id: "tx-filter-category",
                    label: "Category",
                    recent_name: "category",
                    options: picks_after("", "Any category", &categories),
                    value: current.category_id.clone(),
                    is_bare: true,
                    onchange: move |id| narrow(filters, |held| held.category_id = id),
                }
            }
            Chip { is_on: current.uncategorized, onclick: move |_| narrow(filters, |held| held.uncategorized = !held.uncategorized),
                "Needs a category"
            }
            if let Some((from, to)) = current.period {
                Chip { is_on: true, onclick: move |_| narrow(filters, |held| held.period = None),
                    "{period_words(from, to)}"
                }
            }
            Chip { is_on: current.uncleared, onclick: move |_| narrow(filters, |held| held.uncleared = !held.uncleared),
                "Uncleared"
            }
        }
    }
}
