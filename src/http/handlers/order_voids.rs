use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::orders::{self, VoidOutcome};
use crate::http::handlers::dashboard;
use crate::models::{Event, EventPolicy, Order, User};

#[laravel::input]
#[validate(authenticated)]
pub struct VoidOrderInput {
    #[validate(max_length(255))]
    pub void_reason: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    order: Order,
    Valid(form): Valid<VoidOrderInput>,
) -> laravel::Result<Redirect> {
    let event = Event::find_or_fail(order.event_id).await?;
    user.authorize(EventPolicy::manage_finance, &event).await?;

    let message = match orders::void_paid_order(order.id, event.id, form.void_reason).await? {
        VoidOutcome::Voided(voided) => format!(
            "Order {} voided — {} ticket(s) returned to inventory and passes revoked.",
            voided.reference, voided.quantity
        ),
        VoidOutcome::NotPaid(_) => format!("Order {} is not paid and cannot be voided.", order.reference),
        VoidOutcome::WrongEvent => return Err(laravel::abort(404)),
    };

    inertia::flash("toast", message)?;

    Ok(redirect!(dashboard::show, &event))
}
