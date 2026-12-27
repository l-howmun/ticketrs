use laravel::auth::Auth;
use laravel::config::Section;
use laravel::http::header;
use laravel::prelude::*;
use laravel::url;

use crate::config::ticketing::Ticketing;
use crate::http::handlers::orders;
use crate::models::{Event, EventPolicy, Order, User};
use crate::support::{calendar, custom_domains};

pub async fn show(
    auth: Auth<User>,
    order: Order,
    ticketing: Section<Ticketing>,
    request: Request,
) -> laravel::Result<impl IntoResponse> {
    let event = Event::find_or_fail(order.event_id).await?;
    custom_domains::ensure_event_matches_request_host(&request, &event, &ticketing).await?;

    if !request.has_valid_signature() {
        match auth.user().await? {
            Some(user) => user.authorize(EventPolicy::manage, &event).await?,
            None => return Err(laravel::abort(403)),
        }
    }

    if !order.is_paid() {
        return Err(laravel::abort(404));
    }

    let pass_url = url::signed_route(orders::show, &order)?;
    let ics = calendar::build_event_invite(&event, &order, &pass_url);
    let filename = calendar::invite_filename(&event, &order);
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
