//! Test support for bank sync, the inbox, received mail and the worker: a budget on a
//! temporary data directory and loopback fakes of the bank bridge, the model endpoints and
//! the mail bucket. Every bank, payee, address and amount is invented.

mod bank;
mod chat;
mod edits;
mod home;
mod mail;
mod model;
mod s3;

pub use bank::{FakeBank, bank_account, bank_account_at, bank_transaction};
pub use chat::FakeChat;
pub use home::{ACCOUNT, FILE, FOOD, Home, PETS, at};
pub use mail::{SENDER, mail_with_file, receipt_mail};
pub use model::FakeModel;
pub use s3::{BUCKET, FakeS3, KEY_ID, REGION, SECRET};
