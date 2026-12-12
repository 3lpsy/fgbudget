use crate::paths;

/// The optional destinations a server offers: each is listed only while its feature is on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Offered {
    pub recurring: bool,
    pub mail: bool,
    pub reference: bool,
    pub assistant: bool,
}

/// A destination the navigation names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Budget,
    Transactions,
    Inbox,
    Accounts,
    Recurring,
    Mail,
    Reference,
    Assistant,
    Categories,
    Reports,
    Rules,
    Payees,
    Notifications,
    Logs,
    Settings,
    More,
}

impl Place {
    /// The phone's bottom bar, in order. Everything else is behind More.
    pub const TABS: [Self; 5] = [
        Self::Budget,
        Self::Transactions,
        Self::Inbox,
        Self::Accounts,
        Self::More,
    ];
    /// The desktop sidebar, in order.
    pub const SIDEBAR: [Self; 13] = [
        Self::Budget,
        Self::Transactions,
        Self::Inbox,
        Self::Recurring,
        Self::Reports,
        Self::Categories,
        Self::Payees,
        Self::Rules,
        Self::Mail,
        Self::Reference,
        Self::Notifications,
        Self::Accounts,
        Self::Settings,
    ];
    /// What the More page lists.
    pub const MORE: [Self; 9] = [
        Self::Recurring,
        Self::Mail,
        Self::Reference,
        Self::Reports,
        Self::Categories,
        Self::Payees,
        Self::Rules,
        Self::Notifications,
        Self::Settings,
    ];
    /// What only a server admin is offered, after everything else.
    pub const ADMIN: [Self; 1] = [Self::Logs];

    pub fn label(self) -> &'static str {
        match self {
            Self::Budget => "Budget",
            Self::Transactions => "Transactions",
            Self::Inbox => "Inbox",
            Self::Accounts => "Accounts",
            Self::Recurring => "Recurring",
            Self::Mail => "Received Mail",
            Self::Reference => "Reference Data",
            Self::Assistant => "Assistant",
            Self::Categories => "Categories",
            Self::Reports => "Reports",
            Self::Rules => "Rules",
            Self::Payees => "Payees",
            Self::Notifications => "Notifications",
            Self::Logs => "Logs",
            Self::Settings => "Settings",
            Self::More => "More",
        }
    }

    pub fn path(self) -> &'static str {
        match self {
            Self::Budget => paths::BUDGET,
            Self::Transactions => paths::TRANSACTIONS,
            Self::Inbox => paths::INBOX,
            Self::Accounts => paths::ACCOUNTS,
            Self::Recurring => paths::RECURRING,
            Self::Mail => paths::MAIL,
            Self::Reference => paths::REFERENCE,
            Self::Assistant => paths::ASSISTANT,
            Self::Categories => paths::CATEGORIES,
            Self::Reports => paths::REPORTS,
            Self::Rules => paths::RULES,
            Self::Payees => paths::PAYEES,
            Self::Notifications => paths::NOTIFICATIONS,
            Self::Logs => paths::LOGS,
            Self::Settings => paths::SETTINGS,
            Self::More => paths::MORE,
        }
    }

    /// The bottom-bar tab that is lit while this place shows: a page behind More lights More.
    pub fn tab(self) -> Self {
        if Self::TABS.contains(&self) {
            self
        } else {
            Self::More
        }
    }

    /// Optional destinations are listed only while
    /// the server has them on.
    pub fn is_listed(self, offered: Offered) -> bool {
        match self {
            Self::Recurring => offered.recurring,
            Self::Mail => offered.mail,
            Self::Reference => offered.reference,
            Self::Assistant => offered.assistant,
            _ => true,
        }
    }
}
