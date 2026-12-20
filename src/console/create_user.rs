use laravel::console::{Console, command};
use laravel::model::create;
use laravel::time::Timestamp;

use crate::models::User;

/// Create a verified organizer (or --admin) account directly from the CLI.
#[command("users:create")]
async fn create_user(
    /// Display name for the account.
    name: String,
    /// Email address for the account.
    email: String,
    /// Plain-text password (omit to be prompted interactively).
    #[arg(long)]
    password: Option<String>,
    /// Grant site-wide admin rights to the new account.
    #[arg(long)]
    admin: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let name = name.trim();
    let email = email.trim().to_lowercase();

    let valid_email = email.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
    });

    if name.is_empty() || !valid_email {
        console.error("Provide a valid display name and email address.");
        return Ok(1);
    }

    if User::first_where(User::email.eq(&email)).await?.is_some() {
        console.error(format!("An account already exists for `{email}`."));
        return Ok(1);
    }

    let password = match password {
        Some(value) => value,
        None if console.is_interactive() => {
            console
                .password("Password (min 12 chars, upper/lower/number/symbol)")
                .required(true)
                .await?
        }
        None => {
            console.error("Password is required in non-interactive mode. Pass `--password <value>`.");
            return Ok(1);
        }
    };

    if let Some(reason) = validate_cli_password(&password) {
        console.error(reason);
        return Ok(1);
    }

    let now_ts: Timestamp = laravel::now().timestamp();
    create!(User {
        name,
        email: &email,
        password: &password,
        email_verified_at: Some(now_ts),
        is_admin: admin,
    })
    .await?;

    if admin {
        console.success(format!("Created admin account `{email}`."));
    } else {
        console.success(format!("Created organizer account `{email}`."));
    }

    Ok(0)
}

pub(crate) fn validate_cli_password(password: &str) -> Option<&'static str> {
    if password.chars().count() < 12 {
        return Some("Password must be at least 12 characters long.");
    }
    if password.len() > 72 {
        return Some("Password must be 72 bytes or fewer (bcrypt limit).");
    }
    let has_lower = password.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = password.chars().any(|c| c.is_ascii_uppercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    let has_symbol = password.chars().any(|c| !c.is_ascii_alphanumeric());

    if !(has_lower && has_upper && has_digit && has_symbol) {
        return Some("Password must contain uppercase, lowercase, number, and symbol characters.");
    }

    None
}
