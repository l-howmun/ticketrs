use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::orders;
use crate::config::ticketing::Ticketing;
use crate::models::{Event, PublicTicketTierView, TicketTier, User};
use crate::support::{custom_domains, media};

pub async fn show(event: Event, ticketing: Section<Ticketing>, request: Request) -> laravel::Result<Page> {
    custom_domains::ensure_event_matches_request_host(&request, &event, &ticketing).await?;

    if !event.published {
        return Err(laravel::abort(404));
    }

    let _ = orders::release_all_expired().await;

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .order_by(TicketTier::sort_order.asc())
        .order_by(TicketTier::id.asc())
        .get()
        .await?;

    let now_ts = laravel::now().timestamp();
    let shared_remaining = event.shared_remaining(&tiers);
    let public_tiers: Vec<PublicTicketTierView> = tiers
        .into_iter()
        .filter(|t| !t.is_hidden)
        .map(|t| PublicTicketTierView::from_tier(t, now_ts, shared_remaining))
        .collect();

    let owner = match event.user_id {
        Some(owner_id) => User::find(owner_id).await?,
        None => None,
    };
    let brand_color = owner.as_ref().and_then(User::normalized_brand_color);

    let on_custom_domain = custom_domains::resolve_organizer(&request, &ticketing).await?.is_some();
    let public_event_url = if on_custom_domain {
        format!("{}/events/{}", request.origin().trim_end_matches('/'), event.slug)
    } else {
        media::absolute_app_url(&format!("/events/{}", event.slug))
    };

    head::merge(Head::new().title(&event.title).hidden_from_robots());

    Ok(inertia::render(
        "Events/Embed",
        props! {
            event,
            tiers => public_tiers,
            brandColor => brand_color,
            publicEventUrl => public_event_url,
            sharedRemaining => shared_remaining,
        },
    ))
}
