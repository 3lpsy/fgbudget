use dioxus::prelude::*;
use fgbudget_webui_sitemap::Place;

use crate::frame::Frame;
use crate::screens::{
    Account, Accounts, Activity, Assistant, Budget, Categories, Category, CategoryGroup, Inbox,
    Logs, Mail, MailMessage, MailRules, More, NotFound, Notifications, Payees, Recurring,
    RecurringItem, Reference, ReferenceDocument, ReferenceJob, Reports, Rules, Settings,
    Transactions,
};

/// Every page of the app. `sitemap::path` writes the paths these read.
#[derive(Routable, Clone, Debug, PartialEq)]
pub enum Route {
    #[layout(Frame)]
    #[route("/")]
    Budget {},
    #[route("/transactions?:category&:needs&:from&:to")]
    Transactions {
        category: String,
        needs: String,
        from: String,
        to: String,
    },
    #[route("/inbox?:show")]
    Inbox { show: String },
    #[route("/accounts")]
    Accounts {},
    #[route("/accounts/:id")]
    Account { id: String },
    #[route("/recurring")]
    Recurring {},
    #[route("/recurring/:id")]
    RecurringItem { id: String },
    #[route("/mail")]
    Mail {},
    #[route("/mail/rules")]
    MailRules {},
    #[route("/mail/:id")]
    MailMessage { id: String },
    #[route("/reference")]
    Reference {},
    #[route("/reference/jobs/:id")]
    ReferenceJob { id: String },
    #[route("/reference/:id")]
    ReferenceDocument { id: String },
    #[route("/assistant")]
    Assistant {},
    #[route("/categories")]
    Categories {},
    #[route("/categories/groups/:id")]
    CategoryGroup { id: String },
    #[route("/categories/:id")]
    Category { id: String },
    #[route("/reports")]
    Reports {},
    #[route("/rules")]
    Rules {},
    #[route("/payees")]
    Payees {},
    #[route("/notifications")]
    Notifications {},
    #[route("/logs")]
    Logs {},
    #[route("/settings#:section")]
    Settings { section: String },
    #[route("/settings/activity")]
    Activity {},
    #[route("/more")]
    More {},
    #[route("/:..segments")]
    NotFound { segments: Vec<String> },
}

impl Route {
    /// Where the navigation says this page is.
    pub(crate) fn place(&self) -> Place {
        match self {
            Self::Budget {} | Self::NotFound { .. } => Place::Budget,
            Self::Transactions { .. } => Place::Transactions,
            Self::Inbox { .. } => Place::Inbox,
            Self::Accounts {} | Self::Account { .. } => Place::Accounts,
            Self::Recurring {} | Self::RecurringItem { .. } => Place::Recurring,
            Self::Mail {} | Self::MailRules {} | Self::MailMessage { .. } => Place::Mail,
            Self::Reference {} | Self::ReferenceDocument { .. } | Self::ReferenceJob { .. } => {
                Place::Reference
            }
            Self::Assistant {} => Place::Assistant,
            Self::Categories {} | Self::Category { .. } | Self::CategoryGroup { .. } => {
                Place::Categories
            }
            Self::Reports {} => Place::Reports,
            Self::Rules {} => Place::Rules,
            Self::Payees {} => Place::Payees,
            Self::Notifications {} => Place::Notifications,
            Self::Logs {} => Place::Logs,
            Self::Settings { .. } | Self::Activity {} => Place::Settings,
            Self::More {} => Place::More,
        }
    }

    /// The top line's title. The budget shows the month switcher instead.
    pub(crate) fn title(&self) -> &'static str {
        match self {
            Self::Account { .. } => "Account",
            Self::Activity {} => "Activity",
            Self::Category { .. } => "Category",
            Self::CategoryGroup { .. } => "Category group",
            Self::MailRules {} => "Mail rules",
            Self::MailMessage { .. } => "Message",
            Self::ReferenceDocument { .. } => "Document",
            Self::ReferenceJob { .. } => "Reference job",
            Self::NotFound { .. } => "Not found",
            other => other.place().label(),
        }
    }

    /// The account a new transaction from this page belongs to.
    pub(crate) fn account_id(&self) -> Option<String> {
        match self {
            Self::Account { id } => Some(id.clone()),
            _ => None,
        }
    }
}
