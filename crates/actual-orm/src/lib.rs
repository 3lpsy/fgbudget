//! SeaORM entities for a budget file: upstream's tables, one file per table.

pub mod account;
pub mod category;
pub mod category_group;
pub mod category_mapping;
pub mod kvcache;
pub mod kvcache_key;
pub mod message_clock;
pub mod message_crdt;
pub mod message_pending;
pub mod meta;
pub mod migration;
pub mod note;
pub mod payee;
pub mod payee_mapping;
pub mod preference;
pub mod reflect_budget;
pub mod rule;
pub mod schedule;
pub mod schedule_json_path;
pub mod schedule_next_date;
pub mod tag;
pub mod transaction;
pub mod zero_budget;
pub mod zero_budget_month;
