use laravel::config::Section;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::orders::{self, WebhookOutcome};
use crate::config::services::Billplz;
use crate::models::{Event, Order};
use crate::services::billplz;

pub async fn store(
    config: Section<Billplz>,
    request: Request,
) -> laravel::Result<(StatusCode, Json<serde_json::Value>)> {
    let Some(raw_body) = request.content() else {
        return Ok(unauthorized());
    };
    let Some(fields) = billplz::parse_form_pairs(raw_body) else {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "invalid_form_payload" })),
        ));
    };

    let provided_sig = field_value(&fields, "x_signature");
    if provided_sig.is_empty() {
        return Ok(unauthorized());
    }

    let bill_id = field_value(&fields, "id");
    let reference_1 = field_value(&fields, "reference_1");
    let paid = field_value(&fields, "paid");
    let paid_amount_raw = {
        let paid_amt = field_value(&fields, "paid_amount");
        if paid_amt.is_empty() {
            field_value(&fields, "amount")
        } else {
            paid_amt
        }
    };
    let transaction_id = field_value(&fields, "transaction_id");

    let order = if !reference_1.is_empty() {
        Order::first_where(Order::reference.eq(reference_1)).await?
    } else if !bill_id.is_empty() {
        Order::first_where(Order::gateway_bill_id.eq(bill_id)).await?
    } else {
        None
    };

    let Some(order) = order else {
        let verified = config
            .x_signature_key()
            .is_some_and(|key| billplz::verify_x_signature(key, &fields, provided_sig));
        if !verified {
            return Ok(unauthorized());
        }
        return Ok((
            StatusCode::NOT_FOUND,
            Json(json!({ "outcome": "order_not_found", "order_reference": reference_1 })),
        ));
    };

    let event = Event::find_or_fail(order.event_id).await?;
    let Some(creds) = billplz::resolve_credentials(&event, &config).await? else {
        return Ok(unauthorized());
    };

    if !billplz::verify_x_signature(&creds.x_signature_key, &fields, provided_sig) {
        return Ok(unauthorized());
    }

    if event.payment_provider != "billplz" {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "provider_mismatch" })),
        ));
    }

    if let Some(expected_bill_id) = order.gateway_bill_id.as_deref()
        && !bill_id.is_empty()
        && expected_bill_id != bill_id
    {
        return Ok(unauthorized());
    }

    if !paid.eq_ignore_ascii_case("true") {
        return Ok((StatusCode::OK, Json(json!({ "outcome": "ignored" }))));
    }

    let Ok(paid_amount_sen) = paid_amount_raw.parse::<i64>() else {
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

    let provider_ref = if !transaction_id.is_empty() {
        transaction_id
    } else if !bill_id.is_empty() {
        bill_id
    } else {
        &order.reference
    };
    let idempotency_key = format!("billplz:{bill_id}:{provider_ref}");
    let raw_payload = String::from_utf8_lossy(raw_body);
    let outcome = orders::process_payment_webhook(
        "billplz",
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

fn field_value<'a>(fields: &'a [(String, String)], key: &str) -> &'a str {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.trim())
        .unwrap_or("")
}

fn unauthorized() -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "invalid_billplz_signature" })),
    )
}
