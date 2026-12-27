use laravel::config::Section;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::url;

use crate::actions::orders;
use crate::config::services::HitPay;
use crate::http::handlers::orders as order_handlers;
use crate::models::{Event, Order, TicketTier};
use crate::services::hitpay;

pub async fn store(order: Order, config: Section<HitPay>) -> laravel::Result<Response> {
    let _ = orders::release_all_expired().await;

    let mut order = Order::find_or_fail(order.id).await?;
    let event = Event::find_or_fail(order.event_id).await?;
    laravel::abort_unless(event.payment_provider == "hitpay", 403)?;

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

    let Some(creds) = hitpay::resolve_credentials(&event, &config).await? else {
        inertia::flash(
            "toast",
            "HitPay Checkout is not configured for this event yet. Please contact the organizer.",
        )?;
        return Ok(Redirect::to(signed_order_url).into_response());
    };

    let tier = TicketTier::find_or_fail(order.ticket_tier_id).await?;

    let payment_request = match hitpay::create_payment_request(&creds, &event, &tier, &order, &signed_order_url).await {
        Ok(payment_request) => payment_request,
        Err(error) => {
            tracing::error!(
                order.reference = order.reference.as_str(),
                event.id = event.id,
                %error,
                "Failed to create HitPay payment request"
            );
            inertia::flash(
                "toast",
                "Could not start HitPay Checkout right now. Please try again in a moment.",
            )?;
            return Ok(Redirect::to(signed_order_url).into_response());
        }
    };

    update!(order {
        gateway_bill_id: Some(payment_request.id.clone()),
    })
    .await?;

    Ok(inertia::location(payment_request.url)?.into_response())
}
