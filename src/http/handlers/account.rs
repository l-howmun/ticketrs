use laravel::auth::Authenticated;
use laravel::hash::{self, Password};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProfileInput {
    #[validate(required, max_length(120))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub email: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePasswordInput {
    pub current_password: Option<Password>,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> Page {
    inertia::render(
        "Dashboard/Account",
        props! {
            profile => json!({
                "name": user.name,
                "email": user.email,
                "hasPassword": user.password.is_some(),
                "provider": user.provider,
                "isAdmin": user.is_admin,
            }),
        },
    )
}

pub async fn update_profile(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateProfileInput>,
) -> laravel::Result<Redirect> {
    let email = form.email.trim().to_lowercase();
    let email_taken = User::query()
        .filter(User::email.eq(&email) & User::id.ne(user.id))
        .exists()
        .await?;

    if email_taken {
        invalid!(email => "This email address is already in use.");
    }

    let email_changed = email != user.email.to_lowercase();
    if email_changed {
        update!(user {
            name: &form.name,
            email: &email,
            email_verified_at: None::<Timestamp>,
        })
        .await?;
    } else {
        update!(user { name: &form.name }).await?;
    }

    inertia::flash("toast", "Account profile updated.")?;

    Ok(redirect!(edit))
}

pub async fn update_password(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdatePasswordInput>,
) -> laravel::Result<Redirect> {
    if let Some(ref existing_hash) = user.password {
        let Some(ref provided) = form.current_password else {
            invalid!(current_password => "Enter your current password.");
        };

        if !hash::check(provided, existing_hash).await {
            invalid!(current_password => "Your current password is incorrect.");
        }
    }

    update!(user {
        password: &form.password,
    })
    .await?;

    inertia::flash("toast", "Password updated.")?;

    Ok(redirect!(edit))
}
