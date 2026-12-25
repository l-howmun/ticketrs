use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::webhooks as webhook_actions;
use crate::http::handlers::dashboard;
use crate::models::{Event, EventPolicy, User, WebhookDelivery};

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let delivery: WebhookDelivery = request.model("delivery").await?;
    if delivery.event_id != event.id {
        return Err(laravel::abort(404));
    }

    webhook_actions::redeliver(&delivery).await?;
    inertia::flash("toast", "Webhook delivery re-queued.")?;

    Ok(redirect!(dashboard::show, &event))
}
