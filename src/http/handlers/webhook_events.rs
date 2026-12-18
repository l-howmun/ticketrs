use hmac::{Hmac, KeyInit, Mac};
use laravel::config::Section;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;
use sha2::Sha256;

use crate::actions::orders::{self, WebhookOutcome};
use crate::config::ticketing::{MIN_WEBHOOK_SECRET_LENGTH, Ticketing};
use crate::models::{Event, Order, User};
use crate::services::ticket_signer::constant_time_eq;

#[laravel::input]
#[validate(anyone)]
pub struct PaymentWebhookPayload {
    #[validate(required, max_length(128))]
    pub idempotency_key: String,
    #[validate(required, max_length(32))]
    pub order_reference: String,
    #[validate(required, one_of(["paid", "succeeded", "1", "failed", "cancelled", "3"]))]
    pub status: String,
    #[validate(max_length(128))]
    pub provider_ref: Option<String>,
    /// Amount actually charged, in the currency's minor unit. Required for successful payments.
    #[validate(min_value(0))]
    pub amount_sen: Option<i64>,
    #[validate(max_length(8))]
    pub currency: Option<String>,
}

/// How a webhook proves it knows a secret: an HMAC-SHA256 of the raw body, or the secret itself.
struct Credentials {
    signature: Option<Vec<u8>>,
    secret: Option<String>,
    body: Vec<u8>,
}

impl Credentials {
    fn from_request(request: &Request) -> Self {
        let signature = request
            .header("x-webhook-signature")
            .map(str::trim)
            .map(|value| value.strip_prefix("sha256=").unwrap_or(value))
            .and_then(|hex_value| hex::decode(hex_value).ok());

        let secret = request
            .header("x-webhook-secret")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);

        let body = request.content().map(|bytes| bytes.to_vec()).unwrap_or_default();

        Self {
            signature,
            secret,
            body,
        }
    }

    fn is_empty(&self) -> bool {
        self.signature.is_none() && self.secret.is_none()
    }

    fn match_secret(&self, expected: &str, require_signature: bool) -> bool {
        let expected = expected.trim();

        // Fail closed on short secrets: they could be brute-forced through this endpoint.
        if expected.chars().count() < MIN_WEBHOOK_SECRET_LENGTH {
            return false;
        }

        if let Some(signature) = &self.signature {
            let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(expected.as_bytes()) else {
                return false;
            };
            mac.update(&self.body);

            if constant_time_eq(&mac.finalize().into_bytes(), signature) {
                return true;
            }
        }

        !require_signature
            && self
                .secret
                .as_deref()
                .is_some_and(|provided| constant_time_eq(provided.as_bytes(), expected.as_bytes()))
    }
}

pub async fn store(
    Params(provider): Params<String>,
    ticketing: Section<Ticketing>,
    input: ValidRequest<PaymentWebhookPayload>,
) -> laravel::Result<(StatusCode, Json<serde_json::Value>)> {
    let (form, request) = input.into_parts();
    let credentials = Credentials::from_request(&request);
    let require_signature = ticketing.webhook_require_signature;

    if credentials.is_empty() {
        return Ok(unauthorized());
    }

    let global_authorized = ticketing
        .webhook_secret
        .as_deref()
        .is_some_and(|expected| credentials.match_secret(expected, require_signature));

    let Some(order) = Order::first_where(Order::reference.eq(&form.order_reference)).await? else {
        if global_authorized {
            return Ok(order_not_found(&form.order_reference));
        }

        return Ok(unauthorized());
    };

    let event = Event::find_or_fail(order.event_id).await?;

    let authorized = global_authorized || owner_authorized(&event, &credentials, require_signature).await?;

    if !authorized {
        return Ok(unauthorized());
    }

    // Never let webhooks mark free or manual bank-QR events as paid.
    if matches!(event.payment_provider.as_str(), "free" | "manual_qr") {
        return Ok((
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "webhooks_disabled_for_provider" })),
        ));
    }

    let provider_allowed = if event.payment_provider == "sandbox" {
        ticketing.sandbox_enabled() && provider == "sandbox"
    } else {
        provider == event.payment_provider
    };

    if !provider_allowed {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "provider_mismatch" })),
        ));
    }

    if matches!(form.status.as_str(), "paid" | "succeeded" | "1") {
        if form.amount_sen != Some(order.total_sen) {
            return Ok((
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({
                    "error": "amount_mismatch",
                    "message": "amount_sen must equal the order total.",
                })),
            ));
        }

        if form
            .currency
            .as_deref()
            .is_some_and(|currency| !currency.eq_ignore_ascii_case(&event.currency))
        {
            return Ok((
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({ "error": "currency_mismatch" })),
            ));
        }
    }

    let provider_ref = form
        .provider_ref
        .clone()
        .unwrap_or_else(|| format!("{}-{}", provider.to_uppercase(), form.idempotency_key));

    let raw_payload = json!({
        "idempotency_key": form.idempotency_key,
        "order_reference": form.order_reference,
        "status": form.status,
        "provider_ref": provider_ref,
        "amount_sen": form.amount_sen,
        "currency": form.currency,
    })
    .to_string();

    let outcome = orders::process_payment_webhook(
        &provider,
        &form.idempotency_key,
        &form.order_reference,
        &form.status,
        &provider_ref,
        &raw_payload,
    )
    .await?;

    let (status, outcome_name) = match outcome {
        WebhookOutcome::Processed => (StatusCode::OK, "processed"),
        WebhookOutcome::Duplicate => (StatusCode::OK, "duplicate"),
        WebhookOutcome::OrderNotFound => return Ok(order_not_found(&form.order_reference)),
        WebhookOutcome::NeedsRefund => (StatusCode::CONFLICT, "needs_refund"),
    };

    Ok((
        status,
        Json(json!({
            "outcome": outcome_name,
            "order_reference": form.order_reference,
        })),
    ))
}

async fn owner_authorized(event: &Event, credentials: &Credentials, require_signature: bool) -> laravel::Result<bool> {
    let Some(owner_id) = event.user_id else {
        return Ok(false);
    };

    Ok(User::find(owner_id)
        .await?
        .and_then(|owner| owner.payment_gateway_secret)
        .is_some_and(|secret| credentials.match_secret(&secret, require_signature)))
}

fn unauthorized() -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "invalid_webhook_secret" })),
    )
}

fn order_not_found(reference: &str) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::NOT_FOUND,
        Json(json!({
            "outcome": "order_not_found",
            "order_reference": reference,
        })),
    )
}
