use laravel::auth::Auth;
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::invalid;

use crate::actions::tickets::{self, MAX_SELF_SERVICE_TRANSFERS, TicketActionError};
use crate::config::services::{AppleWallet, GoogleWallet};
use crate::config::ticketing::Ticketing;
use crate::http::handlers::{ticket_calendars, ticket_transfers, wallet_passes};
use crate::models::{Event, EventPolicy, Order, Ticket, TicketTier, User};
use crate::support::custom_domains;

#[laravel::input]
#[validate(anyone)]
pub struct UpdateTicketAttendeeInput {
    #[validate(required, max_length(120))]
    pub attendee_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub attendee_email: String,
}

pub async fn show(
    auth: Auth<User>,
    ticket: Ticket,
    ticketing: Section<Ticketing>,
    apple_wallet: Section<AppleWallet>,
    google_wallet: Section<GoogleWallet>,
    request: Request,
) -> laravel::Result<Page> {
    let event = Event::find_or_fail(ticket.event_id).await?;
    custom_domains::ensure_event_matches_request_host(&request, &event, &ticketing).await?;

    if !request.has_valid_signature() {
        match auth.user().await? {
            Some(user) => user.authorize(EventPolicy::manage, &event).await?,
            None => return Err(laravel::abort(403)),
        }
    }

    let order = Order::find_or_fail(ticket.order_id).await?;
    let tier = TicketTier::find_or_fail(ticket.ticket_tier_id).await?;

    let is_paid = order.is_paid();
    let can_manage = is_paid && !ticket.is_checked_in();

    let calendar_url = if is_paid {
        Some(url::signed_route(ticket_calendars::show, &ticket.code)?)
    } else {
        None
    };
    let apple_wallet_url = if is_paid && apple_wallet.is_configured() {
        Some(url::signed_route(wallet_passes::apple, &ticket.code)?)
    } else {
        None
    };
    let google_wallet_url = if is_paid && google_wallet.is_configured() {
        Some(url::signed_route(wallet_passes::google, &ticket.code)?)
    } else {
        None
    };
    let update_url = if can_manage {
        Some(url::signed_route(update, &ticket.code)?)
    } else {
        None
    };
    let transfer_url = if can_manage && ticket.transfer_count < MAX_SELF_SERVICE_TRANSFERS {
        Some(url::signed_route(ticket_transfers::store, &ticket.code)?)
    } else {
        None
    };

    let brand_color = match event.user_id {
        Some(owner_id) => User::find(owner_id)
            .await?
            .and_then(|owner| owner.normalized_brand_color()),
        None => None,
    };

    Ok(inertia::render(
        "Tickets/Show",
        props! {
            event,
            tier,
            ticket,
            orderStatus => order.status,
            orderVoidReason => order.void_reason,
            calendarUrl => calendar_url,
            appleWalletUrl => apple_wallet_url,
            googleWalletUrl => google_wallet_url,
            updateUrl => update_url,
            transferUrl => transfer_url,
            maxTransfers => MAX_SELF_SERVICE_TRANSFERS,
            brandColor => brand_color,
        },
    ))
}

pub async fn update(ticket: Ticket, Valid(form): Valid<UpdateTicketAttendeeInput>) -> laravel::Result<Redirect> {
    let updated = match tickets::update_attendee(ticket.id, form.attendee_name, form.attendee_email).await {
        Ok(updated) => updated,
        Err(TicketActionError::OrderNotPaid) => {
            invalid!(attendee_name => lang::get!("Only paid tickets can be updated."));
        }
        Err(TicketActionError::AlreadyCheckedIn) => {
            invalid!(attendee_name => lang::get!("This ticket has already been checked in and cannot be edited."));
        }
        Err(TicketActionError::TransferLimitReached(max)) => {
            invalid!(attendee_name => lang::get!("Maximum of :max self-service transfers reached.", max = max));
        }
        Err(TicketActionError::Unexpected(err)) => return Err(err),
    };

    inertia::flash("toast", lang::get!("Attendee details updated."))?;

    Ok(Redirect::to(url::signed_route(show, &updated.code)?))
}
