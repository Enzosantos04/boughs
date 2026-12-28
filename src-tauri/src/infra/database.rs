use std::path::Path;

use chrono::Utc;
use sqlx::{
    SqlitePool,
    migrate::Migrator,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};

use crate::error::AppError;

/// An older version of the app can open the database of a newer one, so that
/// the user can go back. For that, migrations can only add things.
static MIGRATIONS: Migrator = Migrator {
    ignore_missing: true,
    ..sqlx::migrate!()
};

/// Opens the database, creating the file if needed, and runs the migrations.
pub async fn open(path: &Path) -> Result<SqlitePool, AppError> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|error| AppError::Database(error.to_string()))?;
    }
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal);
    let pool = SqlitePoolOptions::new().connect_with(options).await?;
    back_up(&pool, path).await?;
    MIGRATIONS
        .run(&pool)
        .await
        .map_err(|error| AppError::Database(error.to_string()))?;
    Ok(pool)
}

/// Saves a copy in `backups`, next to the database, if it is about to change.
async fn back_up(pool: &SqlitePool, path: &Path) -> Result<(), AppError> {
    let is_new = sqlx::query("SELECT 1 FROM sqlite_master WHERE name = '_sqlx_migrations'")
        .fetch_optional(pool)
        .await?
        .is_none();
    if is_new {
        return Ok(());
    }
    let applied: Vec<i64> = sqlx::query_scalar("SELECT version FROM _sqlx_migrations")
        .fetch_all(pool)
        .await?;
    if MIGRATIONS
        .iter()
        .all(|migration| applied.contains(&migration.version))
    {
        return Ok(());
    }
    let dir = path.with_file_name("backups");
    std::fs::create_dir_all(&dir).map_err(|error| AppError::Database(error.to_string()))?;
    let copy = dir.join(Utc::now().format("boughs-%Y%m%d-%H%M%S%3f.db").to_string());
    // Unlike copying the file, it includes what is still in the WAL.
    sqlx::query("VACUUM INTO ?1")
        .bind(copy.to_string_lossy())
        .execute(pool)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[tokio::test]
    async fn saves_a_copy_before_changing_the_database() {
        let data = tempfile::TempDir::new().unwrap();
        let path = data.path().join("boughs.db");
        let copies = || {
            let files = fs::read_dir(data.path().join("backups"))
                .into_iter()
                .flatten();
            files.map(|file| file.unwrap().path()).collect::<Vec<_>>()
        };
        let pool = open(&path).await.unwrap();
        open(&path).await.unwrap();
        assert!(copies().is_empty());

        // As it was before the last migration, with something in it.
        for change in [
            "INSERT INTO projects (path, opened_at) VALUES ('/code/app', '2026-01-01T00:00:00+00:00')",
            "DROP TABLE settings",
            "DELETE FROM _sqlx_migrations WHERE version = 9",
        ] {
            sqlx::query(change).execute(&pool).await.unwrap();
        }
        let pool = open(&path).await.unwrap();
        let projects = async |pool: &SqlitePool| -> i64 {
            let query = sqlx::query_scalar("SELECT COUNT(*) FROM projects");
            query.fetch_one(pool).await.unwrap()
        };
        assert_eq!(projects(&pool).await, 1);
        let [copy] = &copies()[..] else {
            panic!("there should be one copy");
        };
        let options = SqliteConnectOptions::new().filename(copy);
        let copy = SqlitePoolOptions::new()
            .connect_with(options)
            .await
            .unwrap();
        assert_eq!(projects(&copy).await, 1);
    }

    #[tokio::test]
    async fn opens_the_database_of_a_newer_version() {
        let data = tempfile::TempDir::new().unwrap();
        let path = data.path().join("boughs.db");
        let pool = open(&path).await.unwrap();
        sqlx::query(
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
             VALUES (9999, 'from the future', 1, x'00', 0)",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(open(&path).await.is_ok());
    }
}
