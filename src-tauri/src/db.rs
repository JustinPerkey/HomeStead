use std::path::Path;

use diesel::connection::SimpleConnection;
use diesel::r2d2::{ConnectionManager, CustomizeConnection, Pool, PooledConnection};
use diesel::sqlite::SqliteConnection;
use diesel_migrations::{embed_migrations, EmbeddedMigrations, MigrationHarness};

use crate::error::{Error, Result};

pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

pub type DbPool = Pool<ConnectionManager<SqliteConnection>>;
pub type DbConn = PooledConnection<ConnectionManager<SqliteConnection>>;

/// SQLite defaults are wrong for a desktop app: foreign keys are off and the
/// rollback journal serializes readers against the writer. Set both per
/// connection, plus a busy timeout so concurrent commands wait instead of
/// failing with SQLITE_BUSY.
#[derive(Debug)]
struct ConnectionSetup;

impl CustomizeConnection<SqliteConnection, diesel::r2d2::Error> for ConnectionSetup {
    fn on_acquire(&self, conn: &mut SqliteConnection) -> std::result::Result<(), diesel::r2d2::Error> {
        conn.batch_execute(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(diesel::r2d2::Error::QueryError)
    }
}

/// Open (creating if needed) the database at `path` and bring it up to date.
pub fn init(path: &Path) -> Result<DbPool> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let manager = ConnectionManager::<SqliteConnection>::new(path.to_string_lossy().as_ref());
    let pool = Pool::builder()
        .max_size(8)
        .connection_customizer(Box::new(ConnectionSetup))
        .build(manager)
        .map_err(|e| Error::Migration(e.to_string()))?;

    let mut conn = pool.get()?;
    conn.run_pending_migrations(MIGRATIONS)
        .map_err(|e| Error::Migration(e.to_string()))?;

    Ok(pool)
}

/// An in-memory database with migrations applied. The pool is capped at one
/// connection because each SQLite `:memory:` connection is its own database.
#[cfg(test)]
pub fn test_pool() -> DbPool {
    let manager = ConnectionManager::<SqliteConnection>::new(":memory:");
    let pool = Pool::builder()
        .max_size(1)
        .connection_customizer(Box::new(ConnectionSetup))
        .build(manager)
        .expect("build in-memory pool");
    pool.get()
        .expect("get connection")
        .run_pending_migrations(MIGRATIONS)
        .expect("run migrations");
    pool
}

#[cfg(test)]
mod tests {
    use diesel::prelude::*;

    use super::*;
    use crate::models::{NewTask, NewTool, Task, Tool};
    use crate::schema::{tasks, tools};

    #[test]
    fn migrations_apply_and_rows_round_trip() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();

        let tool: Tool = diesel::insert_into(tools::table)
            .values(NewTool {
                name: "7/16 deep socket".into(),
                ..Default::default()
            })
            .returning(Tool::as_returning())
            .get_result(&mut conn)
            .unwrap();

        assert_eq!(tool.quantity, 1, "quantity should default to 1");
        assert_eq!(tools::table.count().get_result::<i64>(&mut conn).unwrap(), 1);
    }

    #[test]
    fn foreign_keys_are_enforced() {
        let pool = test_pool();
        let mut conn = pool.get().unwrap();

        // PRAGMA foreign_keys defaults to OFF in SQLite; ConnectionSetup turns
        // it on, so a task pointing at a missing project must be rejected.
        let result = diesel::insert_into(tasks::table)
            .values(NewTask {
                project_id: Some(9999),
                title: "orphan".into(),
                ..Default::default()
            })
            .returning(Task::as_returning())
            .get_result(&mut conn);

        assert!(result.is_err(), "expected a foreign key violation");
    }
}
