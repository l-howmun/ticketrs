use laravel::auth::{Auth, Authenticated};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPasswordInput {
    #[validate(required)]
    pub password: Password,
}

#[laravel::auth::page(confirm_password)]
pub async fn show(Authenticated(user): Authenticated<User>) -> Page {
    inertia::render(
        "Auth/ConfirmPassword",
        props! {
            hasPassword => user.password.is_some(),
        },
    )
}

pub async fn store(auth: Auth<User>, Valid(form): Valid<ConfirmPasswordInput>) -> laravel::Result<Redirect> {
    auth.confirm_password(&form.password).await?;

    Ok(Redirect::intended(dashboard::index, ()))
}
