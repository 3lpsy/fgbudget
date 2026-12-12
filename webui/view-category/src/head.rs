use dioxus::prelude::*;
use fgbudget_webui_component_categories::{DECLARED, counted};
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    AmountInput, Button, ButtonKind, Field, FormProblem, IconButton, Sheet,
};
use fgbudget_webui_model::{
    BudgetMonth, Category, CategoryGroup, CategoryUse, Month, MonthCategoryPatch,
};
use fgbudget_webui_money::{figure, parse, plain};
use fgbudget_webui_provider_backend::{use_api, use_last_month, use_write};
use fgbudget_webui_sitemap::path;

/// What the month gives the category, typed and saved with Enter or the button.
#[component]
fn BudgetField(
    category_id: String,
    month: Month,
    budgeted: i64,
    onclose: EventHandler<()>,
) -> Element {
    let api = use_api();
    let write = use_write();
    let mut typed = use_signal(|| plain(budgeted));
    let mut problem = use_signal(String::new);
    let close = use_callback(move |()| onclose.call(()));
    let save = use_callback(move |()| match parse(&typed.peek()) {
        Ok(amount) if amount >= 0 => {
            if amount == budgeted {
                onclose.call(());
                return;
            }
            let (backend, id) = (api.backend(), category_id.clone());
            let patch = MonthCategoryPatch {
                budgeted: Some(amount),
                carryover: None,
            };
            write.submit(
                async move { backend.update_month_category(month, &id, patch).await },
                |_| "Budgeted amount saved".to_owned(),
                close,
            );
        }
        Ok(_) => problem.set("Budget zero or more".to_owned()),
        Err(error) => problem.set(error.message().to_owned()),
    });
    rsx! {
        div { class: "catb",
            Field { label: "Budgeted in {month.title()}", for_id: "category-budgeted", message: problem(),
                AmountInput {
                    id: "category-budgeted",
                    value: typed(),
                    label: "Budgeted in {month.title()}",
                    is_invalid: !problem().is_empty(),
                    oninput: move |text| {
                        problem.set(String::new());
                        write.clear();
                        typed.set(text);
                    },
                    oncommit: move |()| save.call(()),
                }
            }
            Button { kind: ButtonKind::Quiet, is_busy: write.is_busy(), onclick: move |_| save.call(()), "Save amount" }
        }
        FormProblem { text: write.problem() }
    }
}

/// The page's top: which category this is, the month shown and its figures, the budgeted
/// amount and the savings goal of its group.
#[component]
pub(crate) fn Head(
    category: Category,
    group: CategoryGroup,
    month: Month,
    figures: Option<BudgetMonth>,
    used: Option<CategoryUse>,
    onedit: EventHandler<()>,
    ongoal: EventHandler<()>,
) -> Element {
    let api = use_api();
    let can_write = api.is_writer();
    let mut setting = use_signal(|| false);
    let last_month = use_last_month();
    let has_cents = figures.as_ref().is_some_and(|month| month.is_with_cents());
    let expense = figures
        .as_ref()
        .and_then(|month| month.category(&category.id));
    let received = figures.as_ref().and_then(|month| {
        let mut all = month.income.categories.iter();
        all.find(|one| one.id == category.id)
            .map(|one| one.received)
    });
    let goal = figures.as_ref().and_then(|month| month.goal.clone());
    let own_goal = goal.filter(|goal| goal.group_id == group.id);
    let is_declared = used.as_ref().is_some_and(|used| used.declared);
    let month_count = used.as_ref().map(|used| used.month_count);
    let kind = if group.is_income { "Income" } else { "Expense" };
    let money = |value: Option<i64>| {
        value
            .map(|value| figure(value, has_cents))
            .unwrap_or_default()
    };
    let balance = expense.map(|figures| figures.balance);
    let budgeted = expense.map(|figures| figures.budgeted);
    let spent = expense.map(|figures| -figures.spent);
    let is_over = balance.is_some_and(|balance| balance < 0);
    let (received, budget, spent, left) = (
        money(received),
        money(budgeted),
        money(spent),
        money(balance),
    );
    let saved = own_goal.as_ref().map(|goal| {
        let (saved, target) = (
            figure(goal.saved, has_cents),
            figure(goal.target, has_cents),
        );
        format!(
            "{} counts toward the savings goal: {saved} of {target} this month.",
            group.name
        )
    });
    let has_goal = saved.is_some();
    rsx! {
        section { class: "cat-overview", "aria-label": "{category.name}",
            div {
                div { class: "cat-location",
                    Link { class: "link", to: path::category_group(&group.id), "{group.name}" }
                    span { " · {kind}" }
                }
                h1 { class: "cattl",
                    "{category.name}"
                    if category.hidden {
                        span { class: "tag", "Hidden" }
                    }
                    if is_declared {
                        span { class: "tag acc", title: DECLARED, "Declared" }
                    }
                    if has_goal {
                        span { class: "tag acc", "Goal" }
                    }
                }
            }
            div { class: "catm",
                IconButton { icon: Icon::Left, label: "Previous month", onclick: move |_| api.set_month(month.previous()) }
                span { id: "category-month", "aria-live": "polite", "{month.title()}" }
                IconButton { icon: Icon::Right, label: "Next month", disabled: month >= last_month, onclick: move |_| api.set_month(month.next()) }
            }
            if can_write {
                nav { class: "cat-actions", "aria-label": "Category actions",
                    if budgeted.is_some() && !group.is_income {
                        button { class: "link", r#type: "button", onclick: move |_| setting.set(true), "Set amount" }
                    }
                    if !group.is_income {
                        button { class: "link", r#type: "button", onclick: move |_| ongoal.call(()), "Savings goal" }
                    }
                    button { class: "link", r#type: "button", onclick: move |_| onedit.call(()), "Edit category" }
                }
            }
            div { class: "trio",
                if group.is_income {
                    div {
                        span { "Received" }
                        span { id: "category-received", "{received}" }
                    }
                } else {
                    div {
                        span { "Budgeted" }
                        span { id: "category-budget", "{budget}" }
                    }
                    div {
                        span { "Spent" }
                        span { id: "category-spent", "{spent}" }
                    }
                    div { class: if is_over { "neg" },
                        span { "Balance" }
                        span { id: "category-balance", "{left}" }
                    }
                }
            }
        }
        if is_declared {
            p { class: "hint catn", "{DECLARED}" }
        }
        if let Some(count) = month_count {
            p { class: "hint catn", id: "category-used", "{counted(count)} in {month.title()}." }
        }
        if setting() && can_write {
            if let Some(budgeted) = budgeted {
                Sheet { title: "Set amount", onclose: move |()| setting.set(false),
                    BudgetField { key: "{month}-{category.id}", category_id: category.id.clone(), month, budgeted, onclose: move |()| setting.set(false) }
                }
            }
        }
        if let Some(saved) = saved {
            p { class: "hint catn", id: "category-goal", "{saved}" }
        }
    }
}
