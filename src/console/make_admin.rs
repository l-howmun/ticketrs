use laravel::console::{Console, command};
use laravel::model::update;

use crate::models::User;

/// Grant (or with --revoke, remove) admin rights for an existing account.
#[command("users:make-admin")]
async fn make_admin(
    /// The email address of the account.
    email: String,
    /// Remove admin rights instead of granting them.
    #[arg(long)]
    revoke: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let email = email.trim().to_lowercase();

    let Some(mut user) = User::first_where(User::email.eq(&email)).await? else {
        console.error(format!(
            "No account found for `{email}`. Register it first, then run this again."
        ));

        return Ok(1);
    };

    let is_admin = !revoke;
    update!(user { is_admin }).await?;
    crate::support::custom_domains::forget_domain(user.organizer_custom_domain.as_deref()).await;

    if is_admin {
        console.success(format!("`{email}` is now an admin."));
    } else {
        console.success(format!("`{email}` is no longer an admin."));
    }

    Ok(0)
}
