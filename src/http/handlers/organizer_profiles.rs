use laravel::config::Section;
use laravel::head::{self, Head, OgImage, OgType, TwitterCard};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::orders;
use crate::config::ticketing::Ticketing;
use crate::http::handlers::events;
use crate::models::{Event, User};
use crate::support::{custom_domains, media};

pub async fn show(
    Params(handle): Params<String>,
    ticketing: Section<Ticketing>,
    request: Request,
) -> laravel::Result<Page> {
    let normalized = handle.trim().to_ascii_lowercase();
    let Some(organizer) = User::first_where(User::organizer_handle.eq(normalized.as_str())).await? else {
        return Err(laravel::abort(404));
    };

    if !organizer.can_publish_events(&ticketing) {
        return Err(laravel::abort(404));
    }

    if let Some(domain_owner) = custom_domains::resolve_organizer(&request, &ticketing).await?
        && domain_owner.id != organizer.id
    {
        return Err(laravel::abort(404));
    }

    let on_custom_domain = custom_domains::resolve_organizer(&request, &ticketing)
        .await?
        .is_some_and(|owner| owner.id == organizer.id);

    render_organizer_page(organizer, &ticketing, on_custom_domain.then_some(&request)).await
}

pub async fn render_organizer_page(
    organizer: User,
    ticketing: &Ticketing,
    custom_domain_request: Option<&Request>,
) -> laravel::Result<Page> {
    if !organizer.can_publish_events(ticketing) {
        return Err(laravel::abort(404));
    }

    let Some(normalized) = organizer.organizer_handle.clone() else {
        return Err(laravel::abort(404));
    };

    let _ = orders::release_all_expired().await;

    let events_list = Event::query()
        .filter(Event::user_id.eq(Some(organizer.id)) & Event::published.eq(true))
        .with(Event::ticket_tiers)
        .order_by(Event::starts_at.asc())
        .order_by(Event::id.desc())
        .get()
        .await?;

    let now_ts = laravel::now().timestamp();
    let (upcoming, past_cards, available_seats) =
        events::partition_event_cards(events_list, now_ts, |_| Some(normalized.clone()));

    let config = laravel::config();
    let description = organizer
        .organizer_bio
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.squish().limit(200))
        .unwrap_or_else(|| {
            format!(
                "Upcoming and past events hosted by {} on {}.",
                organizer.name, config.app.name
            )
        });
    let og_url = match custom_domain_request {
        Some(request) => format!("{}/", request.origin().trim_end_matches('/')),
        None => media::absolute_app_url(&format!("/o/{normalized}")),
    };

    let mut page_head = Head::new()
        .exact_title(format!("{} (@{}) — {}", organizer.name, normalized, config.app.name))
        .description(&description)
        .og_type(OgType::Website)
        .og_title(format!("{} — {}", organizer.name, config.app.name))
        .og_description(&description)
        .meta("og:url", &og_url);

    if let Some(cover_url) = upcoming
        .iter()
        .chain(past_cards.iter())
        .find_map(|card| card.cover_image_url.as_deref())
    {
        page_head = page_head
            .og_image(OgImage::new(media::absolute_app_url(cover_url)).alt(&organizer.name))
            .twitter_card(TwitterCard::SummaryLargeImage);
    }

    head::merge(page_head);

    let upcoming_count = upcoming.len();
    let past_count = past_cards.len();
    let brand_color = organizer.normalized_brand_color();

    Ok(inertia::render(
        "Organizers/Show",
        props! {
            organizer => json!({
                "name": organizer.name,
                "handle": normalized,
                "bio": organizer.organizer_bio,
                "website": organizer.organizer_website,
                "avatar": organizer.avatar,
                "brandColor": brand_color,
                "customDomain": organizer.organizer_custom_domain,
            }),
            events => upcoming,
            pastEvents => past_cards,
            stats => json!({
                "upcomingCount": upcoming_count,
                "pastCount": past_count,
                "availableSeats": available_seats,
            }),
        },
    ))
}
