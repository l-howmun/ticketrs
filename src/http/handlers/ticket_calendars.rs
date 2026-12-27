use laravel::auth::Auth;
use laravel::config::Section;
use laravel::http::header;
use laravel::prelude::*;
use laravel::url;

use crate::config::ticketing::Ticketing;
use crate::http::handlers::ticket_passes;
use crate::models::{Event, EventPolicy, Order, Ticket, User};
use crate::support::{calendar, custom_domains};

pub async fn show(
    auth: Auth<User>,
    ticket: Ticket,
    ticketing: Section<Ticketing>,
    request: Request,
) -> laravel::Result<impl IntoResponse> {
    let event = Event::find_or_fail(ticket.event_id).await?;
    custom_domains::ensure_event_matches_request_host(&request, &event, &ticketing).await?;

    if !request.has_valid_signature() {
        match auth.user().await? {
            Some(user) => user.authorize(EventPolicy::manage, &event).await?,
            None => return Err(laravel::abort(403)),
        }
    }

    let order = Order::find_or_fail(ticket.order_id).await?;
    if !order.is_paid() {
        return Err(laravel::abort(404));
    }

    let pass_url = url::signed_route(ticket_passes::show, &ticket.code)?;
    let ics = calendar::build_ticket_invite(&event, &ticket, &pass_url);
    let filename = calendar::ticket_invite_filename(&event, &ticket);
    let disposition = format!("attachment; filename=\"{filename}\"");

    Ok((
        [
            (header::CONTENT_TYPE, "text/calendar; charset=utf-8".to_owned()),
            (header::CONTENT_DISPOSITION, disposition),
            (header::CACHE_CONTROL, "private, no-store".to_owned()),
        ],
        ics,
    ))
}
