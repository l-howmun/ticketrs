use laravel::config::Section;
use laravel::inertia;
use laravel::prelude::*;
use laravel::url;

use crate::actions::orders;
use crate::config::ticketing::Ticketing;
use crate::http::handlers::orders as order_handlers;
use crate::models::{Event, Order};

#[laravel::input]
#[validate(anyone)]
pub struct SimulatePayment {
    #[validate(required, one_of(["fpx_sandbox", "duitnow_qr", "toyyibpay_sandbox"]))]
    pub method: String,
}

pub async fn store(
    order: Order,
    ticketing: Section<Ticketing>,
    Valid(form): Valid<SimulatePayment>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(ticketing.sandbox_enabled(), 403)?;
    laravel::abort_unless(!order.is_bulk_invoice, 404)?;

    // Sandbox checkout must never settle events that expect manual approval or a real gateway.
    let event = Event::find_or_fail(order.event_id).await?;
    laravel::abort_unless(event.payment_provider == "sandbox", 403)?;

    let provider_ref = format!("SBX-{}", laravel::str::ulid().to_string().to_uppercase());
    let idempotency_key = format!("sandbox:{}:{}", order.reference, form.method);
    let payload = serde_json::json!({
        "order_reference": order.reference,
        "status": "paid",
        "method": form.method,
        "provider_ref": provider_ref,
    })
    .to_string();

    orders::process_payment_webhook(
        &form.method,
        &idempotency_key,
        &order.reference,
        "paid",
        &provider_ref,
        &payload,
    )
    .await?;

    inertia::flash(
        "toast",
        "Payment verified via idempotent webhook — HMAC-signed QR tickets issued!",
    )?;

    Ok(Redirect::to(url::signed_route(order_handlers::show, &order)?))
}
