use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::EmptyState;
use fgbudget_webui_model::Month;
use fgbudget_webui_sitemap::path;
use fgbudget_webui_view_accounts::AccountsPage;
use fgbudget_webui_view_activity::ActivityPage;
use fgbudget_webui_view_budget::BudgetPage;
use fgbudget_webui_view_categories::CategoriesPage;
use fgbudget_webui_view_category::CategoryPage;
use fgbudget_webui_view_category_group::CategoryGroupPage;
use fgbudget_webui_view_inbox::InboxPage;
use fgbudget_webui_view_logs::LogsPage;
use fgbudget_webui_view_mail::{MailMessagePage, MailPage, MailRulesPage};
use fgbudget_webui_view_more::MorePage;
use fgbudget_webui_view_notifications::NotificationsPage;
use fgbudget_webui_view_payees::PayeesPage;
use fgbudget_webui_view_recurring::{RecurringItemPage, RecurringPage};
use fgbudget_webui_view_reference::{ReferenceDocumentPage, ReferenceJobPage, ReferencePage};
use fgbudget_webui_view_reports::ReportsPage;
use fgbudget_webui_view_rules::RulesPage;
use fgbudget_webui_view_settings::SettingsPage;
use fgbudget_webui_view_transactions::TransactionsPage;

#[component]
pub(crate) fn Budget() -> Element {
    rsx! {
        BudgetPage {}
    }
}

/// Every transaction, or what the address narrows them to: one category, or the rows that
/// need one (`needs=category`) in the months `from` through `to`. Keyed by all of it, so a
/// link to another starts over.
#[component]
pub(crate) fn Transactions(category: String, needs: String, from: String, to: String) -> Element {
    let period: Option<(Month, Month)> = from.parse().ok().zip(to.parse().ok());
    rsx! {
        for key in [format!("{category} {needs} {from} {to}")] {
            TransactionsPage {
                key: "{key}",
                category_id: (!category.is_empty()).then(|| category.clone()),
                needs_category: needs == path::NEEDS_CATEGORY,
                period,
            }
        }
    }
}

/// The inbox, opened on the proposals when the address says `show=proposals`.
#[component]
pub(crate) fn Inbox(show: String) -> Element {
    rsx! {
        InboxPage { show_proposals: show == "proposals" }
    }
}

#[component]
pub(crate) fn Accounts() -> Element {
    rsx! {
        AccountsPage {}
    }
}

/// One account's transactions. Keyed by the account, so going from one to another starts over.
#[component]
pub(crate) fn Account(id: String) -> Element {
    rsx! {
        for id in [id] {
            TransactionsPage { key: "{id}", account_id: id.clone() }
        }
    }
}

#[component]
pub(crate) fn Recurring() -> Element {
    rsx! {
        RecurringPage {}
    }
}

#[component]
pub(crate) fn Assistant() -> Element {
    rsx! {
        BudgetPage {}
    }
}

#[component]
pub(crate) fn Mail() -> Element {
    rsx! {
        MailPage {}
    }
}

#[component]
pub(crate) fn MailRules() -> Element {
    rsx! {
        MailRulesPage {}
    }
}

/// One received message. Keyed by it, so going from one to another starts over.
#[component]
pub(crate) fn MailMessage(id: String) -> Element {
    rsx! {
        for id in [id] {
            MailMessagePage { key: "{id}", id: id.clone() }
        }
    }
}

#[component]
pub(crate) fn Reference() -> Element {
    rsx! {
        ReferencePage {}
    }
}

/// One reference document. Keyed by it, so going from one to another starts over.
#[component]
pub(crate) fn ReferenceDocument(id: String) -> Element {
    rsx! {
        for id in [id] {
            ReferenceDocumentPage { key: "{id}", id: id.clone() }
        }
    }
}

/// One reference job, keyed by it.
#[component]
pub(crate) fn ReferenceJob(id: String) -> Element {
    rsx! {
        for id in [id] {
            ReferenceJobPage { key: "{id}", id: id.clone() }
        }
    }
}

/// One recurring item. Keyed by it, so going from one to another starts over.
#[component]
pub(crate) fn RecurringItem(id: String) -> Element {
    rsx! {
        for id in [id] {
            RecurringItemPage { key: "{id}", id: id.clone() }
        }
    }
}

#[component]
pub(crate) fn Categories() -> Element {
    rsx! {
        CategoriesPage {}
    }
}

/// One category. Keyed by it, so going from one to another starts over.
#[component]
pub(crate) fn Category(id: String) -> Element {
    rsx! {
        for id in [id] {
            CategoryPage { key: "{id}", id: id.clone() }
        }
    }
}

/// One category group. Keyed by it, so going from one to another starts over.
#[component]
pub(crate) fn CategoryGroup(id: String) -> Element {
    rsx! {
        for id in [id] {
            CategoryGroupPage { key: "{id}", id: id.clone() }
        }
    }
}

#[component]
pub(crate) fn Reports() -> Element {
    rsx! {
        ReportsPage {}
    }
}

#[component]
pub(crate) fn Rules() -> Element {
    rsx! {
        RulesPage {}
    }
}

#[component]
pub(crate) fn Payees() -> Element {
    rsx! {
        PayeesPage {}
    }
}

#[component]
pub(crate) fn Notifications() -> Element {
    rsx! {
        NotificationsPage {}
    }
}

#[component]
pub(crate) fn Logs() -> Element {
    rsx! {
        LogsPage {}
    }
}

#[component]
pub(crate) fn Activity() -> Element {
    rsx! {
        ActivityPage {}
    }
}

#[component]
pub(crate) fn Settings(section: String) -> Element {
    rsx! {
        SettingsPage { section }
    }
}

#[component]
pub(crate) fn More() -> Element {
    rsx! {
        MorePage {}
    }
}

#[component]
pub(crate) fn NotFound(segments: Vec<String>) -> Element {
    rsx! {
        EmptyState { icon: Icon::Search, title: "No such page", text: "/{segments.join(\"/\")} is not part of fgbudget.",
            Link { class: "btn", to: path::BUDGET, "Go to the budget" }
        }
    }
}
