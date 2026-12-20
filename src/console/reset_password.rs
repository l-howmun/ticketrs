use laravel::console::{Console, command};
use laravel::model::update;

use crate::console::create_user::validate_cli_password;
use crate::models::User;

/// Reset an existing user's password directly from the CLI.
#[command("users:reset-password")]
async fn reset_password(
    /// Email address of the account.
    email: String,
    /// New plain-text password (omit to be prompted interactively).
    #[arg(long)]
    password: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let email = email.trim().to_lowercase();

    let Some(mut user) = User::first_where(User::email.eq(&email)).await? else {
        console.error(format!("No account found for `{email}`."));
        return Ok(1);
    };

    let password = match password {
        Some(value) => value,
        None if console.is_interactive() => {
            console
                .password("New password (min 12 chars, upper/lower/number/symbol)")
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

    update!(user { password: &password }).await?;

    console.success(format!("Password reset for `{email}`."));

    Ok(0)
}
