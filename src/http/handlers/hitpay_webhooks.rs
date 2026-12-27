use laravel::config::Section;
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::json;

use crate::actions::orders::{self, WebhookOutcome};
use crate::config::services::HitPay;
use crate::models::{Event, Order};
use crate::services::hitpay;

#[derive(Deserialize)]
struct HitPayPayment {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    status: Option<String>,
}

#[derive(Deserialize)]
struct HitPayWebhookPayload {
    id: String,
    #[serde(default)]
    reference_number: Option<String>,
    status: String,
    amount: String,
    currency: String,
    #[serde(default)]
    payments: Vec<HitPayPayment>,
}

pub async fn store(
    config: Section<HitPay>,
    request: Request,
) -> laravel::Result<(StatusCode, Json<serde_json::Value>)> {
    let Some(raw_body) = request.content() else {
        return Ok(unauthorized());
    };
    let Some(provided_sig) = request.header("hitpay-signature") else {
        return Ok(unauthorized());
    };
    if provided_sig.trim().is_empty() {
        return Ok(unauthorized());
    }

    let Ok(payload) = serde_json::from_slice::<HitPayWebhookPayload>(raw_body) else {
        if config
            .webhook_salt()
            .is_some_and(|salt| hitpay::verify_webhook_signature(salt, raw_body, provided_sig))
        {
            return Ok((StatusCode::BAD_REQUEST, Json(json!({ "error": "invalid_payload" }))));
        }
        return Ok(unauthorized());
    };

    let payment_request_id = payload.id.trim();
    let reference_number = payload
        .reference_number
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());

    let order = if let Some(reference) = reference_number {
        Order::first_where(Order::reference.eq(reference)).await?
    } else if !payment_request_id.is_empty() {
        Order::first_where(Order::gateway_bill_id.eq(payment_request_id)).await?
    } else {
        None
    };

    let Some(order) = order else {
        let verified = config
            .webhook_salt()
            .is_some_and(|salt| hitpay::verify_webhook_signature(salt, raw_body, provided_sig));
        if !verified {
            return Ok(unauthorized());
        }
        return Ok((
            StatusCode::NOT_FOUND,
            Json(json!({
                "outcome": "order_not_found",
                "order_reference": reference_number.unwrap_or(""),
            })),
        ));
    };

    let event = Event::find_or_fail(order.event_id).await?;
    let Some(creds) = hitpay::resolve_credentials(&event, &config).await? else {
        return Ok(unauthorized());
    };

    if !hitpay::verify_webhook_signature(&creds.webhook_salt, raw_body, provided_sig) {
        return Ok(unauthorized());
    }

    if event.payment_provider != "hitpay" {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "provider_mismatch" })),
        ));
    }

    if let Some(expected_bill_id) = order.gateway_bill_id.as_deref()
        && !payment_request_id.is_empty()
        && expected_bill_id != payment_request_id
    {
        return Ok(unauthorized());
    }

    if let Some(event_type) = request.header("hitpay-event-type")
        && !event_type.trim().is_empty()
        && !event_type.trim().eq_ignore_ascii_case("completed")
    {
        return Ok((StatusCode::OK, Json(json!({ "outcome": "ignored" }))));
    }

    if !payload.status.trim().eq_ignore_ascii_case("completed") {
        return Ok((StatusCode::OK, Json(json!({ "outcome": "ignored" }))));
    }

    if !payload.currency.trim().eq_ignore_ascii_case(&event.currency) {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "currency_mismatch" })),
        ));
    }

    let Some(paid_amount_sen) = hitpay::parse_decimal_to_minor_units(&payload.amount, &event.currency) else {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "invalid_amount" })),
        ));
    };
    if paid_amount_sen != order.total_sen {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "amount_mismatch" })),
        ));
    }

    let completed_payment_id = payload
        .payments
        .iter()
        .find(|p| {
            p.status
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case("succeeded") || s.eq_ignore_ascii_case("completed"))
        })
        .or_else(|| payload.payments.first())
        .and_then(|p| p.id.as_deref())
        .map(str::trim)
        .filter(|id| !id.is_empty());

    let provider_ref = completed_payment_id
        .or((!payment_request_id.is_empty()).then_some(payment_request_id))
        .unwrap_or(&order.reference);

    let idempotency_key = format!("hitpay:{payment_request_id}:{provider_ref}");
    let raw_payload = String::from_utf8_lossy(raw_body);
    let outcome = orders::process_payment_webhook(
        "hitpay",
        &idempotency_key,
        &order.reference,
        "paid",
        provider_ref,
        &raw_payload,
    )
    .await?;

    let outcome_name = match outcome {
        WebhookOutcome::Processed => "processed",
        WebhookOutcome::Duplicate => "duplicate",
        WebhookOutcome::NeedsRefund => "needs_refund",
        WebhookOutcome::OrderNotFound => {
            return Ok((
                StatusCode::NOT_FOUND,
                Json(json!({ "outcome": "order_not_found", "order_reference": order.reference })),
            ));
        }
    };

    Ok((
        StatusCode::OK,
        Json(json!({
            "outcome": outcome_name,
            "order_reference": order.reference,
        })),
    ))
}

fn unauthorized() -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "invalid_hitpay_signature" })),
    )
}
