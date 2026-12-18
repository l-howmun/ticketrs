use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::config::ticketing::MIN_WEBHOOK_SECRET_LENGTH;

use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePaymentSettings {
    #[validate(required, one_of(["free", "manual_qr", "sandbox", "toyyibpay", "billplz", "stripe"]))]
    pub default_payment_provider: String,
    #[validate(max_length(1000))]
    pub payment_instructions: Option<String>,
    #[validate(max_length(500))]
    pub payment_gateway_secret: Option<String>,
    #[serde(default)]
    pub clear_gateway_secret: bool,
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdatePaymentSettings>,
) -> laravel::Result<Redirect> {
    let new_secret = form
        .payment_gateway_secret
        .as_deref()
        .map(str::trim)
        .filter(|secret| !secret.is_empty())
        .map(str::to_owned);

    if !form.clear_gateway_secret
        && new_secret
            .as_ref()
            .is_some_and(|secret| secret.chars().count() < MIN_WEBHOOK_SECRET_LENGTH)
    {
        invalid!(payment_gateway_secret => format!(
            "The webhook secret must be at least {MIN_WEBHOOK_SECRET_LENGTH} characters. Generate one with `openssl rand -hex 32`."
        ));
    }

    update!(user {
        default_payment_provider: form.default_payment_provider,
        payment_instructions: form.payment_instructions,
    })
    .await?;

    if form.clear_gateway_secret {
        update!(user {
            payment_gateway_secret: None::<String>,
        })
        .await?;
    } else if let Some(secret) = new_secret {
        update!(user {
            payment_gateway_secret: Some(secret),
        })
        .await?;
    }

    inertia::flash(
        "toast",
        "Organizer payment defaults saved (gateway secret encrypted at rest).",
    )?;

    Ok(redirect!(dashboard::index))
}
