use laravel::auth::Auth;
use laravel::config::Section;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page};
use laravel::model::create;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use crate::config::ticketing::Ticketing;
use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct LoginInput {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct RegisterInput {
    #[validate(required, max_length(120))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160), unique(User::email))]
    pub email: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

#[laravel::auth::page(login)]
pub async fn show_login() -> Page {
    inertia::render("Auth/Login", ())
}

pub async fn login(auth: Auth<User>, input: ValidRequest<LoginInput>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(10);
    let key = format!("login:{}|{}", input.email.to_lowercase(), input.request().ip());

    rate_limit::check(&key, limit).await??;

    if let Err(error) = auth
        .attempt(&input.email, &input.password)
        .remember(input.remember)
        .await
    {
        rate_limit::hit(&key, limit).await?;
        return Err(error);
    }

    rate_limit::clear(&key).await?;

    inertia::flash("toast", "Welcome back! Manage your events and payouts below.")?;

    Ok(Redirect::intended(dashboard::index, ()))
}

pub async fn show_register(ticketing: Section<Ticketing>) -> laravel::Result<Page> {
    laravel::abort_unless(ticketing.allow_registration, 403)?;

    Ok(inertia::render("Auth/Register", ()))
}

pub async fn register(
    ticketing: Section<Ticketing>,
    auth: Auth<User>,
    Valid(form): Valid<RegisterInput>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(ticketing.allow_registration, 403)?;

    let is_first_user = !User::query().exists().await?;

    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
        email_verified_at: laravel::now(),
        is_admin: is_first_user,
    })
    .await?;

    auth.login(&user).remember(true).await?;

    inertia::flash("toast", "Organizer account created! You're ready to host events.")?;

    Ok(redirect!(dashboard::index))
}

pub async fn logout(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(Redirect::to("/"))
}
