use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::actions::orders;
use crate::models::{Event, PublicTicketTierView, Ticket, TicketTier};
use crate::support::media;

#[derive(Serialize)]
struct PublicEvent {
    id: i64,
    title: String,
    slug: String,
    description: String,
    venue: String,
    city: String,
    starts_at: String,
    ends_at: Option<String>,
    timezone: String,
    currency: String,
    organizer_name: String,
    is_free: bool,
    payment_provider: String,
    cover_image_url: Option<String>,
    max_capacity: Option<i32>,
    shared_remaining: Option<i64>,
}

pub async fn show(event: Event) -> laravel::Result<Json<serde_json::Value>> {
    if !event.published {
        return Err(laravel::abort(404));
    }

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .order_by(TicketTier::sort_order.asc())
        .order_by(TicketTier::id.asc())
        .get()
        .await?;

    let now_ts = laravel::now().timestamp();
    let shared_remaining = event.shared_remaining(&tiers);
    let sold = orders::total_sold_for_event(&event).await?;
    let issued = Ticket::query().filter(Ticket::event_id.eq(event.id)).count().await?;

    let public_event = PublicEvent {
        id: event.id,
        title: event.title,
        slug: event.slug,
        description: event.description,
        venue: event.venue,
        city: event.city,
        starts_at: event.starts_at.to_string(),
        ends_at: event.ends_at.map(|ts| ts.to_string()),
        timezone: event.timezone,
        currency: event.currency,
        organizer_name: event.organizer_name,
        is_free: event.is_free,
        payment_provider: event.payment_provider,
        cover_image_url: media::public_url(event.cover_image_path.as_deref()),
        max_capacity: event.max_capacity,
        shared_remaining,
    };

    let public_tiers: Vec<PublicTicketTierView> = tiers
        .into_iter()
        .filter(|t| !t.is_hidden)
        .map(|t| PublicTicketTierView::from_tier(t, now_ts, shared_remaining))
        .collect();

    Ok(Json(json!({
        "event": public_event,
        "tiers": public_tiers,
        "sold_count": sold,
        "tickets_issued": issued,
    })))
}
