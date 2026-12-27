use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::db;
use laravel::inertia;
use laravel::lang;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::orders;
use crate::config::ticketing::Ticketing;
use crate::http::handlers::{dashboard, events};
use crate::jobs::NotifyWaitlistJob;
use crate::models::{Event, EventPolicy, TicketTier, User, WaitlistEntry};
use crate::support::custom_domains;

pub const WAITLIST_JOINED_TOAST: &str = "You're on the waitlist! We'll email you if tickets open up.";

#[laravel::input]
#[validate(anyone)]
pub struct StoreWaitlistEntry {
    #[validate(required, max_length(120))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub email: String,
    pub ticket_tier_id: Option<i64>,
}

pub async fn store(
    event: Event,
    ticketing: Section<Ticketing>,
    input: ValidRequest<StoreWaitlistEntry>,
) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    custom_domains::ensure_event_matches_request_host(&request, &event, &ticketing).await?;
    if !event.published {
        return Err(laravel::abort(404));
    }

    let _ = orders::release_all_expired().await;

    let name = form.name.trim().to_owned();
    if name.is_empty() {
        invalid!(name => lang::get!("Please enter your name."));
    }

    let email = form.email.trim().to_lowercase();
    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .get()
        .await?;

    if tiers.is_empty() {
        invalid!(email => lang::get!("This event does not have any ticket tiers yet."));
    }

    let now_ts = laravel::now().timestamp();
    let shared_remaining = event.shared_remaining(&tiers);

    let ticket_tier_id = match form.ticket_tier_id {
        Some(tier_id) => {
            let Some(tier) = tiers.iter().find(|t| t.id == tier_id && !t.is_hidden) else {
                invalid!(ticket_tier_id => lang::get!("Selected ticket tier does not belong to this event."));
            };

            if tier.effective_remaining(shared_remaining) > 0 {
                invalid!(ticket_tier_id => lang::get!("Tickets are still available for this tier."));
            }

            Some(tier.id)
        }
        None => {
            if event.public_effective_remaining(&tiers, now_ts) > 0 {
                invalid!(email => lang::get!("Tickets are still available for this event."));
            }

            None
        }
    };

    let inserted = create!(WaitlistEntry {
        event_id: event.id,
        ticket_tier_id,
        name,
        email,
        notified_at: None::<Timestamp>,
    })
    .await;

    match inserted {
        Ok(_) => {}
        Err(err) if db::is_unique_violation(&err) => {}
        Err(err) => return Err(err),
    }

    // Always show the same confirmation so repeat signups do not leak who is on the list.
    inertia::flash("toast", lang::get!(WAITLIST_JOINED_TOAST))?;

    Ok(redirect!(events::show, &event))
}

pub async fn notify(Authenticated(user): Authenticated<User>, event: Event) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    if !event.published {
        invalid!(waitlist => "Publish this event before notifying waitlisted guests.");
    }

    let _ = orders::release_all_expired().await;

    let remaining = total_remaining_for_event(event.id).await?;
    if remaining <= 0 {
        invalid!(waitlist => "No tickets are currently available to reopen for the waitlist.");
    }

    let unnotified_count = WaitlistEntry::query()
        .filter(WaitlistEntry::event_id.eq(event.id) & WaitlistEntry::notified_at.is_null())
        .count()
        .await?;

    if unnotified_count == 0 {
        invalid!(waitlist => "There are no unnotified guests waiting for tickets.");
    }

    NotifyWaitlistJob { event_id: event.id }.dispatch().await?;

    inertia::flash(
        "toast",
        format!("Queued waitlist notification email(s) for {unnotified_count} guest(s)."),
    )?;

    Ok(redirect!(dashboard::show, &event))
}

pub async fn dispatch_if_reopened(event_id: i64) -> laravel::Result<bool> {
    let Some(event) = Event::find(event_id).await? else {
        return Ok(false);
    };

    if !event.published {
        return Ok(false);
    }

    let remaining = total_remaining_for_event(event_id).await?;
    if remaining <= 0 {
        return Ok(false);
    }

    let has_unnotified = WaitlistEntry::query()
        .filter(WaitlistEntry::event_id.eq(event_id) & WaitlistEntry::notified_at.is_null())
        .exists()
        .await?;

    if !has_unnotified {
        return Ok(false);
    }

    NotifyWaitlistJob { event_id }.dispatch().await?;

    Ok(true)
}

pub async fn total_remaining_for_event(event_id: i64) -> laravel::Result<i64> {
    let Some(event) = Event::find(event_id).await? else {
        return Ok(0);
    };

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event_id))
        .get()
        .await?;

    Ok(event.public_effective_remaining(&tiers, laravel::now().timestamp()))
}
