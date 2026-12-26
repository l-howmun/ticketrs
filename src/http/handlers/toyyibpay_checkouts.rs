use laravel::config::Section;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::url;

use crate::actions::orders;
use crate::config::services::ToyyibPay;
use crate::http::handlers::orders as order_handlers;
use crate::models::{Event, Order, TicketTier};
use crate::services::toyyibpay;

pub async fn store(order: Order, config: Section<ToyyibPay>) -> laravel::Result<Response> {
    let _ = orders::release_all_expired().await;

    let mut order = Order::find_or_fail(order.id).await?;
    let event = Event::find_or_fail(order.event_id).await?;
    laravel::abort_unless(event.payment_provider == "toyyibpay", 403)?;

    let signed_order_url = url::signed_route(order_handlers::show, &order)?;

    if !order.is_pending() {
        let message = if order.is_paid() {
            "This order is already paid — your QR passes are ready below."
        } else {
            "This reservation is no longer pending and cannot be paid."
        };
        inertia::flash("toast", message)?;
        return Ok(Redirect::to(signed_order_url).into_response());
    }

    if !event.currency.eq_ignore_ascii_case("MYR") {
        inertia::flash("toast", "ToyyibPay Checkout only supports MYR events.")?;
        return Ok(Redirect::to(signed_order_url).into_response());
    }

    let Some(creds) = toyyibpay::resolve_credentials(&event, &config).await? else {
        inertia::flash(
            "toast",
            "ToyyibPay Checkout is not configured for this event yet. Please contact the organizer.",
        )?;
        return Ok(Redirect::to(signed_order_url).into_response());
    };

    if let Some(existing_bill) = order
        .gateway_bill_id
        .as_deref()
        .map(str::trim)
        .filter(|code| toyyibpay::is_valid_bill_code(code))
    {
        return Ok(inertia::location(toyyibpay::bill_url(creds.sandbox, existing_bill))?.into_response());
    }

    let tier = TicketTier::find_or_fail(order.ticket_tier_id).await?;
    let callback_url = url::to("/api/webhooks/toyyibpay/checkout");

    let bill = match toyyibpay::create_bill(&creds, &event, &tier, &order, &signed_order_url, &callback_url).await {
        Ok(bill) => bill,
        Err(error) => {
            tracing::error!(
                order.reference = order.reference.as_str(),
                event.id = event.id,
                %error,
                "Failed to create ToyyibPay bill"
            );
            inertia::flash(
                "toast",
                "Could not start ToyyibPay Checkout right now. Please try again in a moment.",
            )?;
            return Ok(Redirect::to(signed_order_url).into_response());
        }
    };

    update!(order {
        gateway_bill_id: Some(bill.bill_code.clone()),
    })
    .await?;

    Ok(inertia::location(bill.payment_url)?.into_response())
}
