pub mod artifacts;
pub mod bundles;
pub mod materials;
pub mod projects;
pub mod session;
pub mod steps;
pub mod tasks;
pub mod tools;

use crate::db::{DbConn, DbPool};
use crate::error::Result;

/// Shared application state, managed by Tauri and injected into commands.
pub struct AppState {
    pub pool: DbPool,
}

impl AppState {
    pub fn conn(&self) -> Result<DbConn> {
        Ok(self.pool.get()?)
    }
}

/// Current time as stored in the database (UTC, no offset).
pub fn now() -> chrono::NaiveDateTime {
    chrono::Utc::now().naive_utc()
}
