use std::collections::{HashMap, HashSet};

use laravel::config::Section;
use laravel::http::header;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::actions::check_ins::{event_session_views, paid_check_in_stats, session_check_ins_by_ticket};
use crate::config::ticketing::Ticketing;
use crate::http::handlers::check_ins;
use crate::models::{Event, Order, OrderStatus, Ticket, TicketTier};
use crate::services::ticket_signer;

const MAX_MANIFEST_TICKETS: u64 = 10_000;

#[derive(Serialize)]
struct ManifestTicket {
    code: String,
    payload_sha256: String,
    attendee_name: String,
    attendee_email: String,
    tier_id: i64,
    tier_name: String,
    checked_in_at: Option<String>,
    session_check_ins: HashMap<i64, String>,
    is_voided: bool,
}

pub async fn show(event: Event, ticketing: Section<Ticketing>, request: Request) -> laravel::Result<impl IntoResponse> {
    check_ins::authorize_scanner(&request, &ticketing)?;

    let total_tickets = Ticket::query().filter(Ticket::event_id.eq(event.id)).count().await?;
    let tickets = Ticket::query()
        .filter(Ticket::event_id.eq(event.id))
        .order_by(Ticket::id.asc())
        .limit(MAX_MANIFEST_TICKETS)
        .get()
        .await?;

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .get()
        .await?;
    let tier_names: HashMap<i64, String> = tiers.into_iter().map(|t| (t.id, t.name)).collect();
    let sessions = event_session_views(event.id, &tier_names).await?;

    let order_ids: Vec<i64> = tickets
        .iter()
        .map(|ticket| ticket.order_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let order_statuses: HashMap<i64, OrderStatus> = if order_ids.is_empty() {
        HashMap::new()
    } else {
        Order::query()
            .filter(Order::event_id.eq(event.id) & Order::id.is_in(order_ids))
            .get()
            .await?
            .into_iter()
            .map(|o| (o.id, o.status))
            .collect()
    };

    let session_check_ins_map = if sessions.is_empty() {
        HashMap::new()
    } else {
        let ticket_ids: Vec<i64> = tickets.iter().map(|t| t.id).collect();
        session_check_ins_by_ticket(event.id, &ticket_ids).await?
    };

    let (issued, checked_in) = paid_check_in_stats(event.id).await?;
    let truncated = total_tickets > MAX_MANIFEST_TICKETS;

    let manifest_tickets: Vec<ManifestTicket> = tickets
        .into_iter()
        .map(|ticket| {
            let session_check_ins = session_check_ins_map.get(&ticket.id).cloned().unwrap_or_default();
            ManifestTicket {
                code: ticket.code,
                // Hash QR payloads server-side so raw TK1 tokens and signing secrets never leave the server.
                payload_sha256: ticket_signer::payload_sha256(&ticket.qr_payload),
                attendee_name: ticket.attendee_name,
                attendee_email: ticket.attendee_email,
                tier_id: ticket.ticket_tier_id,
                tier_name: tier_names
                    .get(&ticket.ticket_tier_id)
                    .cloned()
                    .unwrap_or_else(|| "General".to_owned()),
                checked_in_at: ticket.checked_in_at.map(|ts| ts.to_string()),
                session_check_ins,
                is_voided: order_statuses.get(&ticket.order_id).copied() != Some(OrderStatus::Paid),
            }
        })
        .collect();

    Ok((
        [(header::CACHE_CONTROL, "private, no-store".to_owned())],
        Json(json!({
            "event_id": event.id,
            "event_slug": event.slug,
            "generated_at": laravel::now().timestamp().to_string(),
            "total_tickets": total_tickets,
            "truncated": truncated,
            "stats": {
                "issued": issued,
                "checkedIn": checked_in,
            },
            "sessions": sessions,
            "tickets": manifest_tickets,
        })),
    ))
}
