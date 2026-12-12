use std::cell::{Cell, RefCell};

use crate::assistant_script::{Chat, earlier};
use crate::observe::seed_notices;
use crate::seed::{empty, seed};
use crate::seed_bank::{failing, plain};
use crate::seed_large::large;
use crate::state::State;
use fgbudget_webui_model::{ApiKey, BudgetRef, Locale, McpGrant, Notice};

/// One budget of the pretend server.
pub(super) struct Book {
    pub budget: BudgetRef,
    pub state: State,
    /// How its money and dates read, as `GET /locale` answers.
    pub locale: Locale,
}

/// A whole pretend server in memory, so the UI runs with none. It starts signed in, on an
/// invented household's budget, and every change lasts until the page reloads.
pub struct FixtureBackend {
    pub(super) config: RefCell<Option<fgbudget_webui_model::ServerConfigData>>,
    pub(super) server_version: &'static str,
    pub(super) is_signed_in: Cell<bool>,
    /// When set, `session()` and every signed-in call fail with `Unavailable`.
    pub(super) unavailable: Option<&'static str>,
    /// When set, budget data reads fail with `Unavailable` while the session stays active.
    pub(super) data_error: Option<&'static str>,
    pub(super) can_write: bool,
    /// False for a server with bank sync, the worker, the model, proposals,
    /// recurring items, received mail and reference data all off.
    pub(super) has_features: bool,
    /// True when the one signed in is the person the household is shared with, not its owner.
    pub(super) is_member: bool,
    /// True when server-wide feeds (logs, activity) should appear empty too.
    pub(super) is_empty_server: bool,
    pub(super) books: RefCell<Vec<Book>>,
    /// The open budget's place in `books`.
    pub(super) open: Cell<usize>,
    /// The feed belongs to the server, not to one budget.
    pub(super) notices: RefCell<Vec<Notice>>,
    pub(super) keys: RefCell<Vec<ApiKey>>,
    pub(super) grants: RefCell<Vec<McpGrant>>,
    /// The assistant's conversations, each about one budget.
    pub(super) chats: RefCell<Vec<Chat>>,
}

pub(super) fn book(id: &str, name: &str, state: State) -> Book {
    Book {
        budget: BudgetRef {
            id: id.into(),
            name: name.into(),
            // Whoever opens a budget here owns it, until `member` says otherwise.
            can_manage: true,
        },
        state,
        locale: Locale::default(),
    }
}

impl Default for FixtureBackend {
    fn default() -> Self {
        Self::with(vec![
            book("budget-home", "Home", seed()),
            book("budget-cabin", "Cabin", empty()),
        ])
    }
}

impl FixtureBackend {
    pub fn with_server_version(mut self, version: &'static str) -> Self {
        self.server_version = version;
        self
    }

    fn with(books: Vec<Book>) -> Self {
        Self {
            config: RefCell::new(None),
            server_version: "0.0.0",
            is_signed_in: Cell::new(true),
            unavailable: None,
            data_error: None,
            can_write: true,
            has_features: true,
            is_member: false,
            is_empty_server: false,
            books: RefCell::new(books),
            open: Cell::new(0),
            notices: RefCell::new(seed_notices()),
            keys: RefCell::new(crate::seed::api_keys(crate::seed::clock().now)),
            grants: RefCell::new(vec![McpGrant {
                id: "grant-desktop".into(),
                client_id: "budget-desktop".into(),
                budget_writes: false,
                may_write: false,
                created_at: crate::seed::clock().now - 86_400,
                expires_at: crate::seed::clock().now + 6 * 86_400,
            }]),
            chats: RefCell::new(vec![earlier("budget-home")]),
        }
    }

    pub fn with_payment_review() -> Self {
        let mut state = seed();
        crate::seed_transfer::payment_review(&mut state);
        Self::with(vec![book("budget-home", "Home", state)])
    }

    /// Someone signed in for the first time: no budget to open yet.
    pub fn without_budget() -> Self {
        Self::with(Vec::new())
    }

    /// A read-only sign-in with no shared budget yet.
    pub fn without_budget_read_only() -> Self {
        Self {
            can_write: false,
            ..Self::without_budget()
        }
    }

    /// The household whose bank bridge has spent its daily request allowance.
    pub fn bridge_spent() -> Self {
        let mut state = seed();
        state.is_bridge_spent = true;
        Self::with(vec![
            book("budget-home", "Home", state),
            book("budget-cabin", "Cabin", empty()),
        ])
    }

    /// Signed out, so previews and screenshots can open the sign-in screen directly.
    pub fn signed_out() -> Self {
        Self {
            is_signed_in: Cell::new(false),
            ..Self::default()
        }
    }

    /// Server unreachable on session check, showing the connection error gate.
    pub fn unreachable() -> Self {
        Self {
            unavailable: Some("The server did not answer. Try again in a moment."),
            ..Self::default()
        }
    }

    /// Signed in, while budget data reads fail, showing page-level error states.
    pub fn data_error() -> Self {
        Self {
            data_error: Some("The budget database could not be read. Try again in a moment."),
            ..Self::default()
        }
    }

    /// One budget with no accounts, expense categories, transactions or server feeds yet.
    pub fn empty() -> Self {
        Self {
            is_empty_server: true,
            notices: RefCell::new(Vec::new()),
            keys: RefCell::new(Vec::new()),
            grants: RefCell::new(Vec::new()),
            chats: RefCell::new(Vec::new()),
            ..Self::with(vec![book("budget-home", "Home", empty())])
        }
    }

    /// The household on a server with every optional feature off: nothing is fed by a bank.
    pub fn without_features() -> Self {
        Self {
            has_features: false,
            ..Self::with(vec![book("budget-home", "Home", plain())])
        }
    }

    /// The household whose first bank stopped answering hours ago, nearly out of requests.
    pub fn failing() -> Self {
        Self::with(vec![
            book("budget-home", "Home", failing()),
            book("budget-cabin", "Cabin", empty()),
        ])
    }

    /// The household with 200 more categories, 120 more rules, 5,000 more transactions, 60 more
    /// recurring items, 40 more suggestions, 300 more messages, 60 more mail rules and 70 more
    /// reference documents, some with names and amounts longer than a row.
    pub fn large() -> Self {
        Self::with(vec![book("budget-home", "Home", large())])
    }

    /// The household whose Actual client set its own Format: `1.234,50`, `16.11.2026`, the
    /// week from Monday. The cabin keeps the server's.
    pub fn abroad() -> Self {
        let mut home = book("budget-home", "Home", seed());
        home.locale = Locale {
            number_format: "dot-comma".into(),
            date_format: "dd.MM.yyyy".into(),
            first_day_of_week: 1,
            ..Locale::default()
        };
        Self::with(vec![home, book("budget-cabin", "Cabin", empty())])
    }

    /// The household seen through a sign-in that may only read.
    pub fn read_only() -> Self {
        Self {
            can_write: false,
            ..Self::default()
        }
    }

    /// The household seen by the person it is shared with, who may write; its banks are the
    /// owner's to manage.
    pub fn member() -> Self {
        let backend = Self {
            is_member: true,
            ..Self::default()
        };
        for book in backend.books.borrow_mut().iter_mut() {
            book.budget.can_manage = false;
        }
        backend
    }
}
