use dioxus::prelude::*;

/// The row over a list: search, then filters, then the page's actions at the right. On a
/// narrow screen the search and the actions keep the first row and the filters take the
/// second. `is_stacked` is for actions too wide to sit beside the search there: they share
/// the second row with the filters.
#[component]
pub fn Toolbar(
    search: Option<Element>,
    actions: Option<Element>,
    #[props(default)] is_stacked: bool,
    #[props(default = "Filters".to_owned(), into)] label: String,
    children: Element,
) -> Element {
    let class = match (search.is_some(), is_stacked) {
        (true, true) => "tb wa",
        (true, false) => "tb",
        (false, _) => "tb nos",
    };
    rsx! {
        div { class,
            if let Some(search) = search {
                div { class: "tb-s", role: "search", {search} }
            }
            div { class: "filters tb-f", role: "group", "aria-label": "{label}", {children} }
            if let Some(actions) = actions {
                div { class: "tb-a", {actions} }
            }
        }
    }
}
