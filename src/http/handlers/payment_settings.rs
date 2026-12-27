use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::config::ticketing::MIN_WEBHOOK_SECRET_LENGTH;
use crate::http::handlers::dashboard;
use crate::models::User;
use crate::services::stripe;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePaymentSettings {
    #[validate(required, one_of(["free", "manual_qr", "sandbox", "toyyibpay", "billplz", "hitpay", "stripe"]))]
    pub default_payment_provider: String,
    #[validate(max_length(1000))]
    pub payment_instructions: Option<String>,
    #[validate(max_length(500))]
    pub payment_gateway_secret: Option<String>,
    #[serde(default)]
    pub clear_gateway_secret: bool,
    #[validate(max_length(500))]
    pub stripe_secret_key: Option<String>,
    #[serde(default)]
    pub clear_stripe_secret_key: bool,
    #[validate(max_length(500))]
    pub stripe_webhook_secret: Option<String>,
    #[serde(default)]
    pub clear_stripe_webhook_secret: bool,
    #[validate(max_length(500))]
    pub toyyibpay_secret_key: Option<String>,
    #[serde(default)]
    pub clear_toyyibpay_secret_key: bool,
    #[validate(max_length(64))]
    pub toyyibpay_category_code: Option<String>,
    #[serde(default)]
    pub toyyibpay_sandbox: bool,
    #[validate(max_length(500))]
    pub billplz_api_key: Option<String>,
    #[serde(default)]
    pub clear_billplz_api_key: bool,
    #[validate(max_length(64))]
    pub billplz_collection_id: Option<String>,
    #[validate(max_length(500))]
    pub billplz_x_signature_key: Option<String>,
    #[serde(default)]
    pub clear_billplz_x_signature_key: bool,
    #[serde(default)]
    pub billplz_sandbox: bool,
    #[validate(max_length(500))]
    pub hitpay_api_key: Option<String>,
    #[serde(default)]
    pub clear_hitpay_api_key: bool,
    #[validate(max_length(500))]
    pub hitpay_webhook_salt: Option<String>,
    #[serde(default)]
    pub clear_hitpay_webhook_salt: bool,
    #[serde(default)]
    pub hitpay_sandbox: bool,
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdatePaymentSettings>,
) -> laravel::Result<Redirect> {
    let new_secret = trimmed_non_empty(form.payment_gateway_secret.as_deref());
    let new_stripe_key = trimmed_non_empty(form.stripe_secret_key.as_deref());
    let new_stripe_webhook_secret = trimmed_non_empty(form.stripe_webhook_secret.as_deref());
    let new_toyyibpay_secret = trimmed_non_empty(form.toyyibpay_secret_key.as_deref());
    let toyyibpay_category_code = trimmed_non_empty(form.toyyibpay_category_code.as_deref());
    let new_billplz_api_key = trimmed_non_empty(form.billplz_api_key.as_deref());
    let billplz_collection_id = trimmed_non_empty(form.billplz_collection_id.as_deref());
    let new_billplz_x_signature = trimmed_non_empty(form.billplz_x_signature_key.as_deref());
    let new_hitpay_api_key = trimmed_non_empty(form.hitpay_api_key.as_deref());
    let new_hitpay_webhook_salt = trimmed_non_empty(form.hitpay_webhook_salt.as_deref());

    if !form.clear_gateway_secret
        && new_secret
            .as_ref()
            .is_some_and(|secret| secret.chars().count() < MIN_WEBHOOK_SECRET_LENGTH)
    {
        invalid!(payment_gateway_secret => format!(
            "The webhook secret must be at least {MIN_WEBHOOK_SECRET_LENGTH} characters. Generate one with `openssl rand -hex 32`."
        ));
    }

    if !form.clear_stripe_secret_key
        && new_stripe_key
            .as_ref()
            .is_some_and(|key| !stripe::is_valid_secret_key(key))
    {
        invalid!(stripe_secret_key => "Stripe secret keys must start with `sk_test_`, `sk_live_`, or `rk_`.");
    }

    if !form.clear_stripe_webhook_secret
        && new_stripe_webhook_secret
            .as_ref()
            .is_some_and(|secret| !stripe::is_valid_webhook_secret(secret))
    {
        invalid!(stripe_webhook_secret => "Stripe webhook signing secrets must start with `whsec_`.");
    }

    update!(user {
        default_payment_provider: form.default_payment_provider,
        payment_instructions: form.payment_instructions,
        toyyibpay_category_code,
        toyyibpay_sandbox: form.toyyibpay_sandbox,
        billplz_collection_id,
        billplz_sandbox: form.billplz_sandbox,
        hitpay_sandbox: form.hitpay_sandbox,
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

    if form.clear_stripe_secret_key {
        update!(user {
            stripe_secret_key: None::<String>,
        })
        .await?;
    } else if let Some(key) = new_stripe_key {
        update!(user {
            stripe_secret_key: Some(key),
        })
        .await?;
    }

    if form.clear_stripe_webhook_secret {
        update!(user {
            stripe_webhook_secret: None::<String>,
        })
        .await?;
    } else if let Some(secret) = new_stripe_webhook_secret {
        update!(user {
            stripe_webhook_secret: Some(secret),
        })
        .await?;
    }

    if form.clear_toyyibpay_secret_key {
        update!(user {
            toyyibpay_secret_key: None::<String>,
        })
        .await?;
    } else if let Some(secret) = new_toyyibpay_secret {
        update!(user {
            toyyibpay_secret_key: Some(secret),
        })
        .await?;
    }

    if form.clear_billplz_api_key {
        update!(user {
            billplz_api_key: None::<String>,
        })
        .await?;
    } else if let Some(key) = new_billplz_api_key {
        update!(user {
            billplz_api_key: Some(key),
        })
        .await?;
    }

    if form.clear_billplz_x_signature_key {
        update!(user {
            billplz_x_signature_key: None::<String>,
        })
        .await?;
    } else if let Some(sig) = new_billplz_x_signature {
        update!(user {
            billplz_x_signature_key: Some(sig),
        })
        .await?;
    }

    if form.clear_hitpay_api_key {
        update!(user {
            hitpay_api_key: None::<String>,
        })
        .await?;
    } else if let Some(key) = new_hitpay_api_key {
        update!(user {
            hitpay_api_key: Some(key),
        })
        .await?;
    }

    if form.clear_hitpay_webhook_salt {
        update!(user {
            hitpay_webhook_salt: None::<String>,
        })
        .await?;
    } else if let Some(salt) = new_hitpay_webhook_salt {
        update!(user {
            hitpay_webhook_salt: Some(salt),
        })
        .await?;
    }

    inertia::flash(
        "toast",
        "Organizer payment defaults saved (gateway secrets encrypted at rest).",
    )?;

    Ok(redirect!(dashboard::index))
}

fn trimmed_non_empty(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|secret| !secret.is_empty())
        .map(str::to_owned)
}
