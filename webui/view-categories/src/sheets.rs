use dioxus::prelude::*;
use fgbudget_webui_component_categories::{
    CategoryEditSheet, GroupEditSheet, NewCategorySheet, NewGroupSheet,
};
use fgbudget_webui_model::{CategoryGroup, CategoryUsage};

use crate::open::Open;

/// The sheet over the list, drawn from what is loaded now so it never shows a stale row.
#[component]
pub(crate) fn Sheets(
    open: Signal<Option<Open>>,
    groups: Vec<CategoryGroup>,
    usage: Option<CategoryUsage>,
) -> Element {
    let mut open = open;
    let close = use_callback(move |()| open.set(None));
    let opened = open();
    let category = match &opened {
        Some(Open::Category(id)) => {
            let mut every = groups.iter().flat_map(|group| &group.categories);
            every.find(|one| one.id == *id).cloned()
        }
        _ => None,
    };
    let group = match &opened {
        Some(Open::Group(id)) => groups.iter().find(|one| one.id == *id).cloned(),
        _ => None,
    };
    let used = category
        .as_ref()
        .and_then(|category| usage.as_ref()?.of(&category.id).cloned());
    match opened {
        Some(Open::NewCategory(group_id)) => rsx! {
            NewCategorySheet { groups, group_id, onclose: close }
        },
        Some(Open::NewGroup) => rsx! {
            NewGroupSheet { onclose: close }
        },
        _ => rsx! {
            if let Some(category) = category {
                CategoryEditSheet { category, groups: groups.clone(), used, onclose: close, ondeleted: close }
            }
            if let Some(group) = group {
                GroupEditSheet { group, groups, usage, onclose: close }
            }
        },
    }
}
