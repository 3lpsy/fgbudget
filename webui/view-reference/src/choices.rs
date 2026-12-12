use fgbudget_webui_component_kit::Options;
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::category_choices;

/// The categories a rule can give and the accounts a job can look at, with every name for
/// the rows that show an id.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Choices {
    pub categories: Options,
    /// Open accounts only.
    pub accounts: Options,
    names: Vec<(String, String)>,
}

impl Choices {
    /// The name of a category or account, or the id when it is gone.
    pub fn name_of(&self, id: &str) -> String {
        let found = self.names.iter().find(|(held, _)| held == id);
        found.map_or_else(|| id.to_owned(), |(_, name)| name.clone())
    }

    /// The categories with a first choice that names none.
    pub fn category_options(&self) -> Options {
        let first = std::iter::once((String::new(), "Pick a category".to_owned()));
        first.chain(self.categories.iter().cloned()).collect()
    }

    pub fn account_options(&self) -> Options {
        let first = std::iter::once((String::new(), "Every account".to_owned()));
        first.chain(self.accounts.iter().cloned()).collect()
    }
}

/// Loads the choices once; each list is empty until it lands.
pub(crate) fn use_choices() -> Choices {
    let accounts = use_backend_resource(|backend| async move { backend.accounts().await });
    let groups = use_backend_resource(|backend| async move { backend.category_groups().await });
    let mut choices = Choices::default();
    if let ResourceState::Ready(accounts) = accounts.state() {
        for account in accounts {
            choices
                .names
                .push((account.id.clone(), account.name.clone()));
            if !account.closed && account.on_budget {
                choices.accounts.push((account.id, account.name));
            }
        }
    }
    if let ResourceState::Ready(groups) = groups.state() {
        let every = groups.iter().flat_map(|group| group.categories.iter());
        let named = every.map(|category| (category.id.clone(), category.name.clone()));
        choices.names.extend(named);
        let shown = category_choices(&groups, Some(false));
        choices.categories = shown.into_iter().map(|(_, id, name)| (id, name)).collect();
    }
    choices
}
