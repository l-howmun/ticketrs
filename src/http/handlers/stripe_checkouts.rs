use laravel::config::Section;
use laravel::inertia;
use laravel::prelude::*;
use laravel::url;

use crate::actions::orders;
use crate::config::services::Stripe;
use crate::http::handlers::orders as order_handlers;
use crate::models::{Event, Order, TicketTier};
use crate::services::stripe;

pub async fn store(order: Order, config: Section<Stripe>) -> laravel::Result<Response> {
    let _ = orders::release_all_expired().await;

    let order = Order::find_or_fail(order.id).await?;
    let event = Event::find_or_fail(order.event_id).await?;
    laravel::abort_unless(event.payment_provider == "stripe", 403)?;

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

    let Some(secret_key) = stripe::resolve_secret_key(&event, &config).await? else {
        inertia::flash(
            "toast",
            "Stripe Checkout is not configured for this event yet. Please contact the organizer.",
        )?;
        return Ok(Redirect::to(signed_order_url).into_response());
    };

    let tier = TicketTier::find_or_fail(order.ticket_tier_id).await?;

    let session = match stripe::create_checkout_session(&secret_key, &event, &tier, &order, &signed_order_url).await {
        Ok(session) => session,
        Err(error) => {
            tracing::error!(
                order.reference = order.reference.as_str(),
                event.id = event.id,
                %error,
                "Failed to create Stripe Checkout session"
            );
            inertia::flash(
                "toast",
                "Could not start Stripe Checkout right now. Please try again in a moment.",
            )?;
            return Ok(Redirect::to(signed_order_url).into_response());
        }
    };

    tracing::info!(
        order.reference = order.reference.as_str(),
        stripe_session_id = session.id.as_str(),
        "Created Stripe Checkout session"
    );

    Ok(inertia::location(session.url)?.into_response())
}
