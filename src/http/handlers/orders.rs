use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::orders::{self, ReserveError, ReserveRequest};
use crate::models::{Event, Order, Ticket, TicketTier};

#[laravel::input]
#[validate(anyone)]
pub struct StoreOrder {
    #[validate(min_value(1))]
    pub ticket_tier_id: i64,
    #[validate(required, max_length(120))]
    pub buyer_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub buyer_email: String,
    #[validate(min_value(1), max_value(20))]
    pub quantity: i32,
}

pub async fn store(event: Event, Valid(form): Valid<StoreOrder>) -> laravel::Result<Redirect> {
    let result = orders::reserve(ReserveRequest {
        event_id: event.id,
        ticket_tier_id: form.ticket_tier_id,
        buyer_name: form.buyer_name,
        buyer_email: form.buyer_email,
        quantity: form.quantity,
    })
    .await;

    let order = match result {
        Ok(order) => order,
        Err(ReserveError::SoldOut) => {
            invalid!(quantity => "Sold out — not enough tickets left in this tier.");
        }
        Err(ReserveError::ExceedsOrderLimit(max)) => {
            invalid!(quantity => format!("Maximum {max} tickets per order for this tier."));
        }
        Err(ReserveError::TierNotFound) => {
            invalid!(ticket_tier_id => "Selected ticket tier was not found for this event.");
        }
        Err(ReserveError::Unexpected(err)) => return Err(err),
    };

    if order.is_paid() {
        inertia::flash("toast", "Free tickets confirmed immediately! Your QR pass is ready.")?;
    } else {
        inertia::flash(
            "toast",
            "Tickets atomically reserved! Complete sandbox payment before the 10-minute hold expires.",
        )?;
    }

    Ok(redirect!(show, &order))
}

pub async fn show(order: Order) -> laravel::Result<Page> {
    let _ = orders::release_all_expired().await;

    let order = Order::find_or_fail(order.id).await?;
    let event = Event::find_or_fail(order.event_id).await?;
    let tier = TicketTier::find_or_fail(order.ticket_tier_id).await?;
    let tickets = Ticket::query()
        .filter(Ticket::order_id.eq(order.id))
        .order_by(Ticket::id.asc())
        .get()
        .await?;

    let remaining_hold_seconds = if order.is_pending() {
        let diff = order.hold_expires_at.as_second() - laravel::now().timestamp().as_second();
        diff.max(0)
    } else {
        0
    };

    Ok(inertia::render(
        "Orders/Show",
        props! {
            order,
            event,
            tier,
            tickets,
            remainingHoldSeconds => remaining_hold_seconds,
        },
    ))
}
