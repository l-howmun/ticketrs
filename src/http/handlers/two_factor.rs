use laravel::auth::{Authenticated, TwoFactor};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{auth, dashboard};
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ChallengeInput {
    #[validate(required)]
    pub code: Password,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmTwoFactorInput {
    #[validate(required)]
    pub code: Password,
}

#[laravel::auth::page(two_factor_challenge)]
pub async fn show_challenge(two_factor: TwoFactor<User>) -> laravel::Result<Response> {
    if two_factor.challenged_user().await?.is_none() {
        return Ok(redirect!(auth::show_login).into_response());
    }

    Ok(inertia::render("Auth/TwoFactorChallenge", props! {}).into_response())
}

pub async fn challenge(two_factor: TwoFactor<User>, Valid(form): Valid<ChallengeInput>) -> laravel::Result<Redirect> {
    two_factor.challenge(&form.code).await?;

    Ok(Redirect::intended(dashboard::index, ()))
}

pub async fn show(Authenticated(user): Authenticated<User>, two_factor: TwoFactor<User>) -> laravel::Result<Page> {
    let setup = match two_factor.pending()? {
        Some(setup) => Some(json!({
            "qrCode": setup.qr_code_svg()?,
            "key": setup.secret(),
        })),
        None => None,
    };

    let recovery_codes = user.two_factor.as_ref().map(|credentials| credentials.recovery_codes());

    Ok(inertia::render(
        "Dashboard/TwoFactor",
        props! {
            enabled => user.has_two_factor(),
            hasPassword => user.password.is_some(),
            setup,
            recoveryCodes => recovery_codes,
        },
    )
    .encrypt_history(true))
}

pub async fn enable(two_factor: TwoFactor<User>) -> laravel::Result<Redirect> {
    two_factor.enable().await?;

    inertia::flash(
        "toast",
        "Scan the QR code with your authenticator app and enter the 6-digit code to finish setup.",
    )?;

    Ok(redirect!(show))
}

pub async fn confirm(
    two_factor: TwoFactor<User>,
    Valid(form): Valid<ConfirmTwoFactorInput>,
) -> laravel::Result<Redirect> {
    two_factor.confirm(&form.code).await?;

    inertia::flash(
        "toast",
        "Two-factor authentication enabled! Save your recovery codes somewhere safe.",
    )?;

    Ok(redirect!(show))
}

pub async fn regenerate_recovery_codes(two_factor: TwoFactor<User>) -> laravel::Result<Redirect> {
    two_factor.regenerate_recovery_codes().await?;

    inertia::flash(
        "toast",
        "New recovery codes generated. Previous codes are no longer valid.",
    )?;

    Ok(redirect!(show))
}

pub async fn disable(two_factor: TwoFactor<User>) -> laravel::Result<Redirect> {
    two_factor.disable().await?;

    inertia::flash("toast", "Two-factor authentication disabled.")?;

    Ok(redirect!(show))
}
