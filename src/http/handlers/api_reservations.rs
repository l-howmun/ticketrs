use laravel::prelude::*;
use serde_json::json;

use crate::actions::orders::{self, ReserveError, ReserveRequest};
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
}

pub async fn store(
    event: Event,
    Valid(input): Valid<ApiReserveInput>,
) -> laravel::Result<(StatusCode, Json<serde_json::Value>)> {
    let result = orders::reserve(ReserveRequest {
        event_id: event.id,
        ticket_tier_id: input.ticket_tier_id,
        buyer_name: input.buyer_name,
        buyer_email: input.buyer_email,
        quantity: input.quantity,
    })
    .await;

    match result {
        Ok(order) => Ok((
            StatusCode::CREATED,
            Json(json!({
                "reference": order.reference,
                "status": order.status,
                "quantity": order.quantity,
                "total_sen": order.total_sen,
                "hold_expires_at": order.hold_expires_at.to_string(),
            })),
        )),
        Err(ReserveError::SoldOut) => Ok((
            StatusCode::CONFLICT,
            Json(json!({
                "error": "sold_out",
                "message": "Not enough tickets remaining in this tier.",
            })),
        )),
        Err(ReserveError::ExceedsOrderLimit(max)) => Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "exceeds_order_limit",
                "message": format!("Maximum {max} tickets per order."),
            })),
        )),
        Err(ReserveError::TierNotFound) => Ok((
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "tier_not_found",
                "message": "Ticket tier not found for this event.",
            })),
        )),
        Err(ReserveError::Unexpected(err)) => Err(err),
    }
}
