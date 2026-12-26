use std::fs;
use std::path::PathBuf;

use laravel::Application;
use laravel::console::{Console, command};
use laravel::db;
use serde_json::json;

/// Create a consistent, zero-downtime hot backup of the SQLite database using VACUUM INTO.
#[command("db:backup")]
async fn db_backup(
    /// Destination file path (defaults to storage/app/backups/ticketrs-YYYYMMDD-HHMMSS.sqlite).
    output: Option<PathBuf>,
    /// Replace the destination file if it already exists.
    #[arg(long)]
    overwrite: bool,
    /// Output backup metadata as JSON.
    #[arg(long)]
    json: bool,
    app: &Application,
    console: &mut Console,
) -> laravel::Result<u8> {
    let conn = db::default_connection()?;
    let driver = conn.driver();
    if driver != db::Driver::Sqlite {
        let driver_label = conn.driver_name();
        console.error(format!(
            "db:backup only supports SQLite connections (current driver: {driver_label}). Use pg_dump \"$DATABASE_URL\" > ticketrs.sql for PostgreSQL backups."
        ));
        return Ok(1);
    }

    let dest = match output {
        Some(path) => {
            let raw = path.to_string_lossy();
            if raw.ends_with('/') || raw.ends_with('\\') || path.is_dir() {
                console.error(format!(
                    "Backup destination must be a file path, not a directory: `{}`.",
                    path.display()
                ));
                return Ok(1);
            }
            if path.is_absolute() {
                path
            } else {
                std::env::current_dir()?.join(path)
            }
        }
        None => {
            let timestamp = laravel::now().strftime("%Y%m%d-%H%M%S");
            app.config()
                .app
                .storage_path(format!("app/backups/ticketrs-{timestamp}.sqlite"))
        }
    };

    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    if dest.exists() {
        if !overwrite {
            console.error(format!(
                "Backup target already exists: {}. Pass --overwrite to replace it.",
                dest.display()
            ));
            return Ok(1);
        }
        fs::remove_file(&dest)?;
    }

    let Some(dest_str) = dest.to_str() else {
        console.error("Backup destination path must be valid UTF-8.");
        return Ok(1);
    };

    db::query!("VACUUM INTO {dest_str}").statement().await?;

    let bytes = fs::metadata(&dest)?.len();
    if json {
        console.line(serde_json::to_string_pretty(&json!({
            "path": dest.display().to_string(),
            "bytes": bytes,
            "driver": "sqlite",
        }))?);
    } else {
        console.success(format!("SQLite backup written to {} ({bytes} bytes).", dest.display()));
    }

    Ok(0)
}
