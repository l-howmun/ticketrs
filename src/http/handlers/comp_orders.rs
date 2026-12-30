use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::orders::{self, CompOrderError, CompOrderRequest};
use crate::http::handlers::dashboard;
use crate::models::{Event, EventPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreCompOrder {
    #[validate(min_value(1))]
    pub ticket_tier_id: i64,
    #[validate(required, max_length(120))]
    pub attendee_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub attendee_email: String,
    #[validate(min_value(1), max_value(20))]
    pub quantity: i32,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<StoreCompOrder>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage_finance, &event).await?;

    let result = orders::issue_comp_order(CompOrderRequest {
        event_id: event.id,
        ticket_tier_id: form.ticket_tier_id,
        attendee_name: form.attendee_name,
        attendee_email: form.attendee_email,
        quantity: form.quantity,
    })
    .await;

    let order = match result {
        Ok(order) => order,
        Err(CompOrderError::TierNotFound) => {
            invalid!(ticket_tier_id => "Selected ticket tier was not found for this event.");
        }
        Err(CompOrderError::InvalidQuantity) => {
            invalid!(quantity => "Quantity must be between 1 and 20 tickets.");
        }
        Err(CompOrderError::SoldOut) => {
            invalid!(quantity => "Not enough tickets remaining in this tier.");
        }
        Err(CompOrderError::Unexpected(err)) => return Err(err),
    };

    inertia::flash(
        "toast",
        format!(
            "Complimentary order {} issued — {} signed QR pass(es) emailed to {}.",
            order.reference, order.quantity, order.buyer_email
        ),
    )?;

    Ok(redirect!(dashboard::show, &event))
}
