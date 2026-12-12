use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{
    DateInput, Options, Picker, Picks, Select, Tag, TextInput, Toggle, Tone, options, picks,
    picks_after,
};
use fgbudget_webui_model::{Account, BudgetMonth, CategoryGroup, category_choices};
use fgbudget_webui_money::{figure, is_fractional};

use crate::draft::{Draft, Flow};
use crate::suggest::{SuggestButton, SuggestLine, use_suggesting};

/// What the form chooses from, loaded once by the sheet.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Choices {
    pub expense_categories: Picks,
    pub income_categories: Picks,
    pub accounts: Options,
    pub payees: Vec<String>,
    /// What is left in the chosen category this month, in words: `$260 left`.
    pub left: Vec<(String, String, bool)>,
}

impl Choices {
    /// What the form chooses from, out of what the sheet loaded.
    pub fn of(
        groups: &[CategoryGroup],
        accounts: &[Account],
        payees: Vec<String>,
        month: Option<&BudgetMonth>,
    ) -> Self {
        let listed = |is_income: bool| picks(category_choices(groups, Some(is_income)));
        let left = month
            .into_iter()
            .flat_map(|month| &month.groups)
            .flat_map(|group| &group.categories)
            .map(|category| {
                let is_over = category.balance < 0;
                let text = if is_over {
                    format!(
                        "{} over",
                        figure(-category.balance, is_fractional(category.balance))
                    )
                } else {
                    format!(
                        "{} left",
                        figure(category.balance, is_fractional(category.balance))
                    )
                };
                (category.id.clone(), text, is_over)
            })
            .collect();
        Self {
            expense_categories: listed(false),
            income_categories: listed(true),
            accounts: options(
                accounts
                    .iter()
                    .filter(|account| !account.closed)
                    .map(|account| (account.id.clone(), account.name.clone())),
            ),
            payees,
            left,
        }
    }

    pub fn categories(&self, flow: Flow) -> Picks {
        let own = if flow == Flow::Income {
            &self.income_categories
        } else {
            &self.expense_categories
        };
        picks_after("", "No category", own)
    }
}

/// The rows between the amount and the pad: who, what for, which account, when.
#[component]
pub(crate) fn FormRows(
    draft: Signal<Draft>,
    choices: Choices,
    default_account: String,
    is_payment: bool,
) -> Element {
    let mut draft = draft;
    let current = draft();
    let is_transfer = current.flow == Flow::Transfer;
    let account = if !is_payment && current.account_id.is_empty() {
        default_account
    } else {
        current.account_id.clone()
    };
    let funding = if is_payment {
        std::iter::once((String::new(), "Choose an account".to_owned()))
            .chain(
                choices
                    .accounts
                    .iter()
                    .filter(|(id, _)| *id != current.to_account_id)
                    .cloned(),
            )
            .collect()
    } else {
        choices.accounts.clone()
    };
    let credit_name = choices
        .accounts
        .iter()
        .find(|(id, _)| *id == current.to_account_id)
        .map(|(_, name)| name.clone())
        .unwrap_or_default();
    let left = choices
        .left
        .iter()
        .find(|(id, ..)| *id == current.category_id)
        .cloned();
    let categories = choices.categories(current.flow);
    let known: Vec<String> = categories.iter().map(|pick| pick.value.clone()).collect();
    let is_suggested = use_suggesting().is_filled(&current.category_id);
    rsx! {
        if !is_transfer {
            div { class: "fld",
                label { r#for: "tx-payee", "Payee" }
                TextInput {
                    id: "tx-payee",
                    value: current.payee.clone(),
                    placeholder: "Who",
                    is_bare: true,
                    list: "tx-payees",
                    oninput: move |payee| draft.write().payee = payee,
                }
                datalist { id: "tx-payees",
                    for payee in choices.payees.iter() {
                        option { key: "{payee}", value: "{payee}" }
                    }
                }
            }
        }
        if !is_transfer && !current.is_split() {
            div { class: if is_suggested { "fld sugfld on" } else { "fld sugfld" },
                label { r#for: "tx-category", "Category" }
                Picker {
                    id: "tx-category",
                    label: "Category",
                    options: categories,
                    value: current.category_id.clone(),
                    recent_name: "category",
                    is_bare: true,
                    onchange: move |category_id| draft.write().category_id = category_id,
                }
                if let Some((_, text, is_over)) = left {
                    Tag { tone: if is_over { Tone::Negative } else { Tone::Accent }, "{text}" }
                } else {
                    Glyph { icon: Icon::Down, size: IconSize::Small }
                }
                SuggestButton { draft, default_account: account.clone(), known: known.clone() }
            }
            SuggestLine { draft, known }
        }
        div { class: "fld",
            // The half a transfer arrives on is edited from its own account: the "To" side.
            label { r#for: "tx-account",
                if !is_transfer { "Account" } else if current.is_receiving { "To" } else { "From" }
            }
            Select {
                id: "tx-account",
                label: "Account",
                options: funding,
                value: account,
                is_bare: true,
                onchange: move |account_id| draft.write().account_id = account_id,
            }
            Glyph { icon: Icon::Down, size: IconSize::Small }
        }
        if is_transfer {
            div { class: "fld",
                label { r#for: "tx-to-account", if current.is_receiving { "From" } else { "To" } }
                if is_payment {
                    output { id: "tx-to-account", "{credit_name}" }
                } else {
                Select {
                    id: "tx-to-account",
                    label: "To account",
                    options: std::iter::once((String::new(), "Choose".to_owned())).chain(choices.accounts.iter().cloned()).collect::<Options>(),
                    value: current.to_account_id.clone(),
                    is_bare: true,
                    onchange: move |account_id| draft.write().to_account_id = account_id,
                }
                Glyph { icon: Icon::Down, size: IconSize::Small }
                }
            }
        }
        div { class: "fld",
            label { r#for: "tx-date", "Date" }
            DateInput {
                id: "tx-date",
                value: current.date.clone(),
                is_bare: true,
                oninput: move |date| draft.write().date = date,
            }
        }
        div { class: "fld",
            label { r#for: "tx-notes", "Notes" }
            TextInput {
                id: "tx-notes",
                value: current.notes.clone(),
                placeholder: "Optional",
                is_bare: true,
                oninput: move |notes| draft.write().notes = notes,
            }
        }
        if !is_payment {
        div { class: "fld",
            span { class: "lab", id: "tx-cleared-label", "Cleared" }
            span { class: "dim", if current.cleared { "The bank has it" } else { "Not at the bank yet" } }
            Toggle { label: "Cleared", is_on: current.cleared, onchange: move |cleared| draft.write().cleared = cleared }
        }
        }
    }
}
