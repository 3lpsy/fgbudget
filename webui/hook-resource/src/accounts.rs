use std::rc::Rc;

use dioxus::prelude::*;
use fgbudget_webui_model::Account;

use crate::{BackendResource, ResourceState, use_backend_resource};

/// The shell, register and Inbox use the same account list and refresh it once per write.
#[derive(Clone, Copy, PartialEq)]
pub struct AccountDirectory {
    pub resource: BackendResource<Vec<Account>>,
    loaded: Memo<Rc<Vec<Account>>>,
}

impl AccountDirectory {
    pub fn loaded(self) -> Rc<Vec<Account>> {
        (self.loaded)()
    }
}

pub fn use_account_directory() -> AccountDirectory {
    use_context()
}

pub fn use_account_directory_provider() {
    let resource = use_backend_resource(|backend| async move { backend.accounts().await });
    let loaded = use_memo(move || match resource.state() {
        ResourceState::Ready(accounts) => Rc::new(accounts),
        _ => Rc::default(),
    });
    use_context_provider(|| AccountDirectory { resource, loaded });
}
