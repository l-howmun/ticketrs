use laravel::prelude::*;
use serde_json::json;

use crate::actions::orders;
use crate::models::{Event, Ticket, TicketTier};

pub async fn show(event: Event) -> laravel::Result<Json<serde_json::Value>> {
    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .order_by(TicketTier::sort_order.asc())
        .get()
        .await?;

    let sold = orders::total_sold_for_event(&event).await?;
    let issued = Ticket::query().filter(Ticket::event_id.eq(event.id)).count().await?;

    Ok(Json(json!({
        "event": event,
        "tiers": tiers,
        "sold_count": sold,
        "tickets_issued": issued,
    })))
}
