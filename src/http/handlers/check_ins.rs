use std::collections::{HashMap, HashSet};

use laravel::auth::Auth;
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::url;
use laravel::validation::ValidRequest;
use serde::Serialize;
use serde_json::json;

use crate::actions::check_ins::{self, CheckInActor, CheckInResult};
use crate::config::ticketing::Ticketing;
use crate::http::handlers::{check_in_reversals, check_in_syncs, scanner_manifests};
use crate::models::{Event, EventPolicy, Order, OrderStatus, Ticket, TicketTier, User};
use crate::services::ticket_signer::constant_time_eq;

const INITIAL_ATTENDEE_LIMIT: u64 = 200;
const LOOKUP_RESULT_LIMIT: u64 = 50;

#[derive(Serialize)]
struct ScannerAttendee {
    code: String,
    attendee_name: String,
    attendee_email: String,
    tier_id: i64,
    tier_name: String,
    checked_in_at: Option<String>,
    session_check_ins: HashMap<i64, String>,
    is_voided: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct ScanTicketInput {
    #[validate(required, max_length(512))]
    pub payload: String,
    #[serde(default)]
    #[validate(min_value(1))]
    pub event_session_id: Option<i64>,
}

#[laravel::input]
#[validate(anyone)]
pub struct LookupAttendeeInput {
    #[validate(max_length(120))]
    pub query: Option<String>,
}

pub async fn index(auth: Auth<User>, event: Event, request: Request) -> laravel::Result<Page> {
    let signed_staff = request.has_valid_signature();

    if !signed_staff {
        match auth.user().await? {
            Some(user) => user.authorize(EventPolicy::scan, &event).await?,
            None => return Err(laravel::abort(403)),
        }
    }

    let tier_names = event_tier_names(event.id).await?;
    let sessions = check_ins::event_session_views(event.id, &tier_names).await?;

    let (total_issued, total_checked_in) = check_ins::paid_check_in_stats(event.id).await?;

    let total_all_tickets = Ticket::query().filter(Ticket::event_id.eq(event.id)).count().await?;

    let all_tickets = Ticket::query()
        .filter(Ticket::event_id.eq(event.id))
        .order_by(Ticket::checked_in_at.desc())
        .order_by(Ticket::id.desc())
        .limit(INITIAL_ATTENDEE_LIMIT)
        .get()
        .await?;

    let order_statuses = event_order_statuses_for(event.id, &all_tickets).await?;
    let session_check_ins_map = if sessions.is_empty() {
        HashMap::new()
    } else {
        let ticket_ids: Vec<i64> = all_tickets.iter().map(|t| t.id).collect();
        check_ins::session_check_ins_by_ticket(event.id, &ticket_ids).await?
    };

    let attendees: Vec<ScannerAttendee> = all_tickets
        .into_iter()
        .map(|ticket| map_attendee(ticket, &tier_names, &order_statuses, &session_check_ins_map))
        .collect();

    // Generate 24h signed check-in, lookup, offline manifest, sync & undo URLs so volunteer phones work without logging in.
    let check_in_url = url::temporary_signed_route(store, 24.hours(), &event)?;
    let lookup_url = url::temporary_signed_route(lookup, 24.hours(), &event)?;
    let manifest_url = url::temporary_signed_route(scanner_manifests::show, 24.hours(), &event)?;
    let sync_url = url::temporary_signed_route(check_in_syncs::store, 24.hours(), &event)?;
    let undo_url = url::temporary_signed_route(check_in_reversals::store, 24.hours(), &event)?;

    let brand_color = match event.user_id {
        Some(owner_id) => User::find(owner_id)
            .await?
            .and_then(|owner| owner.normalized_brand_color()),
        None => None,
    };

    Ok(inertia::render(
        "Events/Scanner",
        props! {
            event,
            attendees,
            sessions,
            totalAttendees => total_all_tickets,
            hasMoreAttendees => total_all_tickets > INITIAL_ATTENDEE_LIMIT,
            checkInUrl => check_in_url,
            lookupUrl => lookup_url,
            manifestUrl => manifest_url,
            syncUrl => sync_url,
            undoUrl => undo_url,
            isSignedVolunteer => signed_staff,
            brandColor => brand_color,
            stats => json!({
                "issued": total_issued,
                "checkedIn": total_checked_in,
            }),
        },
    ))
}

pub async fn store(
    event: Event,
    ticketing: Section<Ticketing>,
    input: ValidRequest<ScanTicketInput>,
) -> laravel::Result<(StatusCode, Json<CheckInResult>)> {
    let (form, request) = input.into_parts();
    let actor = authorize_scanner(&request, &ticketing)?;

    let result = check_ins::scan_ticket_for_session(&event, &form.payload, form.event_session_id, None, actor).await?;

    let status = match result {
        CheckInResult::Admitted { .. } => StatusCode::OK,
        CheckInResult::AlreadyCheckedIn { .. } => StatusCode::CONFLICT,
        CheckInResult::WrongTier { .. }
        | CheckInResult::InvalidSignature { .. }
        | CheckInResult::WrongEvent { .. }
        | CheckInResult::OrderVoided { .. } => StatusCode::UNPROCESSABLE_ENTITY,
        CheckInResult::NotFound { .. } => StatusCode::NOT_FOUND,
    };

    Ok((status, Json(result)))
}

pub async fn lookup(
    event: Event,
    ticketing: Section<Ticketing>,
    input: ValidRequest<LookupAttendeeInput>,
) -> laravel::Result<Json<serde_json::Value>> {
    let (form, request) = input.into_parts();
    authorize_scanner(&request, &ticketing)?;

    let trimmed = form.query.as_deref().map(str::trim).filter(|value| !value.is_empty());

    let mut query = Ticket::query().filter(Ticket::event_id.eq(event.id));
    if let Some(search) = trimmed {
        query = query.filter(
            Ticket::attendee_name.contains(search)
                | Ticket::attendee_email.contains(search)
                | Ticket::code.contains(search),
        );
    }

    let total = query.clone().count().await?;
    let tickets = query
        .order_by(Ticket::checked_in_at.desc())
        .order_by(Ticket::id.desc())
        .limit(LOOKUP_RESULT_LIMIT)
        .get()
        .await?;

    let tier_names = event_tier_names(event.id).await?;
    let order_statuses = event_order_statuses_for(event.id, &tickets).await?;
    let ticket_ids: Vec<i64> = tickets.iter().map(|t| t.id).collect();
    let session_check_ins_map = check_ins::session_check_ins_by_ticket(event.id, &ticket_ids).await?;

    let attendees: Vec<ScannerAttendee> = tickets
        .into_iter()
        .map(|ticket| map_attendee(ticket, &tier_names, &order_statuses, &session_check_ins_map))
        .collect();

    Ok(Json(json!({
        "attendees": attendees,
        "total": total,
    })))
}

pub(crate) fn authorize_scanner(request: &Request, ticketing: &Ticketing) -> laravel::Result<CheckInActor> {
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

    if authorized_scanner_key {
        return Ok(CheckInActor::api_key());
    }

    if request.has_valid_signature() {
        return Ok(CheckInActor::volunteer());
    }

    Err(laravel::abort(403))
}

async fn event_tier_names(event_id: i64) -> laravel::Result<HashMap<i64, String>> {
    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event_id))
        .get()
        .await?;
    Ok(tiers.into_iter().map(|t| (t.id, t.name)).collect())
}

async fn event_order_statuses_for(event_id: i64, tickets: &[Ticket]) -> laravel::Result<HashMap<i64, OrderStatus>> {
    let order_ids: Vec<i64> = tickets
        .iter()
        .map(|ticket| ticket.order_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    if order_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let orders = Order::query()
        .filter(Order::event_id.eq(event_id) & Order::id.is_in(order_ids))
        .get()
        .await?;
    Ok(orders.into_iter().map(|o| (o.id, o.status)).collect())
}

fn map_attendee(
    ticket: Ticket,
    tier_names: &HashMap<i64, String>,
    order_statuses: &HashMap<i64, OrderStatus>,
    session_check_ins_map: &HashMap<i64, HashMap<i64, String>>,
) -> ScannerAttendee {
    let session_check_ins = session_check_ins_map.get(&ticket.id).cloned().unwrap_or_default();
    ScannerAttendee {
        code: ticket.code,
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
}
