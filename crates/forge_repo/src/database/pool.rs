#![allow(dead_code)]
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use backon::{BlockingRetryable, ExponentialBuilder};
use derive_setters::Setters;
use diesel::prelude::*;
use diesel::r2d2::{ConnectionManager, CustomizeConnection, Pool, PooledConnection};
use diesel::sqlite::SqliteConnection;
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use tracing::{debug, warn};

pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!("src/database/migrations");

pub type DbPool = Pool<ConnectionManager<SqliteConnection>>;
pub type PooledSqliteConnection = PooledConnection<ConnectionManager<SqliteConnection>>;

#[derive(Debug, Clone, Setters)]
#[setters(strip_option, into)]
pub struct PoolConfig {
    pub max_size: u32,
    pub min_idle: Option<u32>,
    pub connection_timeout: Duration,
    pub idle_timeout: Option<Duration>,
    pub max_retries: usize,
    pub database_path: PathBuf,
}

impl PoolConfig {
    pub fn new(database_path: PathBuf) -> Self {
        Self {
            max_size: 5,
            min_idle: Some(1),
            connection_timeout: Duration::from_secs(5),
            idle_timeout: Some(Duration::from_secs(600)), // 10 minutes
            max_retries: 5,
            database_path,
        }
    }
}

pub struct DatabasePool {
    pool: DbPool,
    max_retries: usize,
}

impl DatabasePool {
    #[cfg(test)]
    pub fn in_memory() -> Result<Self> {
        debug!("Creating in-memory database pool");

        let manager = ConnectionManager::<SqliteConnection>::new(":memory:");

        let pool = Pool::builder()
            .max_size(1) // Single connection for in-memory testing
            .connection_timeout(Duration::from_secs(30))
            .build(manager)
            .map_err(|e| anyhow::anyhow!("Failed to create in-memory connection pool: {e}"))?;

        // Run migrations on the in-memory database
        let mut connection = pool
            .get()
            .map_err(|e| anyhow::anyhow!("Failed to get connection for migrations: {e}"))?;

        connection
            .run_pending_migrations(MIGRATIONS)
            .map_err(|e| anyhow::anyhow!("Failed to run database migrations: {e}"))?;

        Ok(Self { pool, max_retries: 5 })
    }

    pub fn get_connection(&self) -> Result<PooledSqliteConnection> {
        Self::retry_with_backoff(
            self.max_retries,
            "Failed to get connection from pool, retrying",
            || {
                self.pool
                    .get()
                    .map_err(|e| anyhow::anyhow!("Failed to get connection from pool: {e}"))
            },
            || {},
        )
    }

    /// Retries a blocking database pool operation with exponential backoff. A
    /// damaged database is not retried, because it stays damaged.
    ///
    /// # Arguments
    /// * `max_retries` - Number of attempts after the first one
    /// * `message` - Text for the log before each retry
    /// * `operation` - Operation to run
    /// * `on_first_retry` - Called once, before the first retry
    fn retry_with_backoff<T>(
        max_retries: usize,
        message: &'static str,
        operation: impl FnMut() -> Result<T>,
        on_first_retry: impl FnOnce(),
    ) -> Result<T> {
        let mut on_first_retry = Some(on_first_retry);
        operation
            .retry(
                ExponentialBuilder::default()
                    .with_min_delay(Duration::from_secs(1))
                    .with_max_times(max_retries)
                    .with_jitter(),
            )
            .sleep(std::thread::sleep)
            .when(|error| !is_damaged(error))
            .notify(|err, dur| {
                if let Some(on_first_retry) = on_first_retry.take() {
                    on_first_retry();
                }
                warn!(
                    error = %err,
                    retry_after_ms = dur.as_millis() as u64,
                    "{}",
                    message
                );
            })
            .call()
    }
}

/// Copies the database at `from` to the new file `to`, including changes that
/// are still in the write-ahead log. Other processes may keep using `from`.
///
/// A write-ahead log left by an interrupted process stays as it is. Opening
/// the database the usual way would merge the log into it.
///
/// # Arguments
/// * `from` - Existing database file
/// * `to` - File to create
///
/// # Errors
/// Returns an error if `from` cannot be read or `to` cannot be written.
pub fn copy_database(from: &Path, to: &Path) -> Result<()> {
    let context = || format!("Failed to copy the database {}", from.display());

    // SQLite keeps the side files next to the file a link points to
    let source = from.canonicalize().with_context(context)?;
    let wal = side_file(&source, "-wal");
    let mut recovery = None;
    let url = if !wal.exists() {
        // A read-only connection would leave new side files behind
        from.to_string_lossy().into_owned()
    } else if side_file(&source, "-shm").exists() {
        read_only_url(&source).with_context(context)?
    } else {
        // SQLite needs the missing file to read the log, but must not create it
        // here. Without it no process has the database open, so the files can
        // be copied, as long as none opens it in the meantime.
        let parent = to.parent().with_context(context)?;
        let directory = tempfile::tempdir_in(parent).with_context(context)?;
        let database = directory.path().join("database");
        let state = || -> std::io::Result<_> {
            let (database, wal) = (source.metadata()?, wal.metadata()?);
            Ok((
                database.len(),
                database.modified()?,
                wal.len(),
                wal.modified()?,
                side_file(&source, "-shm").exists(),
            ))
        };
        let before = state().with_context(context)?;
        std::fs::copy(&source, &database).with_context(context)?;
        std::fs::copy(&wal, side_file(&database, "-wal")).with_context(context)?;
        if state().with_context(context)? != before {
            anyhow::bail!(
                "The database {} is in use. Close ForgeCode and try again",
                source.display()
            );
        }
        recovery = Some(directory);
        database.to_string_lossy().into_owned()
    };

    let mut connection = SqliteConnection::establish(&url).with_context(context)?;
    diesel::sql_query("PRAGMA busy_timeout = 30000;")
        .execute(&mut connection)
        .with_context(context)?;
    diesel::sql_query("VACUUM INTO ?")
        .bind::<diesel::sql_types::Text, _>(to.to_string_lossy())
        .execute(&mut connection)
        .with_context(context)?;

    drop(connection);
    if let Some(directory) = recovery {
        directory.close().with_context(context)?;
    }

    Ok(())
}

/// Returns the path of the file SQLite keeps next to `database`.
fn side_file(database: &Path, suffix: &str) -> PathBuf {
    let mut path = database.as_os_str().to_owned();
    path.push(suffix);
    PathBuf::from(path)
}

/// Returns a URL that makes SQLite open `database` without writing to it or to
/// its side files, which have to exist.
fn read_only_url(database: &Path) -> Result<String> {
    let url = url::Url::from_file_path(database)
        .map_err(|()| anyhow::anyhow!("{} is not an absolute path", database.display()))?;
    // SQLite only accepts the server of a Windows network path as part of the
    // path
    let server = url.host_str().map(|host| format!("//{host}"));
    Ok(format!(
        "file://{}{}?mode=ro&readonly_shm=1",
        server.unwrap_or_default(),
        url.path()
    ))
}

// Configure SQLite for better concurrency ref: https://docs.diesel.rs/master/diesel/sqlite/struct.SqliteConnection.html#concurrency
#[derive(Debug)]
struct SqliteCustomizer;

impl CustomizeConnection<SqliteConnection, diesel::r2d2::Error> for SqliteCustomizer {
    fn on_acquire(&self, conn: &mut SqliteConnection) -> Result<(), diesel::r2d2::Error> {
        diesel::sql_query("PRAGMA busy_timeout = 30000;")
            .execute(conn)
            .map_err(diesel::r2d2::Error::QueryError)?;
        diesel::sql_query("PRAGMA journal_mode = WAL;")
            .execute(conn)
            .map_err(diesel::r2d2::Error::QueryError)?;
        diesel::sql_query("PRAGMA synchronous = NORMAL;")
            .execute(conn)
            .map_err(diesel::r2d2::Error::QueryError)?;
        diesel::sql_query("PRAGMA wal_autocheckpoint = 1000;")
            .execute(conn)
            .map_err(diesel::r2d2::Error::QueryError)?;
        Ok(())
    }
}

impl TryFrom<PoolConfig> for DatabasePool {
    type Error = anyhow::Error;

    fn try_from(config: PoolConfig) -> Result<Self> {
        debug!(database_path = %config.database_path.display(), "Creating database pool");

        // Ensure the parent directory exists
        if let Some(parent) = config.database_path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create the directory {}", parent.display()))?;
        }

        // Retry pool creation with exponential backoff to handle transient
        // failures such as another process holding an exclusive lock on the
        // SQLite database file.
        DatabasePool::retry_with_backoff(
            config.max_retries,
            "Failed to create database pool, retrying",
            || Self::build_pool(&config),
            // The log is not open yet when the program starts
            || {
                eprintln!(
                    "Cannot open the database {} yet, another process may be using it. Trying \
                     again for about a minute...",
                    config.database_path.display()
                )
            },
        )
        .map_err(|error| {
            let path = config.database_path.display();
            let message = if is_damaged(&error) {
                format!(
                    "The database {path} is damaged. To start with an empty one, move it to \
                     another directory, together with the files next to it that have the same \
                     name and end in -wal or -shm. Do not delete it, because it contains your \
                     conversations"
                )
            } else {
                format!(
                    "Failed to open the database {path}. Close other Wissetty processes that may \
                     be using it and check that you may write to the file and its directory"
                )
            };
            error.context(message)
        })
    }
}

/// Returns whether SQLite reported that the database file is damaged. The pool
/// passes on only the text of an error, not its code.
fn is_damaged(error: &anyhow::Error) -> bool {
    let error = format!("{error:#}");
    error.contains("file is not a database") || error.contains("malformed")
}

/// Reads the schema once without the pool, which would try to open a damaged
/// file again until its timeout.
///
/// # Errors
/// Returns an error only if the file is damaged. The pool handles all others,
/// such as a lock.
fn check_damage(database_url: &str) -> Result<()> {
    let result = SqliteConnection::establish(database_url)
        .map_err(anyhow::Error::from)
        .and_then(|mut connection| {
            diesel::sql_query("SELECT count(*) FROM sqlite_master")
                .execute(&mut connection)
                .map_err(anyhow::Error::from)
        });
    match result {
        Err(error) if is_damaged(&error) => Err(error),
        _ => Ok(()),
    }
}

impl DatabasePool {
    /// Builds the connection pool and runs migrations.
    fn build_pool(config: &PoolConfig) -> Result<Self> {
        let database_url = config.database_path.to_string_lossy().to_string();
        check_damage(&database_url)?;
        let manager = ConnectionManager::<SqliteConnection>::new(&database_url);

        let mut builder = Pool::builder()
            .max_size(config.max_size)
            .connection_timeout(config.connection_timeout)
            .connection_customizer(Box::new(SqliteCustomizer));

        if let Some(min_idle) = config.min_idle {
            builder = builder.min_idle(Some(min_idle));
        }

        if let Some(idle_timeout) = config.idle_timeout {
            builder = builder.idle_timeout(Some(idle_timeout));
        }

        let pool = builder.build(manager).map_err(|e| {
            warn!(error = %e, "Failed to create connection pool");
            anyhow::anyhow!("Failed to create connection pool: {e}")
        })?;

        // Run migrations on a connection from the pool
        let mut connection = pool
            .get()
            .map_err(|e| anyhow::anyhow!("Failed to get connection for migrations: {e}"))?;

        connection.run_pending_migrations(MIGRATIONS).map_err(|e| {
            warn!(error = %e, "Failed to run database migrations");
            anyhow::anyhow!("Failed to run database migrations: {e}")
        })?;

        debug!(database_path = %config.database_path.display(), "created connection pool");
        Ok(Self { pool, max_retries: config.max_retries })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use pretty_assertions::assert_eq;
    use tempfile::TempDir;

    use super::*;

    /// Returns the message for the user and the time until the error.
    fn open_error(config: PoolConfig) -> (String, Duration) {
        let start = Instant::now();
        let error = DatabasePool::try_from(config).err().unwrap();
        (error.to_string(), start.elapsed())
    }

    fn damaged_message(path: &Path) -> String {
        format!(
            "The database {} is damaged. To start with an empty one, move it to another \
             directory, together with the files next to it that have the same name and end in \
             -wal or -shm. Do not delete it, because it contains your conversations",
            path.display()
        )
    }

    #[test]
    fn test_file_that_is_no_database_fails_without_retry() {
        let home = TempDir::new().unwrap();
        let path = home.path().join("test.db");
        std::fs::write(&path, "no database ".repeat(1000)).unwrap();
        let fixture = PoolConfig::new(path.clone());
        let timeout = fixture.connection_timeout;

        let (actual, elapsed) = open_error(fixture);

        let expected = damaged_message(&path);
        assert_eq!(actual, expected);
        assert!(elapsed < timeout);
    }

    #[test]
    fn test_malformed_database_fails_without_retry() {
        let home = TempDir::new().unwrap();
        let path = home.path().join("test.db");
        drop(DatabasePool::try_from(PoolConfig::new(path.clone())).unwrap());
        let mut content = std::fs::read(&path).unwrap();
        // The schema starts after the file header of 100 bytes
        content.iter_mut().skip(100).for_each(|byte| *byte = 0xff);
        std::fs::write(&path, content).unwrap();
        let fixture = PoolConfig::new(path.clone());
        let timeout = fixture.connection_timeout;

        let (actual, elapsed) = open_error(fixture);

        let expected = damaged_message(&path);
        assert_eq!(actual, expected);
        assert!(elapsed < timeout);
    }

    #[test]
    fn test_first_retry_is_announced_once() {
        let mut attempts = 0;
        let mut announced = 0;

        DatabasePool::retry_with_backoff(
            2,
            "retrying",
            || {
                attempts += 1;
                anyhow::ensure!(attempts == 3, "locked");
                Ok(())
            },
            || announced += 1,
        )
        .unwrap();

        let actual = (attempts, announced);
        let expected = (3, 1);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_locked_database_names_the_file() {
        let home = TempDir::new().unwrap();
        let path = home.path().join("test.db");
        let mut lock = SqliteConnection::establish(&path.to_string_lossy()).unwrap();
        diesel::sql_query("BEGIN EXCLUSIVE")
            .execute(&mut lock)
            .unwrap();
        let fixture = PoolConfig::new(path.clone())
            .connection_timeout(Duration::from_millis(200))
            .max_retries(0_usize);

        let (actual, _) = open_error(fixture);

        let expected = format!(
            "Failed to open the database {}. Close other Wissetty processes that may be using it \
             and check that you may write to the file and its directory",
            path.display()
        );
        assert_eq!(actual, expected);
    }
}
