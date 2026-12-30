use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{InvalidInput, ValidRequest, invalid};
use serde_json::json;

use crate::actions::orders;
use crate::http::handlers::{dashboard, events};
use crate::models::{Event, EventPolicy, MAX_PROMO_CODE_LEN, PromoCode, PromoDiscountType, TicketTier, User};

const MAX_FIXED_DISCOUNT_SEN: i64 = 100_000_000;

#[laravel::input]
#[validate(authorize(EventPolicy::manage, route))]
pub struct PromoCodeInput {
    #[validate(required, max_length(40))]
    pub code: String,
    pub discount_type: PromoDiscountType,
    #[serde(default)]
    pub discount_value: i64,
    pub ticket_tier_id: Option<i64>,
    pub max_redemptions: Option<i32>,
    #[validate(max_length(64))]
    pub expires_at: Option<String>,
    #[serde(default = "default_active")]
    pub is_active: bool,
}

fn default_active() -> bool {
    true
}

#[laravel::input]
#[validate(anyone)]
pub struct PreviewPromoCode {
    #[validate(required, max_length(40))]
    pub code: String,
    #[validate(min_value(1))]
    pub ticket_tier_id: i64,
    #[validate(min_value(1), max_value(20))]
    pub quantity: i32,
    #[validate(max_length(40))]
    pub access_code: Option<String>,
}

struct NormalizedPromo {
    code: String,
    discount_type: PromoDiscountType,
    discount_value: i64,
    ticket_tier_id: Option<i64>,
    max_redemptions: Option<i32>,
    expires_at: Option<Timestamp>,
    is_active: bool,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<PromoCodeInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let normalized = validate_promo_fields(&event, &form).await?;

    let duplicate = PromoCode::query()
        .filter(PromoCode::event_id.eq(event.id) & PromoCode::code.eq(&normalized.code))
        .exists()
        .await?;
    if duplicate {
        invalid!(code => format!("Promo code '{}' already exists for this event.", normalized.code));
    }

    let created = create!(PromoCode {
        event_id: event.id,
        ticket_tier_id: normalized.ticket_tier_id,
        code: normalized.code.clone(),
        discount_type: normalized.discount_type,
        discount_value: normalized.discount_value,
        max_redemptions: normalized.max_redemptions,
        expires_at: normalized.expires_at,
        is_active: normalized.is_active,
    })
    .await;

    match created {
        Ok(_) => {}
        Err(err) if db::is_unique_violation(&err) => {
            invalid!(code => format!("Promo code '{}' already exists for this event.", normalized.code));
        }
        Err(err) => return Err(err),
    }

    inertia::flash("toast", format!("Promo code '{}' added.", normalized.code))?;

    Ok(redirect!(dashboard::show, &event))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    event: Event,
    input: ValidRequest<PromoCodeInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let (form, request) = input.into_parts();
    let promo: PromoCode = request.model("promo_code").await?;
    if promo.event_id != event.id {
        return Err(laravel::abort(404));
    }

    let normalized = validate_promo_fields(&event, &form).await?;

    let duplicate = PromoCode::query()
        .filter(PromoCode::event_id.eq(event.id) & PromoCode::code.eq(&normalized.code) & PromoCode::id.ne(promo.id))
        .exists()
        .await?;
    if duplicate {
        invalid!(code => format!("Promo code '{}' already exists for this event.", normalized.code));
    }

    let now_ts = laravel::now().timestamp();
    let discount_type_str = normalized.discount_type.as_str();
    let event_id = event.id;
    let promo_id = promo.id;

    let updated_result = if let Some(max) = normalized.max_redemptions {
        db::query!(
            "UPDATE promo_codes
             SET ticket_tier_id = {normalized.ticket_tier_id},
                 code = {normalized.code},
                 discount_type = {discount_type_str},
                 discount_value = {normalized.discount_value},
                 max_redemptions = {max},
                 expires_at = {normalized.expires_at},
                 is_active = {normalized.is_active},
                 updated_at = {now_ts}
             WHERE id = {promo_id} AND event_id = {event_id} AND redeemed_count <= {max}"
        )
        .update()
        .await
    } else {
        db::query!(
            "UPDATE promo_codes
             SET ticket_tier_id = {normalized.ticket_tier_id},
                 code = {normalized.code},
                 discount_type = {discount_type_str},
                 discount_value = {normalized.discount_value},
                 max_redemptions = NULL,
                 expires_at = {normalized.expires_at},
                 is_active = {normalized.is_active},
                 updated_at = {now_ts}
             WHERE id = {promo_id} AND event_id = {event_id}"
        )
        .update()
        .await
    };

    let updated = match updated_result {
        Ok(rows) => rows,
        Err(err) if db::is_unique_violation(&err) => {
            invalid!(code => format!("Promo code '{}' already exists for this event.", normalized.code));
        }
        Err(err) => return Err(err),
    };

    if updated == 0 {
        let current = PromoCode::find(promo_id).await?;
        let Some(current) = current.filter(|p| p.event_id == event_id) else {
            return Err(laravel::abort(404));
        };
        invalid!(
            max_redemptions => format!(
                "Maximum redemptions cannot be lower than the {} redemption(s) already used.",
                current.redeemed_count
            )
        );
    }

    inertia::flash("toast", format!("Promo code '{}' updated.", normalized.code))?;

    Ok(redirect!(dashboard::show, &event))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    event: Event,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let promo: PromoCode = request.model("promo_code").await?;
    if promo.event_id != event.id {
        return Err(laravel::abort(404));
    }

    let code = promo.code.clone();
    promo.delete().await?;

    inertia::flash(
        "toast",
        format!("Promo code '{code}' removed. Existing orders keep their applied discount snapshot."),
    )?;

    Ok(redirect!(dashboard::show, &event))
}

pub async fn preview(
    event: Event,
    ticketing: laravel::config::Section<crate::config::ticketing::Ticketing>,
    input: ValidRequest<PreviewPromoCode>,
) -> laravel::Result<Json<serde_json::Value>> {
    let (form, request) = input.into_parts();
    crate::support::custom_domains::ensure_event_matches_request_host(&request, &event, &ticketing).await?;
    if !event.published {
        return Err(laravel::abort(404));
    }

    let code = PromoCode::normalize_code(&form.code);
    let Some(tier) = TicketTier::query()
        .filter(TicketTier::id.eq(form.ticket_tier_id) & TicketTier::event_id.eq(event.id))
        .first()
        .await?
    else {
        return Ok(Json(json!({
            "valid": false,
            "code": code,
            "discount_type": null,
            "discount_sen": 0,
            "subtotal_sen": 0,
            "final_total_sen": 0,
            "message": "Selected ticket tier was not found for this event.",
        })));
    };

    let now_ts = laravel::now().timestamp();
    if tier.is_hidden {
        let access_ok = form
            .access_code
            .as_deref()
            .is_some_and(|raw| tier.matches_access_code(raw));
        let promo_unlock_ok = if !access_ok && tier.price_sen > 0 {
            orders::promo_unlocks_hidden_tier(event.id, tier.id, &code, now_ts).await?
        } else {
            false
        };

        if !access_ok && !promo_unlock_ok {
            return Ok(Json(json!({
                "valid": false,
                "code": code,
                "discount_type": null,
                "discount_sen": 0,
                "subtotal_sen": 0,
                "final_total_sen": 0,
                "message": "Selected ticket tier was not found for this event.",
            })));
        }
    }

    let subtotal_sen = tier.price_sen * i64::from(form.quantity);
    if subtotal_sen == 0 {
        return Ok(Json(json!({
            "valid": false,
            "code": code,
            "discount_type": null,
            "discount_sen": 0,
            "subtotal_sen": 0,
            "final_total_sen": 0,
            "message": "Promo codes cannot be applied to free tickets.",
        })));
    }

    match orders::validate_promo_code(event.id, tier.id, &code, subtotal_sen, now_ts).await? {
        Ok((promo, discount_sen)) => {
            let pre_tax_total_sen = (subtotal_sen - discount_sen).max(0);
            let (tax_sen, final_total_sen) = if event.is_free {
                (0_i64, 0_i64)
            } else {
                orders::compute_tax_sen(pre_tax_total_sen, event.tax_rate_bps, event.tax_inclusive)
            };
            let message = match promo.discount_type {
                PromoDiscountType::Comp => "100% complimentary promo code applied.".to_owned(),
                PromoDiscountType::Percentage => format!("{}% discount applied.", promo.discount_value),
                PromoDiscountType::Fixed if discount_sen >= subtotal_sen && subtotal_sen > 0 => {
                    "Discount covers the full ticket total.".to_owned()
                }
                PromoDiscountType::Fixed => format!("Fixed discount applied ({}).", promo.code),
            };

            Ok(Json(json!({
                "valid": true,
                "code": promo.code,
                "discount_type": promo.discount_type,
                "discount_sen": discount_sen,
                "subtotal_sen": subtotal_sen,
                "tax_sen": tax_sen,
                "final_total_sen": final_total_sen,
                "message": message,
            })))
        }
        Err(err) => {
            let (tax_sen, final_total_sen) = if event.is_free {
                (0_i64, 0_i64)
            } else {
                orders::compute_tax_sen(subtotal_sen, event.tax_rate_bps, event.tax_inclusive)
            };
            Ok(Json(json!({
                "valid": false,
                "code": code,
                "discount_type": null,
                "discount_sen": 0,
                "subtotal_sen": subtotal_sen,
                "tax_sen": tax_sen,
                "final_total_sen": final_total_sen,
                "message": err.message(),
            })))
        }
    }
}

async fn validate_promo_fields(event: &Event, form: &PromoCodeInput) -> laravel::Result<NormalizedPromo> {
    let mut errors = InvalidInput::new();

    let code = PromoCode::normalize_code(&form.code);
    if code.is_empty() {
        errors.add("code", "Promo code is required.");
    } else if code.len() > MAX_PROMO_CODE_LEN {
        errors.add(
            "code",
            format!("Promo code must be {MAX_PROMO_CODE_LEN} characters or fewer."),
        );
    } else if !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        errors.add(
            "code",
            "Promo code may only contain letters, numbers, hyphens, and underscores.",
        );
    }

    let discount_value = match form.discount_type {
        PromoDiscountType::Percentage => {
            if !(1..=100).contains(&form.discount_value) {
                errors.add("discount_value", "Percentage discount must be between 1 and 100.");
            }
            form.discount_value
        }
        PromoDiscountType::Fixed => {
            if !(1..=MAX_FIXED_DISCOUNT_SEN).contains(&form.discount_value) {
                errors.add(
                    "discount_value",
                    format!("Fixed discount must be between 1 and {MAX_FIXED_DISCOUNT_SEN} minor units (sen/cent)."),
                );
            }
            form.discount_value
        }
        PromoDiscountType::Comp => 100_i64,
    };

    if let Some(max) = form.max_redemptions
        && max < 1
    {
        errors.add("max_redemptions", "Maximum redemptions must be at least 1.");
    }

    if let Some(tier_id) = form.ticket_tier_id {
        let belongs = TicketTier::query()
            .filter(TicketTier::id.eq(tier_id) & TicketTier::event_id.eq(event.id))
            .exists()
            .await?;
        if !belongs {
            errors.add("ticket_tier_id", "Selected ticket tier does not belong to this event.");
        }
    }

    let expires_at = match form
        .expires_at
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => {
            let parsed = events::parse_event_datetime(raw, &event.timezone);
            if parsed.is_none() {
                errors.add("expires_at", "Enter a valid expiration date and time.");
            }
            parsed
        }
        None => None,
    };

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(NormalizedPromo {
        code,
        discount_type: form.discount_type,
        discount_value,
        ticket_tier_id: form.ticket_tier_id,
        max_redemptions: form.max_redemptions,
        expires_at,
        is_active: form.is_active,
    })
}
