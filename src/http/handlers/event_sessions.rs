use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use crate::http::handlers::{dashboard, events};
use crate::models::{Event, EventPolicy, EventSession, TicketTier, User};

const MAX_SESSIONS_PER_EVENT: u64 = 30;

#[laravel::input]
#[validate(authorize(EventPolicy::manage, route))]
pub struct EventSessionInput {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(max_length(300))]
    pub description: Option<String>,
    #[validate(max_length(160))]
    pub location: Option<String>,
    #[validate(max_length(64))]
    pub starts_at: Option<String>,
    #[validate(max_length(64))]
    pub ends_at: Option<String>,
    #[validate(min_value(1))]
    pub allowed_tier_id: Option<i64>,
    pub sort_order: Option<i32>,
}

struct NormalizedSession {
    name: String,
    description: Option<String>,
    location: Option<String>,
    starts_at: Option<Timestamp>,
    ends_at: Option<Timestamp>,
    allowed_tier_id: Option<i64>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<EventSessionInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let normalized = validate_session_fields(&event, &form).await?;
    let event_id = event.id;
    let requested_sort = form.sort_order;
    let name_for_toast = normalized.name.clone();

    db::transaction(async |_tx| {
        let existing = EventSession::query()
            .filter(EventSession::event_id.eq(event_id))
            .get()
            .await?;

        if existing.len() as u64 >= MAX_SESSIONS_PER_EVENT {
            invalid!(name => format!("An event can have at most {MAX_SESSIONS_PER_EVENT} sessions."));
        }

        let sort_order = requested_sort.unwrap_or_else(|| {
            existing
                .iter()
                .map(|session| session.sort_order)
                .max()
                .map(|max| max + 1)
                .unwrap_or(0)
        });

        create!(EventSession {
            event_id,
            name: normalized.name.clone(),
            description: normalized.description.clone(),
            location: normalized.location.clone(),
            starts_at: normalized.starts_at,
            ends_at: normalized.ends_at,
            allowed_tier_id: normalized.allowed_tier_id,
            sort_order,
        })
        .await?;

        Ok(())
    })
    .await?;

    inertia::flash("toast", format!("Session '{name_for_toast}' created."))?;
    Ok(redirect!(dashboard::show, &event))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    event: Event,
    mut event_session: EventSession,
    Valid(form): Valid<EventSessionInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;
    if event_session.event_id != event.id {
        return Err(laravel::abort(404));
    }

    let normalized = validate_session_fields(&event, &form).await?;
    let sort_order = form.sort_order.unwrap_or(event_session.sort_order);
    let name_for_toast = normalized.name.clone();

    update!(event_session {
        name: normalized.name,
        description: normalized.description,
        location: normalized.location,
        starts_at: normalized.starts_at,
        ends_at: normalized.ends_at,
        allowed_tier_id: normalized.allowed_tier_id,
        sort_order,
    })
    .await?;

    inertia::flash("toast", format!("Session '{name_for_toast}' updated."))?;
    Ok(redirect!(dashboard::show, &event))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    event: Event,
    event_session: EventSession,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;
    if event_session.event_id != event.id {
        return Err(laravel::abort(404));
    }

    let name = event_session.name.clone();
    event_session.delete().await?;

    inertia::flash(
        "toast",
        format!("Session '{name}' removed. Historical audit labels were preserved."),
    )?;
    Ok(redirect!(dashboard::show, &event))
}

async fn validate_session_fields(event: &Event, form: &EventSessionInput) -> laravel::Result<NormalizedSession> {
    let name = form.name.trim().to_owned();
    if name.is_empty() {
        invalid!(name => "Session name is required.");
    }

    let description = trim_opt(form.description.as_deref());
    let location = trim_opt(form.location.as_deref());

    let starts_at = match trim_opt(form.starts_at.as_deref()) {
        Some(raw) => match events::parse_event_datetime(&raw, &event.timezone) {
            Some(ts) => Some(ts),
            None => invalid!(starts_at => "Enter a valid start date and time."),
        },
        None => None,
    };

    let ends_at = match trim_opt(form.ends_at.as_deref()) {
        Some(raw) => match events::parse_event_datetime(&raw, &event.timezone) {
            Some(ts) => Some(ts),
            None => invalid!(ends_at => "Enter a valid end date and time."),
        },
        None => None,
    };

    if let (Some(start), Some(end)) = (starts_at, ends_at)
        && end <= start
    {
        invalid!(ends_at => "End time must be after the start time.");
    }

    if let Some(tier_id) = form.allowed_tier_id {
        let belongs_to_event = TicketTier::query()
            .filter(TicketTier::id.eq(tier_id) & TicketTier::event_id.eq(event.id))
            .exists()
            .await?;
        if !belongs_to_event {
            invalid!(allowed_tier_id => "Selected ticket tier does not belong to this event.");
        }
    }

    Ok(NormalizedSession {
        name,
        description,
        location,
        starts_at,
        ends_at,
        allowed_tier_id: form.allowed_tier_id,
    })
}

fn trim_opt(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
}
