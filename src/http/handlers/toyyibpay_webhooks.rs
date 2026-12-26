use laravel::config::Section;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::orders::{self, WebhookOutcome};
use crate::config::services::ToyyibPay;
use crate::models::{Event, Order};
use crate::services::{billplz, toyyibpay};

pub async fn store(
    config: Section<ToyyibPay>,
    request: Request,
) -> laravel::Result<(StatusCode, Json<serde_json::Value>)> {
    let Some(raw_body) = request.content() else {
        return Ok(unauthorized("missing_payload"));
    };
    let Some(fields) = billplz::parse_form_pairs(raw_body) else {
        return Ok((
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "invalid_form_payload" })),
        ));
    };

    let status = field_value(&fields, "status");
    let order_ref = field_value(&fields, "order_id");
    let bill_code = field_value(&fields, "billcode");
    let refno = field_value(&fields, "refno");

    if bill_code.is_empty() || !toyyibpay::is_valid_bill_code(bill_code) {
        return Ok((StatusCode::BAD_REQUEST, Json(json!({ "error": "missing_billcode" }))));
    }

    let order = if !order_ref.is_empty() {
        Order::first_where(Order::reference.eq(order_ref)).await?
    } else {
        Order::first_where(Order::gateway_bill_id.eq(bill_code)).await?
    };

    let Some(order) = order else {
        return Ok((
            StatusCode::NOT_FOUND,
            Json(json!({ "outcome": "order_not_found", "order_reference": order_ref })),
        ));
    };

    let event = Event::find_or_fail(order.event_id).await?;
    if event.payment_provider != "toyyibpay" {
        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "provider_mismatch" })),
        ));
    }

    let Some(creds) = toyyibpay::resolve_credentials(&event, &config).await? else {
        return Ok(unauthorized("toyyibpay_not_configured"));
    };

    if order.gateway_bill_id.as_deref() != Some(bill_code) {
        return Ok(unauthorized("bill_code_mismatch"));
    }

    if status != "1" {
        return Ok((StatusCode::OK, Json(json!({ "outcome": "ignored" }))));
    }

    let verified = match toyyibpay::verify_bill_paid(&creds, bill_code, &order.reference, order.total_sen).await {
        Ok(Some(tx)) => tx,
        Ok(None) => return Ok(unauthorized("transaction_not_verified")),
        Err(error) => {
            tracing::error!(
                order.reference = order.reference.as_str(),
                bill_code,
                %error,
                "Failed to verify ToyyibPay transaction server-to-server"
            );
            return Ok((
                StatusCode::BAD_GATEWAY,
                Json(json!({ "error": "verification_unavailable" })),
            ));
        }
    };

    let idempotency_key = format!(
        "toyyibpay:{bill_code}:{}",
        if refno.is_empty() { &verified.refno } else { refno }
    );
    let raw_payload = String::from_utf8_lossy(raw_body);
    let outcome = orders::process_payment_webhook(
        "toyyibpay",
        &idempotency_key,
        &order.reference,
        "paid",
        &verified.refno,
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

fn unauthorized(error: &str) -> (StatusCode, Json<serde_json::Value>) {
    (StatusCode::UNAUTHORIZED, Json(json!({ "error": error })))
}
