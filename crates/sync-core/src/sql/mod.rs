//! Every raw statement of this crate. A message names its table and column, which no entity
//! can express, so the generic cell statements are built here, from `Schema` names only.

mod cell;
mod indexes;
mod pending;
mod schema;
mod snapshot;

pub(crate) use cell::{existing_rows, insert_cell, update_cell};
pub(crate) use indexes::{drop_indexes, ensure_indexes};
pub(crate) use pending::{defer, drop_stale_pending};
pub(crate) use schema::table_columns;
pub(crate) use snapshot::vacuum_into;
