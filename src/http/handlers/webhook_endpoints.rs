use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest, invalid};

use crate::http::handlers::dashboard;
use crate::models::{Event, EventPolicy, User, WebhookEndpoint, WebhookEventType};
use crate::services::webhooks as webhook_service;

#[laravel::input]
#[validate(authorize(EventPolicy::manage, route))]
pub struct WebhookEndpointInput {
    #[validate(required, max_length(500))]
    pub url: String,
    #[validate(max_length(160))]
    pub description: Option<String>,
    #[validate(required, min_items(1), max_items(10))]
    pub events: Vec<String>,
    #[serde(default = "default_active")]
    pub is_active: bool,
    #[serde(default)]
    pub rotate_secret: bool,
}

fn default_active() -> bool {
    true
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<WebhookEndpointInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let existing_count = WebhookEndpoint::query()
        .filter(WebhookEndpoint::event_id.eq(event.id))
        .count()
        .await?;
    if existing_count >= webhook_service::MAX_WEBHOOKS_PER_EVENT {
        invalid!(
            url => format!(
                "You can register up to {} webhook endpoints per event.",
                webhook_service::MAX_WEBHOOKS_PER_EVENT
            )
        );
    }

    let (url, description, events_json) = validate_endpoint_fields(&form)?;
    let raw_secret = WebhookEndpoint::generate_signing_secret();

    create!(WebhookEndpoint {
        event_id: event.id,
        url,
        signing_secret: raw_secret.clone(),
        events_json,
        is_active: form.is_active,
        description,
    })
    .await?;

    inertia::flash("createdWebhookSecret", raw_secret)?;
    inertia::flash(
        "toast",
        "Webhook endpoint added. Copy the signing secret now — it will not be shown again.",
    )?;

    Ok(redirect!(dashboard::show, &event))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    event: Event,
    input: ValidRequest<WebhookEndpointInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let (form, request) = input.into_parts();
    let mut endpoint: WebhookEndpoint = request.model("endpoint").await?;
    if endpoint.event_id != event.id {
        return Err(laravel::abort(404));
    }

    let (url, description, events_json) = validate_endpoint_fields(&form)?;

    update!(endpoint {
        url,
        description,
        events_json,
        is_active: form.is_active,
    })
    .await?;

    if form.rotate_secret {
        let new_secret = WebhookEndpoint::generate_signing_secret();
        update!(endpoint {
            signing_secret: new_secret.clone(),
        })
        .await?;
        inertia::flash("createdWebhookSecret", new_secret)?;
        inertia::flash(
            "toast",
            "Webhook endpoint updated and signing secret rotated. Copy the new secret now.",
        )?;
    } else {
        inertia::flash("toast", "Webhook endpoint updated.")?;
    }

    Ok(redirect!(dashboard::show, &event))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    event: Event,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let endpoint: WebhookEndpoint = request.model("endpoint").await?;
    if endpoint.event_id != event.id {
        return Err(laravel::abort(404));
    }

    endpoint.delete().await?;
    inertia::flash("toast", "Webhook endpoint removed.")?;

    Ok(redirect!(dashboard::show, &event))
}

fn validate_endpoint_fields(form: &WebhookEndpointInput) -> Result<(String, Option<String>, String), InvalidInput> {
    let mut errors = InvalidInput::new();

    let url = match webhook_service::validate_webhook_url(&form.url) {
        Ok(validated) => validated,
        Err(message) => {
            errors.add("url", message);
            String::new()
        }
    };

    let mut normalized_events = Vec::new();
    for raw in &form.events {
        match WebhookEventType::from_subscribable_str(raw) {
            Some(kind) => {
                let name = kind.as_str().to_owned();
                if !normalized_events.contains(&name) {
                    normalized_events.push(name);
                }
            }
            None => {
                errors.add("events", format!("Unsupported webhook event type '{raw}'."));
            }
        }
    }

    if normalized_events.is_empty() {
        errors.add("events", "Select at least one event type to subscribe to.");
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let description = form
        .description
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);
    let events_json = serde_json::to_string(&normalized_events).expect("vec of strings serializes");

    Ok((url, description, events_json))
}
