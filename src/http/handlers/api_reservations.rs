use std::collections::BTreeMap;

use laravel::prelude::*;
use laravel::url;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::orders::{self, ReserveError, ReserveRequest};
use crate::http::handlers::orders as order_handlers;
use crate::models::Event;

#[laravel::input]
#[validate(anyone)]
pub struct ApiReserveInput {
    #[validate(min_value(1))]
    pub ticket_tier_id: i64,
    #[validate(required, max_length(120))]
    pub buyer_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub buyer_email: String,
    #[validate(min_value(1), max_value(20))]
    pub quantity: i32,
    #[validate(max_length(40))]
    pub promo_code: Option<String>,
    #[validate(max_length(40))]
    pub access_code: Option<String>,
    #[serde(default)]
    pub answers: BTreeMap<String, Option<String>>,
    #[serde(default)]
    pub addons: BTreeMap<String, i32>,
}

pub async fn store(
    event: Event,
    input: ValidRequest<ApiReserveInput>,
) -> laravel::Result<(StatusCode, Json<serde_json::Value>)> {
    let (input, request) = input.into_parts();
    let result = orders::reserve(ReserveRequest {
        event_id: event.id,
        ticket_tier_id: input.ticket_tier_id,
        buyer_name: input.buyer_name,
        buyer_email: input.buyer_email,
        quantity: input.quantity,
        client_ip: request.ip_network().to_string(),
        promo_code: input.promo_code,
        access_code: input.access_code,
        answers: input.answers,
        addons: input.addons,
    })
    .await;

    match result {
        Ok(order) => {
            let order_url = url::signed_route(order_handlers::show, &order)?;

            Ok((
                StatusCode::CREATED,
                Json(json!({
                    "reference": order.reference,
                    "order_url": order_url,
                    "status": order.status,
                    "quantity": order.quantity,
                    "promo_code": order.promo_code,
                    "discount_sen": order.discount_sen,
                    "addons_total_sen": order.addons_total_sen,
                    "total_sen": order.total_sen,
                    "hold_expires_at": order.hold_expires_at.to_string(),
                })),
            ))
        }
        Err(ReserveError::EventNotPublished) => Ok((
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "event_not_found",
                "message": "Event is not published.",
            })),
        )),
        Err(ReserveError::SoldOut) => Ok((
            StatusCode::CONFLICT,
            Json(json!({
                "error": "sold_out",
                "message": "Not enough tickets remaining in this tier.",
            })),
        )),
        Err(ReserveError::AddonSoldOut(name)) => Ok((
            StatusCode::CONFLICT,
            Json(json!({
                "error": "addon_sold_out",
                "message": format!("Not enough stock remaining for add-on '{name}'."),
            })),
        )),
        Err(ReserveError::ExceedsOrderLimit(max)) => Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "exceeds_order_limit",
                "message": format!("Maximum {max} tickets per order."),
            })),
        )),
        Err(ReserveError::TooManyPendingHolds) => Ok((
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({
                "error": "too_many_pending_holds",
                "message": "Too many active pending holds for this email on this event.",
            })),
        )),
        Err(ReserveError::TooManyHoldsFromNetwork) => Ok((
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({
                "error": "too_many_holds_from_network",
                "message": "Too many active pending holds from this network for this event.",
            })),
        )),
        Err(ReserveError::FreeOrderLimitReached) => Ok((
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({
                "error": "free_order_limit_reached",
                "message": "The free ticket limit for this event has been reached.",
            })),
        )),
        Err(ReserveError::AccessCodeRequired) => Ok((
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": "access_code_required",
                "message": "A valid access code is required to reserve this invite-only ticket tier.",
            })),
        )),
        Err(ReserveError::SalesNotStarted) => Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "sales_not_started",
                "message": "Ticket sales for this tier have not started yet.",
            })),
        )),
        Err(ReserveError::SalesEnded) => Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "sales_ended",
                "message": "Ticket sales for this tier have ended.",
            })),
        )),
        Err(ReserveError::TierNotFound) => Ok((
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "tier_not_found",
                "message": "Ticket tier not found for this event.",
            })),
        )),
        Err(ReserveError::InvalidPromoCode(message)) => Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "invalid_promo_code",
                "message": message,
            })),
        )),
        Err(ReserveError::InvalidAnswers(errors)) => Err(errors.into()),
        Err(ReserveError::InvalidAddons(errors)) => Err(errors.into()),
        Err(ReserveError::Unexpected(err)) => Err(err),
    }
}
