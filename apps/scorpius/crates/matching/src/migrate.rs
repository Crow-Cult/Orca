//! Applies versioned SQL files once. `schema.sql` is the baseline already
//! loaded by the test database and is not re-run. This runner shares
//! `schema_migrations` with the ledger service, so each `V*.sql` file is
//! recorded once whichever process starts first.

use std::path::{Path, PathBuf};

use sqlx::{PgPool, Postgres, Transaction};

pub fn default_migrations_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../infra/db/migrations")
}

pub async fn apply_migrations(pool: &PgPool, dir: &Path) -> Result<(), String> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version TEXT PRIMARY KEY,
            applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )",
    )
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;

    let mut files = versioned_files(dir)?;
    files.sort();

    for file in files {
        let version = file
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("migration file name is not utf-8: {}", file.display()))?
            .to_string();
        let applied: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = $1)")
                .bind(&version)
                .fetch_one(pool)
                .await
                .map_err(|e| e.to_string())?;
        if applied {
            continue;
        }

        let sql =
            std::fs::read_to_string(&file).map_err(|e| format!("read {}: {e}", file.display()))?;
        let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
        exec_sql(&mut tx, &sql).await?;
        let inserted = sqlx::query("INSERT INTO schema_migrations (version) VALUES ($1)")
            .bind(&version)
            .execute(&mut *tx)
            .await;
        match inserted {
            Ok(_) => tx.commit().await.map_err(|e| e.to_string())?,
            Err(error) => {
                let message = error.to_string();
                let _ = tx.rollback().await;
                let applied: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = $1)",
                )
                .bind(&version)
                .fetch_one(pool)
                .await
                .map_err(|e| e.to_string())?;
                if !applied {
                    return Err(message);
                }
            }
        }
    }
    Ok(())
}

fn versioned_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("migrations dir {}: {e}", dir.display()))?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.starts_with('V') && name.ends_with(".sql") {
            files.push(path);
        }
    }
    Ok(files)
}

async fn exec_sql(tx: &mut Transaction<'_, Postgres>, sql: &str) -> Result<(), String> {
    // sqlx 0.7 executes one statement per query. Comments are removed first so
    // a semicolon inside a comment cannot split the file. Versioned files must
    // not contain function bodies.
    let sql = sql
        .lines()
        .filter(|line| !line.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    for statement in sql.split(';') {
        if statement.trim().is_empty() {
            continue;
        }
        sqlx::query(statement)
            .execute(&mut **tx)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
