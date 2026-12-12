//! Who is signed in, and the budgets they may open.
use async_trait::async_trait;

use crate::backend::FixtureBackend;
use crate::seed::clock;
use crate::state::{Outcome, clean_name};
use fgbudget_webui_model::{
    BackendError, BudgetApi, BudgetInput, BudgetRef, Clock, ServerRole, Session, SessionApi,
    SignIn, User,
};

#[async_trait(?Send)]
impl SessionApi for FixtureBackend {
    fn clock(&self) -> Clock {
        clock()
    }

    async fn session(&self) -> Outcome<Session> {
        self.ensure_signed_in()?;
        let books = self.books.borrow();
        let (id, name, role) = if self.is_member {
            ("user-alex", "Alex", ServerRole::Basic)
        } else {
            ("user-sam", "Sam", ServerRole::Admin)
        };
        Ok(Session {
            user: User {
                id: id.into(),
                display_name: name.into(),
            },
            budget: books.get(self.open.get()).map(|book| book.budget.clone()),
            role,
            can_write: self.can_write,
            can_manage_api_keys: self.can_write,
            budgets: Vec::new(),
        })
    }

    /// The provider is the page itself: loading it again starts a signed-in fixture.
    async fn start_sign_in(&self) -> Outcome<SignIn> {
        Ok(SignIn {
            authorization_url: "/".into(),
        })
    }

    async fn sign_out(&self) -> Outcome {
        self.is_signed_in.set(false);
        Ok(())
    }
}

#[async_trait(?Send)]
impl BudgetApi for FixtureBackend {
    async fn budgets(&self) -> Outcome<Vec<BudgetRef>> {
        self.ensure_signed_in()?;
        let books = self.books.borrow();
        Ok(books.iter().map(|book| book.budget.clone()).collect())
    }

    async fn create_budget(&self, input: BudgetInput) -> Outcome<BudgetRef> {
        self.ensure_signed_in()?;
        self.ensure_writer()?;
        let name = clean_name(&input.name)?;
        let count = {
            let books = self.books.borrow();
            if books.iter().any(|book| book.budget.name == name) {
                return Err(BackendError::Conflict(
                    "A budget has that name already".into(),
                ));
            }
            books.len()
        };
        Ok(self.add_book(format!("budget-{}", count + 1), name))
    }

    fn open_budget(&self, id: &str) {
        let books = self.books.borrow();
        if let Some(index) = books.iter().position(|book| book.budget.id == id) {
            self.open.set(index);
        }
    }
}
