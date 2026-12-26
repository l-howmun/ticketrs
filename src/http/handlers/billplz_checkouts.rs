use laravel::config::Section;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::url;

use crate::actions::orders;
use crate::config::services::Billplz;
use crate::http::handlers::orders as order_handlers;
use crate::models::{Event, Order, TicketTier};
use crate::services::billplz;

pub async fn store(order: Order, config: Section<Billplz>) -> laravel::Result<Response> {
    let _ = orders::release_all_expired().await;

    let mut order = Order::find_or_fail(order.id).await?;
    let event = Event::find_or_fail(order.event_id).await?;
    laravel::abort_unless(event.payment_provider == "billplz", 403)?;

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
        inertia::flash("toast", "Billplz Checkout only supports MYR events.")?;
        return Ok(Redirect::to(signed_order_url).into_response());
    }

    let Some(creds) = billplz::resolve_credentials(&event, &config).await? else {
        inertia::flash(
            "toast",
            "Billplz Checkout is not configured for this event yet. Please contact the organizer.",
        )?;
        return Ok(Redirect::to(signed_order_url).into_response());
    };

    let tier = TicketTier::find_or_fail(order.ticket_tier_id).await?;
    let callback_url = url::to("/api/webhooks/billplz/checkout");

    let bill = match billplz::create_bill(&creds, &event, &tier, &order, &signed_order_url, &callback_url).await {
        Ok(bill) => bill,
        Err(error) => {
            tracing::error!(
                order.reference = order.reference.as_str(),
                event.id = event.id,
                %error,
                "Failed to create Billplz bill"
            );
            inertia::flash(
                "toast",
                "Could not start Billplz Checkout right now. Please try again in a moment.",
            )?;
            return Ok(Redirect::to(signed_order_url).into_response());
        }
    };

    update!(order {
        gateway_bill_id: Some(bill.id.clone()),
    })
    .await?;

    Ok(inertia::location(bill.url)?.into_response())
}
