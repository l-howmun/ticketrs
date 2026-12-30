use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::orders;
use crate::http::handlers::dashboard;
use crate::models::{Event, EventPolicy, Order, User};

pub async fn store(Authenticated(user): Authenticated<User>, order: Order) -> laravel::Result<Redirect> {
    let event = Event::find_or_fail(order.event_id).await?;
    user.authorize(EventPolicy::manage_finance, &event).await?;

    let resolved = orders::mark_refund_resolved(order.id, event.id).await?;
    let message = if resolved {
        format!("Marked refund alert resolved for order {}.", order.reference)
    } else {
        format!("Order {} has no active refund alert.", order.reference)
    };

    inertia::flash("toast", message)?;

    Ok(redirect!(dashboard::show, &event))
}
