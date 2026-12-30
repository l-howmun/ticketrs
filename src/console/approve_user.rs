use laravel::console::{Console, command};
use laravel::model::update;

use crate::models::User;

/// Approve (or with --revoke, pause) an organizer account for publishing events on moderated hubs.
#[command("users:approve")]
async fn approve_user(
    /// The email address of the organizer account.
    email: String,
    /// Revoke organizer publishing approval instead of granting it.
    #[arg(long)]
    revoke: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let email = email.trim().to_lowercase();

    let Some(mut user) = User::first_where(User::email.eq(&email)).await? else {
        console.error(format!("No account found for `{email}`."));
        return Ok(1);
    };

    if revoke && user.is_admin {
        console.error("Cannot revoke organizer publishing approval for an admin account.");
        return Ok(1);
    }

    let is_approved_organizer = !revoke;
    update!(user { is_approved_organizer }).await?;
    crate::support::custom_domains::forget_domain(user.organizer_custom_domain.as_deref()).await;

    if is_approved_organizer {
        console.success(format!("`{email}` is now approved to publish events."));
    } else {
        console.success(format!("Publishing approval revoked for `{email}`."));
    }

    Ok(0)
}
