use std::fs;

use laravel::Application;
use laravel::config::Section;
use laravel::config::filesystems::DiskConfig;
use laravel::console::{Console, command};
use laravel::crypt::Encrypter;
use laravel::db;
use laravel::http::client::reqwest;
use serde::Serialize;
use serde_json::json;

use crate::config::services::{AppleWallet, GoogleWallet, Smtp};
use crate::config::ticketing::Ticketing;
use crate::console::serve::queue_needs_worker;
use crate::models::User;
use crate::services::wallet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
}

#[derive(Clone, Debug, Serialize)]
pub struct DiagnosticCheck {
    pub id: &'static str,
    pub label: &'static str,
    pub status: CheckStatus,
    pub message: String,
    pub hint: Option<String>,
}

/// Diagnose deployment configuration, database health, and production readiness.
#[command("app:doctor", visible_alias = "doctor")]
async fn doctor(
    /// Fail with exit code 1 if any warnings are reported.
    #[arg(long)]
    strict: bool,
    /// Output diagnostic results as JSON.
    #[arg(long)]
    json: bool,
    app: &Application,
    ticketing: Section<Ticketing>,
    smtp: Section<Smtp>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let checks = run_checks(app, &ticketing, &smtp).await;

    let pass_count = checks.iter().filter(|c| c.status == CheckStatus::Pass).count();
    let warn_count = checks.iter().filter(|c| c.status == CheckStatus::Warn).count();
    let fail_count = checks.iter().filter(|c| c.status == CheckStatus::Fail).count();
    let failed = fail_count > 0 || (strict && warn_count > 0);
    let environment = format!("{:?}", app.config().app.env).to_ascii_lowercase();

    if json {
        let payload = json!({
            "ok": !failed,
            "environment": environment,
            "summary": {
                "pass": pass_count,
                "warn": warn_count,
                "fail": fail_count,
            },
            "checks": checks,
        });
        console.line(serde_json::to_string_pretty(&payload)?);
    } else {
        console.info(format!(
            "TicketRS preflight diagnostics ({environment}): {pass_count} passed, {warn_count} warning(s), {fail_count} failed."
        ));

        for check in &checks {
            let line = format!("[{}] {}: {}", status_tag(check.status), check.label, check.message);
            match check.status {
                CheckStatus::Pass => console.success(line),
                CheckStatus::Warn => console.warn(line),
                CheckStatus::Fail => console.error(line),
            }
            if let Some(hint) = check.hint.as_deref() {
                console.line(format!("       Hint: {hint}"));
            }
        }
    }

    Ok(if failed { 1 } else { 0 })
}

pub async fn run_checks(app: &Application, ticketing: &Ticketing, smtp: &Smtp) -> Vec<DiagnosticCheck> {
    let config = app.config();
    let is_prod = config.app.env.is_production();
    let apple_wallet = config.section::<AppleWallet>();
    let google_wallet = config.section::<GoogleWallet>();
    let mut checks = Vec::with_capacity(11);

    checks.push(check_app_debug(is_prod, config.app.debug));
    checks.push(check_app_key(config.app.key.as_deref(), config.app.cipher));
    checks.push(check_signing_secret(is_prod, ticketing));
    checks.push(check_app_url(is_prod, &config.app.url));

    let (db_check, db_ok) = check_database().await;
    checks.push(db_check);

    checks.push(check_storage(config));
    checks.push(check_mail(is_prod, &config.mail.default, smtp));
    checks.push(check_queue_worker(is_prod, &config.queue, ticketing));
    checks.push(check_sandbox_and_proxies(is_prod, ticketing));
    checks.push(check_wallet_passes(apple_wallet, google_wallet));

    if db_ok {
        checks.push(check_admin_account().await);
    }

    checks
}

fn status_tag(status: CheckStatus) -> &'static str {
    match status {
        CheckStatus::Pass => "PASS",
        CheckStatus::Warn => "WARN",
        CheckStatus::Fail => "FAIL",
    }
}

fn check_app_debug(is_prod: bool, debug: bool) -> DiagnosticCheck {
    if is_prod && debug {
        DiagnosticCheck {
            id: "app_debug",
            label: "Debug Mode",
            status: CheckStatus::Fail,
            message: "APP_DEBUG=true must not be enabled in production.".to_owned(),
            hint: Some("Set APP_DEBUG=false in your environment.".to_owned()),
        }
    } else {
        DiagnosticCheck {
            id: "app_debug",
            label: "Debug Mode",
            status: CheckStatus::Pass,
            message: format!("APP_DEBUG={debug}"),
            hint: None,
        }
    }
}

fn check_app_key(key: Option<&str>, cipher: laravel::crypt::Cipher) -> DiagnosticCheck {
    match key.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) if Encrypter::new(value, cipher).is_ok() => DiagnosticCheck {
            id: "app_key",
            label: "Application Key",
            status: CheckStatus::Pass,
            message: "APP_KEY is valid for configured cipher.".to_owned(),
            hint: None,
        },
        Some(_) => DiagnosticCheck {
            id: "app_key",
            label: "Application Key",
            status: CheckStatus::Fail,
            message: "APP_KEY is present but invalid for the configured cipher.".to_owned(),
            hint: Some("Generate with: echo \"base64:$(openssl rand -base64 32)\"".to_owned()),
        },
        None => DiagnosticCheck {
            id: "app_key",
            label: "Application Key",
            status: CheckStatus::Fail,
            message: "APP_KEY is not set.".to_owned(),
            hint: Some("Generate with: echo \"base64:$(openssl rand -base64 32)\"".to_owned()),
        },
    }
}

fn check_signing_secret(is_prod: bool, ticketing: &Ticketing) -> DiagnosticCheck {
    if ticketing.has_production_safe_signing_secret() {
        DiagnosticCheck {
            id: "signing_secret",
            label: "QR Signing Secret",
            status: CheckStatus::Pass,
            message: "TICKET_SIGNING_SECRET meets length and uniqueness requirements.".to_owned(),
            hint: None,
        }
    } else {
        DiagnosticCheck {
            id: "signing_secret",
            label: "QR Signing Secret",
            status: if is_prod { CheckStatus::Fail } else { CheckStatus::Warn },
            message: "TICKET_SIGNING_SECRET is using a weak or default value.".to_owned(),
            hint: Some("Set TICKET_SIGNING_SECRET to at least 32 random chars (openssl rand -hex 32).".to_owned()),
        }
    }
}

fn check_app_url(is_prod: bool, raw_url: &str) -> DiagnosticCheck {
    if !is_prod {
        return DiagnosticCheck {
            id: "app_url",
            label: "Public App URL",
            status: CheckStatus::Pass,
            message: format!("APP_URL={raw_url}"),
            hint: None,
        };
    }

    let Ok(parsed) = reqwest::Url::parse(raw_url) else {
        return DiagnosticCheck {
            id: "app_url",
            label: "Public App URL",
            status: CheckStatus::Fail,
            message: format!("APP_URL `{raw_url}` is not a valid URL."),
            hint: Some("Set APP_URL to your canonical HTTPS domain (e.g. https://tickets.example.com).".to_owned()),
        };
    };

    let host = parsed.host_str().unwrap_or("");
    let is_local = host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "[::1]";
    if parsed.scheme() != "https" || is_local {
        DiagnosticCheck {
            id: "app_url",
            label: "Public App URL",
            status: CheckStatus::Warn,
            message: format!("APP_URL `{raw_url}` is not a public HTTPS URL."),
            hint: Some(
                "Mobile rear-camera QR scanning, OAuth callbacks, and payment webhooks require a public https:// APP_URL."
                    .to_owned(),
            ),
        }
    } else {
        DiagnosticCheck {
            id: "app_url",
            label: "Public App URL",
            status: CheckStatus::Pass,
            message: format!("APP_URL={raw_url}"),
            hint: None,
        }
    }
}

async fn check_database() -> (DiagnosticCheck, bool) {
    let driver = match db::default_connection() {
        Ok(conn) => conn.driver(),
        Err(error) => {
            return (
                DiagnosticCheck {
                    id: "database",
                    label: "Database",
                    status: CheckStatus::Fail,
                    message: format!("Failed to resolve default database connection: {error}"),
                    hint: Some("Verify DB_CONNECTION and DATABASE_URL.".to_owned()),
                },
                false,
            );
        }
    };

    if let Err(error) = db::query!("SELECT 1").scalar::<i64>().await {
        return (
            DiagnosticCheck {
                id: "database",
                label: "Database",
                status: CheckStatus::Fail,
                message: format!("Database ping failed ({driver:?}): {error}"),
                hint: Some("Verify DATABASE_URL and ensure the database is reachable and writable.".to_owned()),
            },
            false,
        );
    }

    if driver == db::Driver::Sqlite {
        let mode = db::query!("PRAGMA journal_mode")
            .scalar::<String>()
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        let normalized = mode.to_ascii_lowercase();
        if normalized == "wal" || normalized == "memory" {
            return (
                DiagnosticCheck {
                    id: "database",
                    label: "Database",
                    status: CheckStatus::Pass,
                    message: format!("SQLite connected (journal_mode={normalized})."),
                    hint: None,
                },
                true,
            );
        }

        return (
            DiagnosticCheck {
                id: "database",
                label: "Database",
                status: CheckStatus::Warn,
                message: format!("SQLite connected with journal_mode={normalized}."),
                hint: Some("Enable WAL mode via ?mode=rwc&journal_mode=wal&busy_timeout=5000.".to_owned()),
            },
            true,
        );
    }

    (
        DiagnosticCheck {
            id: "database",
            label: "Database",
            status: CheckStatus::Pass,
            message: format!("{driver:?} connected."),
            hint: None,
        },
        true,
    )
}

fn check_storage(config: &laravel::config::Config) -> DiagnosticCheck {
    let default_disk = config.filesystems.default.as_str();
    match default_disk {
        "local" => {
            let storage_dir = config.app.storage_path("app");
            if let Err(error) = fs::create_dir_all(&storage_dir) {
                return DiagnosticCheck {
                    id: "storage",
                    label: "File Storage",
                    status: CheckStatus::Fail,
                    message: format!(
                        "Cannot access local storage directory `{}`: {error}",
                        storage_dir.display()
                    ),
                    hint: Some("Ensure the storage volume is mounted and writable by the app user.".to_owned()),
                };
            }

            let probe_path = storage_dir.join(format!(".ticketrs-doctor-{}", laravel::str::ulid()));
            match fs::write(&probe_path, b"ok") {
                Ok(()) => {
                    let _ = fs::remove_file(&probe_path);
                    DiagnosticCheck {
                        id: "storage",
                        label: "File Storage",
                        status: CheckStatus::Pass,
                        message: format!("Local disk writable at `{}`.", storage_dir.display()),
                        hint: None,
                    }
                }
                Err(error) => DiagnosticCheck {
                    id: "storage",
                    label: "File Storage",
                    status: CheckStatus::Fail,
                    message: format!(
                        "Local storage directory `{}` is not writable: {error}",
                        storage_dir.display()
                    ),
                    hint: Some("Check ownership and permissions on /app/storage/app.".to_owned()),
                },
            }
        }
        "s3" => match config.filesystems.disks.get("s3") {
            Some(DiskConfig::S3(s3)) if !s3.bucket.trim().is_empty() => DiagnosticCheck {
                id: "storage",
                label: "File Storage",
                status: CheckStatus::Pass,
                message: format!("S3 disk configured (bucket `{}`).", s3.bucket.trim()),
                hint: None,
            },
            _ => DiagnosticCheck {
                id: "storage",
                label: "File Storage",
                status: CheckStatus::Fail,
                message: "FILESYSTEM_DISK=s3 is selected, but AWS_BUCKET is not configured.".to_owned(),
                hint: Some(
                    "Set AWS_BUCKET, AWS_DEFAULT_REGION, and credentials (or AWS_ENDPOINT for R2/MinIO).".to_owned(),
                ),
            },
        },
        other => DiagnosticCheck {
            id: "storage",
            label: "File Storage",
            status: CheckStatus::Pass,
            message: format!("Using filesystem disk `{other}`."),
            hint: None,
        },
    }
}

fn check_mail(is_prod: bool, default_mailer: &str, smtp: &Smtp) -> DiagnosticCheck {
    if is_prod && default_mailer == "log" {
        return DiagnosticCheck {
            id: "mail",
            label: "Transactional Mail",
            status: CheckStatus::Warn,
            message: "MAIL_MAILER=log writes emails to logs instead of delivering QR passes and recovery links."
                .to_owned(),
            hint: Some("Configure MAIL_MAILER=smtp, resend, or ses for production email delivery.".to_owned()),
        };
    }

    if default_mailer == "smtp" {
        let host = smtp.host.trim();
        if host.is_empty() {
            return DiagnosticCheck {
                id: "mail",
                label: "Transactional Mail",
                status: CheckStatus::Fail,
                message: "MAIL_MAILER=smtp is selected, but MAIL_HOST is empty.".to_owned(),
                hint: Some("Set MAIL_HOST, MAIL_PORT, and optional SMTP credentials.".to_owned()),
            };
        }
        if is_prod && (host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost")) {
            return DiagnosticCheck {
                id: "mail",
                label: "Transactional Mail",
                status: CheckStatus::Warn,
                message: format!("MAIL_MAILER=smtp points to local host `{host}` in production."),
                hint: Some("Verify a local mail relay is running or set MAIL_HOST to your SMTP provider.".to_owned()),
            };
        }
    }

    DiagnosticCheck {
        id: "mail",
        label: "Transactional Mail",
        status: CheckStatus::Pass,
        message: format!("MAIL_MAILER={default_mailer}"),
        hint: None,
    }
}

fn check_queue_worker(is_prod: bool, queue: &laravel::config::queue::Queue, ticketing: &Ticketing) -> DiagnosticCheck {
    if is_prod && !queue_needs_worker(queue) {
        return DiagnosticCheck {
            id: "queue_worker",
            label: "Queue & Scheduler",
            status: CheckStatus::Warn,
            message: format!(
                "QUEUE_CONNECTION={} runs broadcasts/webhooks inline; use database or redis in production.",
                queue.default
            ),
            hint: Some("Set QUEUE_CONNECTION=database (single-container) or redis.".to_owned()),
        };
    }

    if is_prod && !ticketing.embedded_worker {
        return DiagnosticCheck {
            id: "queue_worker",
            label: "Queue & Scheduler",
            status: CheckStatus::Pass,
            message: format!(
                "QUEUE_CONNECTION={} with embedded worker disabled (external `queue:work` and `schedule:work` expected).",
                queue.default
            ),
            hint: None,
        };
    }

    let scheduler_state = if ticketing.embedded_scheduler_enabled() {
        "active"
    } else {
        "disabled"
    };
    DiagnosticCheck {
        id: "queue_worker",
        label: "Queue & Scheduler",
        status: CheckStatus::Pass,
        message: format!(
            "QUEUE_CONNECTION={} (embedded worker active, scheduler {scheduler_state}).",
            queue.default
        ),
        hint: None,
    }
}

fn check_sandbox_and_proxies(is_prod: bool, ticketing: &Ticketing) -> DiagnosticCheck {
    if is_prod && ticketing.enable_sandbox_payments {
        return DiagnosticCheck {
            id: "sandbox_and_proxies",
            label: "Production Guardrails",
            status: CheckStatus::Warn,
            message: "TICKET_ENABLE_SANDBOX_PAYMENTS=true is ignored in production; set it to false in .env."
                .to_owned(),
            hint: Some("Set TICKET_ENABLE_SANDBOX_PAYMENTS=false.".to_owned()),
        };
    }

    let has_trusted_proxy = ticketing.trusted_proxies.iter().any(|entry| !entry.trim().is_empty());
    if is_prod && !has_trusted_proxy {
        return DiagnosticCheck {
            id: "sandbox_and_proxies",
            label: "Production Guardrails",
            status: CheckStatus::Warn,
            message: "TRUSTED_PROXIES is empty; set your reverse proxy CIDR if deployed behind Caddy/nginx/Cloudflare so rate limits see real client IPs."
                .to_owned(),
            hint: Some("Example: TRUSTED_PROXIES=10.0.0.0/8,172.16.0.0/12,192.168.0.0/16".to_owned()),
        };
    }

    DiagnosticCheck {
        id: "sandbox_and_proxies",
        label: "Production Guardrails",
        status: CheckStatus::Pass,
        message: "Sandbox disabled and trusted proxy setting configured.".to_owned(),
        hint: None,
    }
}

async fn check_admin_account() -> DiagnosticCheck {
    match User::query().filter(User::is_admin.eq(true)).count().await {
        Ok(0) => DiagnosticCheck {
            id: "admin_account",
            label: "Admin Account",
            status: CheckStatus::Warn,
            message: "No admin account found yet.".to_owned(),
            hint: Some(
                "Register at /register then run ./ticketrs users:make-admin <email>, or run ./ticketrs users:create \"Admin\" admin@example.com --admin"
                    .to_owned(),
            ),
        },
        Ok(count) => DiagnosticCheck {
            id: "admin_account",
            label: "Admin Account",
            status: CheckStatus::Pass,
            message: format!("{count} admin account(s) configured."),
            hint: None,
        },
        Err(error) => DiagnosticCheck {
            id: "admin_account",
            label: "Admin Account",
            status: CheckStatus::Warn,
            message: format!("Could not check admin accounts (have migrations run?): {error}"),
            hint: Some("Run ./ticketrs migrate --force.".to_owned()),
        },
    }
}

fn check_wallet_passes(apple: &AppleWallet, google: &GoogleWallet) -> DiagnosticCheck {
    let mut warnings = Vec::new();
    let mut enabled = Vec::new();

    if apple.is_partially_configured() {
        warnings.push("Apple Wallet is partially configured (set PASS_TYPE_ID, TEAM_ID, CERT, KEY, and WWDR_CERT).");
    } else if apple.is_configured() {
        match wallet::validate_apple_config(apple) {
            Ok(()) => enabled.push("Apple Wallet"),
            Err(error) => return DiagnosticCheck {
                id: "wallet_passes",
                label: "Wallet Passes",
                status: CheckStatus::Warn,
                message: format!("Apple Wallet credentials could not be validated: {error}"),
                hint: Some(
                    "Verify APPLE_WALLET_CERT_PEM/PATH, APPLE_WALLET_KEY_PEM/PATH, and APPLE_WALLET_WWDR_CERT_PEM/PATH."
                        .to_owned(),
                ),
            },
        }
    }

    if google.is_partially_configured() {
        warnings.push(
            "Google Wallet is partially configured (set ISSUER_ID plus SERVICE_ACCOUNT_EMAIL/PRIVATE_KEY or JSON_PATH).",
        );
    } else if google.is_configured() {
        match wallet::validate_google_config(google) {
            Ok(()) => enabled.push("Google Wallet"),
            Err(error) => {
                return DiagnosticCheck {
                    id: "wallet_passes",
                    label: "Wallet Passes",
                    status: CheckStatus::Warn,
                    message: format!("Google Wallet credentials could not be validated: {error}"),
                    hint: Some(
                        "Verify GOOGLE_WALLET_ISSUER_ID and service account credentials (inline PEM or JSON path)."
                            .to_owned(),
                    ),
                };
            }
        }
    }

    if !warnings.is_empty() {
        return DiagnosticCheck {
            id: "wallet_passes",
            label: "Wallet Passes",
            status: CheckStatus::Warn,
            message: warnings.join(" "),
            hint: Some("Complete or unset optional APPLE_WALLET_* / GOOGLE_WALLET_* environment variables.".to_owned()),
        };
    }

    if enabled.is_empty() {
        DiagnosticCheck {
            id: "wallet_passes",
            label: "Wallet Passes",
            status: CheckStatus::Pass,
            message: "Optional (not configured).".to_owned(),
            hint: None,
        }
    } else {
        DiagnosticCheck {
            id: "wallet_passes",
            label: "Wallet Passes",
            status: CheckStatus::Pass,
            message: format!("Enabled: {}.", enabled.join(", ")),
            hint: None,
        }
    }
}
