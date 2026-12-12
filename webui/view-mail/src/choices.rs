use fgbudget_webui_component_kit::{Options, PickOption, Picks, picks, picks_after};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::category_choices;

/// The payees, categories and accounts a message or a rule can name, with their names for
/// the sentences that show them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Choices {
    pub payees: Picks,
    pub categories: Picks,
    /// Open accounts only: nothing new goes into a closed one.
    pub accounts: Options,
    /// Every id the budget names, closed and hidden ones too.
    names: Vec<(String, String)>,
}

impl Choices {
    /// The name of a payee, category or account, or the id when it is gone.
    pub fn name_of(&self, id: &str) -> String {
        let found = self.names.iter().find(|(held, _)| held == id);
        found.map_or_else(|| id.to_owned(), |(_, name)| name.clone())
    }

    /// The payees with a first choice of none.
    pub fn payee_picks(&self) -> Picks {
        picks_after("", "No payee", &self.payees)
    }

    pub fn category_picks(&self) -> Picks {
        picks_after("", "No category", &self.categories)
    }

    /// The accounts with a first choice of none, said as `none`.
    pub fn account_options(&self, none: &str) -> Options {
        let first = std::iter::once((String::new(), none.to_owned()));
        first.chain(self.accounts.iter().cloned()).collect()
    }
}

/// Loads the choices once; each list is empty until it lands.
pub(crate) fn use_choices() -> Choices {
    let payees = use_backend_resource(|backend| async move { backend.payees().await });
    let accounts = use_backend_resource(|backend| async move { backend.accounts().await });
    let groups = use_backend_resource(|backend| async move { backend.category_groups().await });
    let mut choices = Choices::default();
    if let ResourceState::Ready(payees) = payees.state() {
        for payee in payees {
            choices.names.push((payee.id.clone(), payee.name.clone()));
            choices
                .payees
                .push(PickOption::new(payee.id, payee.name, ""));
        }
    }
    if let ResourceState::Ready(accounts) = accounts.state() {
        for account in accounts {
            choices
                .names
                .push((account.id.clone(), account.name.clone()));
            if !account.closed {
                choices.accounts.push((account.id, account.name));
            }
        }
    }
    if let ResourceState::Ready(groups) = groups.state() {
        let every = groups.iter().flat_map(|group| group.categories.iter());
        let named = every.map(|category| (category.id.clone(), category.name.clone()));
        choices.names.extend(named);
        choices.categories = picks(category_choices(&groups, None));
    }
    choices
}
