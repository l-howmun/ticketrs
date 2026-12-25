use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::webhooks as webhook_actions;
use crate::http::handlers::dashboard;
use crate::models::{Event, EventPolicy, User, WebhookEndpoint};

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let endpoint: WebhookEndpoint = request.model("endpoint").await?;
    if endpoint.event_id != event.id {
        return Err(laravel::abort(404));
    }

    webhook_actions::enqueue_test_ping(&endpoint, &event).await?;
    inertia::flash("toast", "Test webhook ping queued for delivery.")?;

    Ok(redirect!(dashboard::show, &event))
}
