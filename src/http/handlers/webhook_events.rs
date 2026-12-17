use laravel::config::Section;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::orders::{self, WebhookOutcome};
use crate::config::ticketing::Ticketing;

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

    if let Some(expected_secret) = ticketing.webhook_secret.as_deref() {
        let provided = request.header("x-webhook-secret").unwrap_or_default();
        if provided != expected_secret {
            return Ok((
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "invalid_webhook_secret" })),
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
