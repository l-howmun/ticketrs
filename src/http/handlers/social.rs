use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::config::Section;
use laravel::db;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::config::ticketing::Ticketing;
use crate::http::handlers::{auth as auth_handlers, dashboard};
use crate::models::User;

pub async fn redirect(Params(provider): Params<Provider>) -> laravel::Result<Redirect> {
    social::redirect(provider)
}

pub async fn callback(
    Params(provider): Params<Provider>,
    ticketing: Section<Ticketing>,
    auth: Auth<User>,
) -> laravel::Result<Redirect> {
    let profile = match social::user(provider).await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => {
            return Ok(redirect!(auth_handlers::show_login).with("status", "Sign-in was cancelled."));
        }
        Err(error) => return Err(error.into()),
    };

    let Some(user) = find_or_create_user(&profile, &ticketing).await? else {
        return Ok(redirect!(auth_handlers::show_login).with(
            "status",
            "Could not sign in — either registration is disabled or the provider did not confirm your email.",
        ));
    };

    auth.login(&user).remember(true).with_two_factor().await?;
    let toast = if user.can_publish_events(&ticketing) {
        format!("Signed in as {}.", user.name)
    } else {
        format!(
            "Signed in as {}. Your organizer account is pending admin approval — you can save drafts in the meantime.",
            user.name
        )
    };
    inertia::flash("toast", toast)?;

    Ok(Redirect::intended(dashboard::index, ()))
}

async fn find_or_create_user(profile: &social::User, ticketing: &Ticketing) -> laravel::Result<Option<User>> {
    if let Some(linked) =
        User::first_where(User::provider.eq(&profile.provider) & User::provider_id.eq(&profile.id)).await?
    {
        return Ok(Some(linked));
    }

    let Some(email) = profile.verified_email() else {
        return Ok(None);
    };

    if let Some(mut user) = User::first_where(User::email.eq(email)).await? {
        // Clear any unverified password and overwrite OAuth link to prevent pre-hijacking account takeover.
        if user.email_verified_at.is_none() {
            update!(user {
                password: None::<laravel::hash::PasswordHash>,
                email_verified_at: laravel::now(),
                provider: Some(profile.provider.clone()),
                provider_id: Some(profile.id.clone()),
                avatar: profile.avatar.clone(),
            })
            .await?;
        } else if user.provider.is_none() {
            update!(user {
                provider: Some(profile.provider.clone()),
                provider_id: Some(profile.id.clone()),
                avatar: profile.avatar.clone(),
            })
            .await?;
        }

        return Ok(Some(user));
    }

    if !ticketing.allow_registration {
        return Ok(None);
    }

    let user = db::transaction(async |_tx| {
        let is_admin = ticketing.first_user_is_admin && !User::query().exists().await?;
        let is_approved_organizer = is_admin || !ticketing.require_organizer_approval;

        create!(User {
            name: profile.name.as_deref().unwrap_or(email).to_owned(),
            email: email.to_owned(),
            email_verified_at: laravel::now(),
            password: None::<laravel::hash::PasswordHash>,
            provider: Some(profile.provider.clone()),
            provider_id: Some(profile.id.clone()),
            avatar: profile.avatar.clone(),
            is_admin,
            is_approved_organizer,
        })
        .await
    })
    .await?;

    Ok(Some(user))
}
