use laravel::auth::Auth;
use laravel::config::Section;
use laravel::db;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page};
use laravel::model::create;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::Timestamp;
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
    let email = input.email.to_lowercase();
    let ip = input.request().ip_network();

    let pair_limit = Limit::per_minute(10);
    let ip_limit = Limit::per_minute(25);
    let email_limit = Limit::per_minute(15);

    let pair_key = format!("login:{email}|{ip}");
    let ip_key = format!("login_ip:{ip}");
    let email_key = format!("login_email:{email}");

    rate_limit::check(&pair_key, pair_limit).await??;
    rate_limit::check(&ip_key, ip_limit).await??;
    rate_limit::check(&email_key, email_limit).await??;

    if let Err(error) = auth
        .attempt(&input.email, &input.password)
        .remember(input.remember)
        .await
    {
        rate_limit::hit(&pair_key, pair_limit).await?;
        rate_limit::hit(&ip_key, ip_limit).await?;
        rate_limit::hit(&email_key, email_limit).await?;
        return Err(error);
    }

    rate_limit::clear(&pair_key).await?;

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

    // Leave email_verified_at unset until verified so unverified accounts cannot pre-hijack OAuth logins.
    let user = db::transaction(async |_tx| {
        let is_admin = ticketing.first_user_is_admin && !User::query().exists().await?;
        let is_approved_organizer = is_admin || !ticketing.require_organizer_approval;

        create!(User {
            name: &form.name,
            email: &form.email,
            password: &form.password,
            email_verified_at: None::<Timestamp>,
            is_admin,
            is_approved_organizer,
        })
        .await
    })
    .await?;

    auth.login(&user).remember(true).await?;

    let toast = if user.can_publish_events(&ticketing) {
        "Organizer account created! You're ready to host events."
    } else {
        "Account created! You can prepare draft events now — publishing unlocks once an admin approves your organizer account."
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(dashboard::index))
}

pub async fn logout(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Response> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(Redirect::to("/")
        .with_header("clear-site-data", "\"cookies\", \"storage\", \"cache\"")
        .into_response())
}
