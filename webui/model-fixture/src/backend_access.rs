//! The pretend server's gates: who is signed in, who may write or manage, and the open book.
use crate::backend::{FixtureBackend, book};
use crate::seed::empty;
use crate::state::{Outcome, State};
use fgbudget_webui_model::{BackendError, BudgetRef, Locale};

impl FixtureBackend {
    pub(super) fn ensure_signed_in(&self) -> Outcome {
        if let Some(message) = self.unavailable {
            return Err(BackendError::Unavailable(message.into()));
        }
        if self.is_signed_in.get() {
            Ok(())
        } else {
            Err(BackendError::Unauthenticated)
        }
    }

    pub(super) fn ensure_data_available(&self) -> Outcome {
        if let Some(message) = self.data_error {
            return Err(BackendError::Unavailable(message.into()));
        }
        Ok(())
    }

    pub(super) fn ensure_writer(&self) -> Outcome {
        if self.can_write {
            Ok(())
        } else {
            Err(BackendError::Forbidden)
        }
    }

    /// What a server answers an acting call of a feature it has switched off (409).
    pub(super) fn ensure_feature(&self) -> Outcome {
        if self.has_features {
            Ok(())
        } else {
            Err(BackendError::FeatureDisabled)
        }
    }

    /// What a server answers a bank change from someone who is neither owner nor admin (403).
    pub(super) fn ensure_manager(&self) -> Outcome {
        let books = self.books.borrow();
        match books.get(self.open.get()) {
            Some(book) if !book.budget.can_manage => Err(BackendError::Forbidden),
            _ => Ok(()),
        }
    }

    pub(super) fn add_book(&self, id: String, name: String) -> BudgetRef {
        let made = book(&id, &name, empty());
        let budget = made.budget.clone();
        self.books.borrow_mut().push(made);
        budget
    }

    pub(super) fn read<T>(&self, view: impl FnOnce(&State) -> Outcome<T>) -> Outcome<T> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        let books = self.books.borrow();
        let book = books.get(self.open.get()).ok_or_else(no_budget)?;
        view(&book.state)
    }

    /// How the open budget's money and dates read.
    pub(super) fn open_locale(&self) -> Outcome<Locale> {
        self.ensure_signed_in()?;
        let books = self.books.borrow();
        let book = books.get(self.open.get()).ok_or_else(no_budget)?;
        Ok(book.locale.clone())
    }

    pub(super) fn write<T>(&self, change: impl FnOnce(&mut State) -> Outcome<T>) -> Outcome<T> {
        self.ensure_signed_in()?;
        self.ensure_writer()?;
        let mut books = self.books.borrow_mut();
        let book = books.get_mut(self.open.get()).ok_or_else(no_budget)?;
        let before = book.state.category_snapshot();
        let result = change(&mut book.state)?;
        book.state.record_categories(before);
        Ok(result)
    }

    /// A write that belongs to an optional feature: refused while the feature is off.
    pub(super) fn act<T>(&self, change: impl FnOnce(&mut State) -> Outcome<T>) -> Outcome<T> {
        self.write(|state| {
            self.ensure_feature()?;
            change(state)
        })
    }

    /// A bank change: the owner's or an admin's, on a server with bank sync.
    pub(super) fn manage<T>(&self, change: impl FnOnce(&mut State) -> Outcome<T>) -> Outcome<T> {
        self.ensure_signed_in()?;
        self.ensure_manager()?;
        self.act(change)
    }

    /// A read that lets the pretend server's own work move on, whoever is looking.
    pub(super) fn look<T>(&self, view: impl FnOnce(&mut State) -> Outcome<T>) -> Outcome<T> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        let mut books = self.books.borrow_mut();
        let book = books.get_mut(self.open.get()).ok_or_else(no_budget)?;
        view(&mut book.state)
    }
}

/// What a server answers a data call from someone with no budget (409 `budget-required`).
fn no_budget() -> BackendError {
    BackendError::Conflict("Create a budget first".into())
}
