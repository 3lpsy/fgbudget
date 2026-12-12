//! The SimpleFIN protocol: claim a setup token, fetch accounts and transactions, and map a
//! transaction to the neutral `BankTransaction`. Plain structs in and out; no database.

mod access_url;
mod client;
mod decimal;
mod error;
mod https;
mod limits;
mod mapping;
mod models;
mod query;
mod redirect;
mod send;
mod setup_token;

pub use access_url::AccessUrl;
pub use client::Client;
pub use decimal::Decimal;
pub use error::{AmountError, InputError, MappingError, SimplefinError};
pub use limits::Limits;
pub use mapping::{BankTransaction, MappingOptions, map_account, map_transaction};
pub use models::{
    Account, AccountSet, Connection, Notice, NoticeScope, Organization, ServerError, Transaction,
};
pub use query::{AccountsQuery, DateRange, ProtocolVersion};
pub use setup_token::SetupToken;

#[cfg(test)]
mod tests;
