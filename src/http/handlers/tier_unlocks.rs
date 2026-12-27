use laravel::config::Section;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::orders;
use crate::config::ticketing::Ticketing;
use crate::models::{Event, PromoCode, PublicTicketTierView, TicketTier};
use crate::support::custom_domains;

#[laravel::input]
#[validate(anyone)]
pub struct StoreTierUnlock {
    #[validate(required, max_length(40))]
    pub code: String,
}

pub async fn store(
    event: Event,
    ticketing: Section<Ticketing>,
    input: ValidRequest<StoreTierUnlock>,
) -> laravel::Result<Json<serde_json::Value>> {
    let (form, request) = input.into_parts();
    custom_domains::ensure_event_matches_request_host(&request, &event, &ticketing).await?;
    if !event.published {
        return Err(laravel::abort(404));
    }

    let _ = orders::release_all_expired().await;

    let code = TicketTier::normalize_access_code(&form.code);
    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .order_by(TicketTier::sort_order.asc())
        .order_by(TicketTier::id.asc())
        .get()
        .await?;

    let now_ts = laravel::now().timestamp();
    let shared_remaining = event.shared_remaining(&tiers);

    let promo_code_normalized = PromoCode::normalize_code(&form.code);
    let (matched_promo_tier_id, matched_promo_code) = if let Some(promo) = PromoCode::query()
        .filter(PromoCode::event_id.eq(event.id) & PromoCode::code.eq(&promo_code_normalized))
        .first()
        .await?
        && let Some(tier_id) = promo.ticket_tier_id
        && promo.is_active
        && !promo.is_expired_at(now_ts)
        && !promo.is_exhausted()
        && tiers.iter().any(|t| t.id == tier_id && t.is_hidden && t.price_sen > 0)
    {
        (Some(tier_id), Some(promo.code))
    } else {
        (None, None)
    };

    let unlocked_views: Vec<PublicTicketTierView> = tiers
        .into_iter()
        .filter(|tier| tier.is_hidden && (tier.matches_access_code(&code) || Some(tier.id) == matched_promo_tier_id))
        .map(|tier| PublicTicketTierView::from_tier(tier, now_ts, shared_remaining))
        .collect();

    if unlocked_views.is_empty() {
        return Ok(Json(json!({
            "unlocked": false,
            "code": code,
            "promo_code": null,
            "tiers": [],
            "message": "Access code did not match any invite-only tiers.",
        })));
    }

    let count = unlocked_views.len();
    Ok(Json(json!({
        "unlocked": true,
        "code": code,
        "promo_code": matched_promo_code,
        "tiers": unlocked_views,
        "message": format!("Unlocked {count} invite-only tier(s)."),
    })))
}
