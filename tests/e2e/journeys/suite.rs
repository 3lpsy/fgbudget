//! One libtest inventory schedules independent browser journeys within the gate’s thread limit.
mod assistant;
mod bridge;
mod budget_rows;
mod changes;
mod credit_payment;
mod journeys;
#[path = "live/main.rs"]
mod live;
mod live_assistant;
#[path = "live_bridge/main.rs"]
mod live_bridge;
#[path = "live_bulk/main.rs"]
mod live_bulk;
mod live_categories;
mod live_category_group;
mod live_link;
mod live_merge;
mod live_rum;
mod live_session;
#[path = "live_suggest/main.rs"]
mod live_suggest;
mod locale;
mod mail;
mod merge;
mod observe;
mod polish;
mod proposals;
mod recovery;
mod recurring;
mod reference;
mod rules;
mod rum;
mod settings_access;
mod settings_edit;
mod sign_in;
mod toolbars;
mod transaction_order;
mod upstream_client;
