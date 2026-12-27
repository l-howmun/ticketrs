use laravel::auth::Auth;
use laravel::config::Section;
use laravel::http::header;
use laravel::prelude::*;

use crate::config::services::{AppleWallet, GoogleWallet};
use crate::config::ticketing::{Ticketing, normalize_hex_color};
use crate::models::{Event, EventPolicy, Order, Ticket, TicketTier, User};
use crate::services::wallet;

pub async fn apple(
    auth: Auth<User>,
    ticket: Ticket,
    apple_wallet: Section<AppleWallet>,
    ticketing: Section<Ticketing>,
    request: Request,
) -> laravel::Result<impl IntoResponse> {
    let event = authorize_ticket_wallet_request(&auth, &ticket, &ticketing, &request).await?;
    if !apple_wallet.is_configured() {
        return Err(laravel::abort(404));
    }

    let order = Order::find_or_fail(ticket.order_id).await?;
    if !order.is_paid() {
        return Err(laravel::abort(404));
    }

    let tier = TicketTier::find_or_fail(ticket.ticket_tier_id).await?;
    let brand_color = resolve_effective_brand_color(&event, &ticketing).await?;
    let default_org_name = laravel::config().app.name.clone();
    let now = laravel::now().timestamp();

    let pkpass = wallet::build_apple_pkpass(
        &apple_wallet,
        &event,
        &tier,
        &ticket,
        brand_color.as_deref(),
        &default_org_name,
        now,
    )
    .map_err(|error| {
        tracing::error!(ticket_code = %ticket.code, %error, "Failed to build Apple Wallet .pkpass");
        laravel::Error::msg("Unable to generate Apple Wallet pass.")
    })?;

    let filename = wallet::apple_pass_filename(&event, &ticket);
    Ok((
        [
            (header::CONTENT_TYPE, "application/vnd.apple.pkpass".to_owned()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}\""),
            ),
            (header::CACHE_CONTROL, "private, no-store".to_owned()),
        ],
        pkpass,
    ))
}

pub async fn google(
    auth: Auth<User>,
    ticket: Ticket,
    google_wallet: Section<GoogleWallet>,
    ticketing: Section<Ticketing>,
    request: Request,
) -> laravel::Result<impl IntoResponse> {
    let event = authorize_ticket_wallet_request(&auth, &ticket, &ticketing, &request).await?;
    if !google_wallet.is_configured() {
        return Err(laravel::abort(404));
    }

    let order = Order::find_or_fail(ticket.order_id).await?;
    if !order.is_paid() {
        return Err(laravel::abort(404));
    }

    let tier = TicketTier::find_or_fail(ticket.ticket_tier_id).await?;
    let brand_color = resolve_effective_brand_color(&event, &ticketing).await?;
    let app_url = laravel::config().app.url.clone();
    let now = laravel::now().timestamp();

    let save_url = wallet::build_google_wallet_save_url(
        &google_wallet,
        &event,
        &tier,
        &ticket,
        &app_url,
        brand_color.as_deref(),
        now,
    )
    .map_err(|error| {
        tracing::error!(ticket_code = %ticket.code, %error, "Failed to build Google Wallet save URL");
        laravel::Error::msg("Unable to generate Google Wallet pass.")
    })?;

    Ok((
        [
            (header::LOCATION, save_url),
            (header::CACHE_CONTROL, "private, no-store".to_owned()),
        ],
        StatusCode::FOUND,
    ))
}

async fn authorize_ticket_wallet_request(
    auth: &Auth<User>,
    ticket: &Ticket,
    ticketing: &Ticketing,
    request: &Request,
) -> laravel::Result<Event> {
    let event = Event::find_or_fail(ticket.event_id).await?;
    crate::support::custom_domains::ensure_event_matches_request_host(request, &event, ticketing).await?;
    if !request.has_valid_signature() {
        match auth.user().await? {
            Some(user) => user.authorize(EventPolicy::manage, &event).await?,
            None => return Err(laravel::abort(403)),
        }
    }
    Ok(event)
}

async fn resolve_effective_brand_color(event: &Event, ticketing: &Ticketing) -> laravel::Result<Option<String>> {
    let owner_color = match event.user_id {
        Some(owner_id) => User::find(owner_id)
            .await?
            .and_then(|owner| owner.normalized_brand_color()),
        None => None,
    };

    Ok(owner_color.or_else(|| ticketing.brand_color.as_deref().and_then(normalize_hex_color)))
}
