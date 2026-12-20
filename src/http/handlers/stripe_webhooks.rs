use std::collections::HashMap;

use laravel::config::Section;
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::json;

use crate::actions::orders::{self, WebhookOutcome};
use crate::config::services::Stripe;
use crate::models::{Event, Order};
use crate::services::stripe::{self, StripeSignature};

#[derive(Deserialize)]
struct StripeWebhookEvent {
    id: String,
    #[serde(rename = "type")]
    event_type: String,
    #[serde(default)]
    data: StripeEventData,
}

#[derive(Default, Deserialize)]
struct StripeEventData {
    #[serde(default)]
    object: StripeSessionObject,
}

#[derive(Default, Deserialize)]
struct StripeSessionObject {
    id: Option<String>,
    client_reference_id: Option<String>,
    payment_status: Option<String>,
    payment_intent: Option<serde_json::Value>,
    amount_total: Option<i64>,
    currency: Option<String>,
    #[serde(default)]
    metadata: HashMap<String, serde_json::Value>,
}

impl StripeSessionObject {
    fn order_reference(&self) -> Option<String> {
        self.metadata
            .get("order_reference")
            .and_then(|value| value.as_str())
            .or(self.client_reference_id.as_deref())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    }

    fn payment_intent_id(&self) -> Option<String> {
        let value = self.payment_intent.as_ref()?;
        let id = value
            .as_str()
            .or_else(|| value.get("id").and_then(|nested| nested.as_str()))?;
        let trimmed = id.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_owned())
        }
    }
}

pub async fn store(
    config: Section<Stripe>,
    request: Request,
) -> laravel::Result<(StatusCode, Json<serde_json::Value>)> {
    let Some(raw_body) = request.content() else {
        return Ok(unauthorized());
    };

    let Some(signature_header) = request.header("stripe-signature") else {
        return Ok(unauthorized());
    };

    let Some(signature) = StripeSignature::parse(signature_header) else {
        return Ok(unauthorized());
    };

    let now_seconds = laravel::now().timestamp().as_second();
    if !signature.is_within_tolerance(now_seconds) {
        return Ok(unauthorized());
    }

    let Ok(stripe_event) = serde_json::from_slice::<StripeWebhookEvent>(raw_body) else {
        if config
            .webhook_secret()
            .is_some_and(|secret| signature.verify(secret, raw_body))
        {
            return Ok((StatusCode::BAD_REQUEST, Json(json!({ "error": "invalid_payload" }))));
        }

        return Ok(unauthorized());
    };

    let order_reference = stripe_event.data.object.order_reference();
    let order = match order_reference.as_deref() {
        Some(reference) => Order::first_where(Order::reference.eq(reference)).await?,
        None => None,
    };

    let Some(order) = order else {
        let verified = config
            .webhook_secret()
            .is_some_and(|secret| signature.verify(secret, raw_body));

        if !verified {
            return Ok(unauthorized());
        }

        if !matches!(
            stripe_event.event_type.as_str(),
            "checkout.session.completed" | "checkout.session.expired"
        ) {
            return Ok((StatusCode::OK, Json(json!({ "outcome": "ignored" }))));
        }

        return Ok(order_not_found(order_reference.as_deref().unwrap_or("")));
    };

    let event = Event::find_or_fail(order.event_id).await?;
    let expected_secret = stripe::resolve_webhook_secret(&event, &config).await?;
    let verified = expected_secret
        .as_deref()
        .is_some_and(|secret| signature.verify(secret, raw_body));

    if !verified {
        return Ok(unauthorized());
    }

    if !matches!(
        stripe_event.event_type.as_str(),
        "checkout.session.completed" | "checkout.session.expired"
    ) {
        return Ok((StatusCode::OK, Json(json!({ "outcome": "ignored" }))));
    }

    if matches!(event.payment_provider.as_str(), "free" | "manual_qr") {
        return Ok((
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "webhooks_disabled_for_provider" })),
        ));
    }

    if event.payment_provider != "stripe" {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "provider_mismatch" })),
        ));
    }

    let event_id = stripe_event.id.trim();
    if event_id.is_empty() {
        return Ok((StatusCode::BAD_REQUEST, Json(json!({ "error": "missing_event_id" }))));
    }

    let session = &stripe_event.data.object;
    let raw_payload = String::from_utf8_lossy(raw_body);

    match stripe_event.event_type.as_str() {
        "checkout.session.completed" => {
            if session.payment_status.as_deref() != Some("paid") {
                return Ok((StatusCode::OK, Json(json!({ "outcome": "ignored" }))));
            }

            if session.amount_total != Some(order.total_sen) {
                return Ok((
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Json(json!({
                        "error": "amount_mismatch",
                        "message": "amount_total must equal the order total.",
                    })),
                ));
            }

            if !session
                .currency
                .as_deref()
                .is_some_and(|currency| currency.eq_ignore_ascii_case(&event.currency))
            {
                return Ok((
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Json(json!({ "error": "currency_mismatch" })),
                ));
            }

            let provider_ref = session
                .payment_intent_id()
                .or_else(|| session.id.clone().filter(|id| !id.trim().is_empty()))
                .unwrap_or_else(|| event_id.to_owned());

            let outcome = orders::process_payment_webhook(
                "stripe",
                event_id,
                &order.reference,
                "paid",
                &provider_ref,
                &raw_payload,
            )
            .await?;

            Ok(outcome_response(outcome, &order.reference))
        }
        "checkout.session.expired" => {
            let provider_ref = session
                .id
                .clone()
                .filter(|id| !id.trim().is_empty())
                .unwrap_or_else(|| event_id.to_owned());

            let outcome = orders::process_payment_webhook(
                "stripe",
                event_id,
                &order.reference,
                "expired",
                &provider_ref,
                &raw_payload,
            )
            .await?;

            Ok(outcome_response(outcome, &order.reference))
        }
        _ => Ok((StatusCode::OK, Json(json!({ "outcome": "ignored" })))),
    }
}

fn outcome_response(outcome: WebhookOutcome, reference: &str) -> (StatusCode, Json<serde_json::Value>) {
    let (status, outcome_name) = match outcome {
        WebhookOutcome::Processed => (StatusCode::OK, "processed"),
        WebhookOutcome::Duplicate => (StatusCode::OK, "duplicate"),
        WebhookOutcome::OrderNotFound => return order_not_found(reference),
        // Acknowledge with 200 so Stripe stops retrying once needs_refund_at is persisted.
        WebhookOutcome::NeedsRefund => (StatusCode::OK, "needs_refund"),
    };

    (
        status,
        Json(json!({
            "outcome": outcome_name,
            "order_reference": reference,
        })),
    )
}

fn unauthorized() -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "invalid_stripe_signature" })),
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
