use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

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
    } else if let Some(secret) = form.payment_gateway_secret
        && !secret.trim().is_empty()
    {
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
