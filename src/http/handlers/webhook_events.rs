use laravel::config::Section;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::orders::{self, WebhookOutcome};
use crate::config::ticketing::Ticketing;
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
}

pub async fn store(
    Params(provider): Params<String>,
    ticketing: Section<Ticketing>,
    input: ValidRequest<PaymentWebhookPayload>,
) -> laravel::Result<(StatusCode, Json<serde_json::Value>)> {
    let (form, request) = input.into_parts();

    // Fail closed: every webhook must present a non-empty shared secret.
    let Some(provided_secret) = request
        .header("x-webhook-secret")
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Ok((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "invalid_webhook_secret" })),
        ));
    };

    let global_authorized = ticketing
        .webhook_secret
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some_and(|expected| constant_time_eq(provided_secret.as_bytes(), expected.as_bytes()));

    let Some(order) = Order::first_where(Order::reference.eq(&form.order_reference)).await? else {
        if global_authorized {
            return Ok((
                StatusCode::NOT_FOUND,
                Json(json!({
                    "outcome": "order_not_found",
                    "order_reference": form.order_reference,
                })),
            ));
        }

        return Ok((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "invalid_webhook_secret" })),
        ));
    };

    let event = Event::find_or_fail(order.event_id).await?;

    let owner_authorized = if global_authorized {
        true
    } else if let Some(owner_id) = event.user_id {
        User::find(owner_id)
            .await?
            .and_then(|owner| owner.payment_gateway_secret)
            .is_some_and(|secret| {
                let expected = secret.trim();
                !expected.is_empty() && constant_time_eq(provided_secret.as_bytes(), expected.as_bytes())
            })
    } else {
        false
    };

    if !owner_authorized {
        return Ok((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "invalid_webhook_secret" })),
        ));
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

    let provider_ref = form
        .provider_ref
        .clone()
        .unwrap_or_else(|| format!("{}-{}", provider.to_uppercase(), form.idempotency_key));

    let raw_payload = json!({
        "idempotency_key": form.idempotency_key,
        "order_reference": form.order_reference,
        "status": form.status,
        "provider_ref": provider_ref,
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

    match outcome {
        WebhookOutcome::Processed => Ok((
            StatusCode::OK,
            Json(json!({
                "outcome": "processed",
                "order_reference": form.order_reference,
            })),
        )),
        WebhookOutcome::Duplicate => Ok((
            StatusCode::OK,
            Json(json!({
                "outcome": "duplicate",
                "order_reference": form.order_reference,
            })),
        )),
        WebhookOutcome::OrderNotFound => Ok((
            StatusCode::NOT_FOUND,
            Json(json!({
                "outcome": "order_not_found",
                "order_reference": form.order_reference,
            })),
        )),
    }
}
