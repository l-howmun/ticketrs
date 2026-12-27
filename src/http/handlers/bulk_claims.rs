use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use crate::actions::bulk_batches::{self, ClaimError};
use crate::config::ticketing::Ticketing;
use crate::http::handlers::ticket_passes;
use crate::models::{BulkBatch, Event, TicketTier, User};
use crate::support::{custom_domains, media};

#[laravel::input]
#[validate(anyone)]
pub struct ClaimBulkSeat {
    #[validate(required, max_length(120))]
    pub attendee_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub attendee_email: String,
}

pub async fn show(
    Params(token): Params<String>,
    ticketing: Section<Ticketing>,
    request: Request,
) -> laravel::Result<Page> {
    let Some(batch) = BulkBatch::first_where(BulkBatch::claim_token.eq(token.as_str())).await? else {
        return Err(laravel::abort(404));
    };
    let event = Event::find_or_fail(batch.event_id).await?;
    custom_domains::ensure_event_matches_request_host(&request, &event, &ticketing).await?;
    let tier = TicketTier::find_or_fail(batch.ticket_tier_id).await?;
    let brand_color = match event.user_id {
        Some(owner_id) => User::find(owner_id)
            .await?
            .as_ref()
            .and_then(User::normalized_brand_color),
        None => None,
    };
    let cover_image_url = media::public_url(event.cover_image_path.as_deref());

    Ok(inertia::render(
        "BulkBatches/Claim",
        props! {
            batch => json!({
                "code": batch.code,
                "company_name": batch.company_name,
                "quantity": batch.quantity,
                "claimed_count": batch.claimed_count,
                "remaining_claims": batch.remaining_claims(),
                "status": batch.status,
                "claims_enabled": batch.claims_enabled,
                "can_claim": batch.can_claim(),
            }),
            claimUrl => format!("/claim/{token}"),
            event => json!({
                "title": event.title,
                "slug": event.slug,
                "venue": event.venue,
                "city": event.city,
                "starts_at": event.starts_at.to_string(),
                "ends_at": event.ends_at.map(|ts| ts.to_string()),
                "timezone": event.timezone,
                "organizer_name": event.organizer_name,
                "cover_image_url": cover_image_url,
            }),
            tier => json!({
                "name": tier.name,
                "description": tier.description,
            }),
            brandColor => brand_color,
        },
    ))
}

pub async fn store(
    Params(token): Params<String>,
    ticketing: Section<Ticketing>,
    input: ValidRequest<ClaimBulkSeat>,
) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    let Some(batch) = BulkBatch::first_where(BulkBatch::claim_token.eq(token.as_str())).await? else {
        return Err(laravel::abort(404));
    };
    let event = Event::find_or_fail(batch.event_id).await?;
    custom_domains::ensure_event_matches_request_host(&request, &event, &ticketing).await?;

    let claimed = match bulk_batches::claim_seat(&token, form.attendee_name, form.attendee_email).await {
        Ok(claimed) => claimed,
        Err(ClaimError::NotFound) => return Err(laravel::abort(404)),
        Err(ClaimError::NotPaid) => {
            invalid!(attendee_email => lang::get!("This sponsor batch has not been paid yet."));
        }
        Err(ClaimError::Paused) => {
            invalid!(attendee_email => lang::get!("Claiming is currently paused for this sponsor batch."));
        }
        Err(ClaimError::Full) => {
            invalid!(attendee_email => lang::get!("All seats in this sponsor batch have already been claimed."));
        }
        Err(ClaimError::DuplicateEmail) => {
            invalid!(attendee_email => lang::get!("This email address has already claimed a seat in this batch."));
        }
        Err(ClaimError::Unexpected(err)) => return Err(err),
    };

    inertia::flash(
        "toast",
        lang::get!("Seat claimed! Your signed QR pass is ready below and has been emailed to you."),
    )?;

    Ok(Redirect::to(url::signed_route(
        ticket_passes::show,
        &claimed.ticket.code,
    )?))
}
