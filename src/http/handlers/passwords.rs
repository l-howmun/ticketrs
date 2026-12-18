use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::auth;
use crate::models::User;

pub const FORGOT_PASSWORD_STATUS: &str = "If that email has an account, we've sent it a password reset link.";
pub const PASSWORD_RESET_STATUS: &str = "Your password has been reset. You can now sign in.";

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPasswordInput {
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPasswordInput {
    #[validate(required)]
    pub token: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub email: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

#[laravel::query]
pub struct ResetLinkQuery {
    #[default]
    pub email: String,
}

pub async fn show_forgot_password() -> Page {
    inertia::render("Auth/ForgotPassword", props! {})
}

pub async fn send_reset_link(
    passwords: Passwords<User>,
    Valid(form): Valid<ForgotPasswordInput>,
) -> laravel::Result<Redirect> {
    passwords.send_reset_link(&form.email).await?;

    Ok(redirect!(show_forgot_password).with("status", FORGOT_PASSWORD_STATUS))
}

#[laravel::auth::page(reset_password)]
pub async fn show_reset_password(
    passwords: Passwords<User>,
    Params(token): Params<String>,
    Query(ResetLinkQuery { email }): Query<ResetLinkQuery>,
) -> laravel::Result<Page> {
    let token_valid = !email.is_empty() && passwords.validate(&email, &token).await?.is_some();

    Ok(inertia::render(
        "Auth/ResetPassword",
        props! {
            token,
            email,
            tokenValid => token_valid,
        },
    ))
}

pub async fn reset_password(
    passwords: Passwords<User>,
    Valid(form): Valid<ResetPasswordInput>,
) -> laravel::Result<Redirect> {
    passwords.reset(&form.email, &form.token, &form.password).await?;

    Ok(redirect!(auth::show_login).with("status", PASSWORD_RESET_STATUS))
}
