use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::url;
use laravel::validation::ValidRequest;
use serde::Serialize;

use crate::actions::check_ins::{self, CheckInResult};
use crate::models::{Event, EventPolicy, Order, OrderStatus, Ticket, TicketTier, User};
use crate::services::ticket_signer::constant_time_eq;

#[derive(Serialize)]
struct ScannerAttendee {
    code: String,
    attendee_name: String,
    attendee_email: String,
    tier_name: String,
    checked_in_at: Option<String>,
    is_voided: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct ScanTicketInput {
    #[validate(required, max_length(512))]
    pub payload: String,
}

pub async fn index(auth: Auth<User>, event: Event, request: Request) -> laravel::Result<Page> {
    let signed_staff = request.has_valid_signature();

    if !signed_staff {
        match auth.user().await? {
            Some(user) => user.authorize(EventPolicy::scan, &event).await?,
            None => return Err(laravel::abort(403)),
        }
    }

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .get()
        .await?;

    let tier_names: std::collections::HashMap<i64, String> = tiers.into_iter().map(|t| (t.id, t.name)).collect();

    let total_issued = Ticket::query().filter(Ticket::event_id.eq(event.id)).count().await?;

    let total_checked_in = Ticket::query()
        .filter(Ticket::event_id.eq(event.id) & Ticket::checked_in_at.is_not_null())
        .count()
        .await?;

    let all_tickets = Ticket::query()
        .filter(Ticket::event_id.eq(event.id))
        .order_by(Ticket::checked_in_at.desc())
        .order_by(Ticket::id.desc())
        .limit(200)
        .get()
        .await?;

    let order_statuses: std::collections::HashMap<i64, OrderStatus> = Order::query()
        .filter(Order::event_id.eq(event.id))
        .get()
        .await?
        .into_iter()
        .map(|order| (order.id, order.status))
        .collect();

    let attendees: Vec<ScannerAttendee> = all_tickets
        .into_iter()
        .map(|ticket| ScannerAttendee {
            code: ticket.code,
            attendee_name: ticket.attendee_name,
            attendee_email: ticket.attendee_email,
            tier_name: tier_names
                .get(&ticket.ticket_tier_id)
                .cloned()
                .unwrap_or_else(|| "General".to_owned()),
            checked_in_at: ticket.checked_in_at.map(|ts| ts.to_string()),
            is_voided: order_statuses.get(&ticket.order_id).copied() != Some(OrderStatus::Paid),
        })
        .collect();

    // Generate a 24h signed check-in POST URL so volunteer phones work without logging in.
    let check_in_url = url::temporary_signed_route(store, 24.hours(), &event)?;

    Ok(inertia::render(
        "Events/Scanner",
        props! {
            event,
            attendees,
            checkInUrl => check_in_url,
            isSignedVolunteer => signed_staff,
            stats => serde_json::json!({
                "issued": total_issued,
                "checkedIn": total_checked_in,
            }),
        },
    ))
}

pub async fn store(
    event: Event,
    ticketing: laravel::config::Section<crate::config::ticketing::Ticketing>,
    input: ValidRequest<ScanTicketInput>,
) -> laravel::Result<(StatusCode, Json<CheckInResult>)> {
    let (form, request) = input.into_parts();

    let authorized_scanner_key = ticketing
        .scanner_api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some_and(|secret| {
            request
                .header("x-scanner-key")
                .is_some_and(|provided| constant_time_eq(provided.as_bytes(), secret.as_bytes()))
        });

    if !request.has_valid_signature() && !authorized_scanner_key {
        return Err(laravel::abort(403));
    }

    let result = check_ins::scan_ticket(&event, &form.payload).await?;

    let status = match result {
        CheckInResult::Admitted { .. } => StatusCode::OK,
        CheckInResult::AlreadyCheckedIn { .. } => StatusCode::CONFLICT,
        CheckInResult::InvalidSignature { .. }
        | CheckInResult::WrongEvent { .. }
        | CheckInResult::OrderVoided { .. } => StatusCode::UNPROCESSABLE_ENTITY,
        CheckInResult::NotFound { .. } => StatusCode::NOT_FOUND,
    };

    Ok((status, Json(result)))
}
