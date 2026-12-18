use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::workflow;

use crate::config::ticketing::Ticketing;
use crate::models::{Event, Order, OrderStatus, Ticket, TicketTier};
use crate::services::ticket_signer;
use crate::workflows::{HoldReservation, PaymentSignal, payment_token};

const MAX_PENDING_HOLDS_PER_BUYER_PER_EVENT: u64 = 2;

#[derive(Debug, thiserror::Error)]
pub enum ReserveError {
    #[error("This event is not currently open for ticket reservations.")]
    EventNotPublished,
    #[error("The selected ticket tier does not belong to this event.")]
    TierNotFound,
    #[error("Quantity exceeds the per-order limit of {0} tickets.")]
    ExceedsOrderLimit(i32),
    #[error("You already have active pending holds for this event. Complete or cancel them first.")]
    TooManyPendingHolds,
    #[error("Sold out — not enough tickets remaining in this tier.")]
    SoldOut,
    #[error("{0}")]
    Unexpected(laravel::Error),
}

impl From<laravel::Error> for ReserveError {
    fn from(err: laravel::Error) -> Self {
        Self::Unexpected(err)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebhookOutcome {
    Processed,
    Duplicate,
    OrderNotFound,
}

pub struct ReserveRequest {
    pub event_id: i64,
    pub ticket_tier_id: i64,
    pub buyer_name: String,
    pub buyer_email: String,
    pub quantity: i32,
}

pub async fn reserve(req: ReserveRequest) -> Result<Order, ReserveError> {
    let event = Event::find(req.event_id)
        .await?
        .filter(|e| e.published)
        .ok_or(ReserveError::EventNotPublished)?;

    let tier = TicketTier::query()
        .filter(TicketTier::id.eq(req.ticket_tier_id) & TicketTier::event_id.eq(event.id))
        .first()
        .await?
        .ok_or(ReserveError::TierNotFound)?;

    if req.quantity < 1 || req.quantity > tier.max_per_order {
        return Err(ReserveError::ExceedsOrderLimit(tier.max_per_order));
    }

    let hold_seconds = laravel::config().section::<Ticketing>().hold_seconds;
    let now = laravel::now();
    let now_ts = now.timestamp();
    let hold_expires_at = now.plus(hold_seconds.seconds()).timestamp();
    let reference = generate_order_reference();
    let total_sen = tier.price_sen * i64::from(req.quantity);

    if total_sen > 0 {
        let active_holds = Order::query()
            .filter(
                Order::event_id.eq(event.id)
                    & Order::buyer_email.eq(&req.buyer_email)
                    & Order::status.eq(OrderStatus::Pending)
                    & Order::hold_expires_at.gt(now_ts),
            )
            .count()
            .await?;

        if active_holds >= MAX_PENDING_HOLDS_PER_BUYER_PER_EVENT {
            return Err(ReserveError::TooManyPendingHolds);
        }
    }

    let reserved: Option<Order> = db::transaction_with_attempts(5, async |tx| {
        let updated = db::query!(
            tx,
            "UPDATE ticket_tiers
             SET remaining = remaining - {req.quantity}, updated_at = {now_ts}
             WHERE id = {tier.id} AND event_id = {req.event_id} AND remaining >= {req.quantity}"
        )
        .update()
        .await?;

        if updated == 0 {
            return Ok(None);
        }

        let order = create!(Order {
            reference: reference.clone(),
            event_id: req.event_id,
            ticket_tier_id: tier.id,
            buyer_name: req.buyer_name.clone(),
            buyer_email: req.buyer_email.clone(),
            quantity: req.quantity,
            unit_price_sen: tier.price_sen,
            total_sen,
            status: OrderStatus::Pending,
            hold_expires_at,
        })
        .await?;

        Ok(Some(order))
    })
    .await?;

    let Some(mut order) = reserved else {
        return Err(ReserveError::SoldOut);
    };

    let started = HoldReservation {
        order_id: order.id,
        hold_seconds,
    }
    .start()
    .unique(format!("ticketrs.hold.{}", order.id))
    .claim(payment_token(order.id))
    .attribute("order_ref", &order.reference)
    .await?;

    let run_id = started.id();
    let _ = update!(order {
        workflow_run_id: Some(run_id),
    })
    .await;

    // Free tickets confirm immediately without waiting for an external payment gateway.
    if total_sen == 0 {
        confirm_paid(order.id, "free".to_owned(), format!("FREE-{}", order.reference)).await?;
        let _ = workflow::resume(
            payment_token(order.id),
            PaymentSignal::Paid {
                provider: "free".to_owned(),
                provider_ref: format!("FREE-{}", order.reference),
            },
        )
        .await;

        order = Order::find_or_fail(order.id).await?;
    }

    Ok(order)
}

pub async fn confirm_paid(order_id: i64, provider: String, provider_ref: String) -> laravel::Result<bool> {
    let now_ts = laravel::now().timestamp();

    let minted = db::transaction_with_attempts(5, async |tx| {
        let updated = db::query!(
            tx,
            "UPDATE orders
             SET status = 'paid',
                 paid_at = {now_ts},
                 payment_provider = {provider},
                 payment_ref = {provider_ref},
                 updated_at = {now_ts}
             WHERE id = {order_id} AND status = 'pending'"
        )
        .update()
        .await?;

        if updated == 0 {
            return Ok(false);
        }

        let order = Order::find_or_fail(order_id).await?;

        for _ in 0..order.quantity {
            let code = generate_ticket_code();
            let qr_payload = ticket_signer::sign(&code, order.event_id, order.ticket_tier_id);

            create!(Ticket {
                code,
                order_id: order.id,
                event_id: order.event_id,
                ticket_tier_id: order.ticket_tier_id,
                attendee_name: order.buyer_name.clone(),
                attendee_email: order.buyer_email.clone(),
                qr_payload,
            })
            .await?;
        }

        Ok(true)
    })
    .await?;

    Ok(minted)
}

pub async fn expire_and_release(order_id: i64) -> laravel::Result<bool> {
    release_hold(order_id, "expired").await
}

pub async fn cancel_and_release(order_id: i64) -> laravel::Result<bool> {
    release_hold(order_id, "cancelled").await
}

pub async fn release_all_expired() -> laravel::Result<u64> {
    let now_ts = laravel::now().timestamp();

    let expired_ids: Vec<i64> = Order::query()
        .filter(Order::status.eq(OrderStatus::Pending) & Order::hold_expires_at.le(now_ts))
        .pluck(Order::id)
        .await?;

    let mut released = 0_u64;

    for order_id in expired_ids {
        if expire_and_release(order_id).await? {
            released += 1;
        }
    }

    Ok(released)
}

pub async fn process_payment_webhook(
    provider: &str,
    idempotency_key: &str,
    order_reference: &str,
    payment_status: &str,
    provider_ref: &str,
    raw_payload: &str,
) -> laravel::Result<WebhookOutcome> {
    let Some(order) = Order::first_where(Order::reference.eq(order_reference)).await? else {
        return Ok(WebhookOutcome::OrderNotFound);
    };

    let now_ts = laravel::now().timestamp();
    let inserted = db::query!(
        "INSERT INTO webhook_receipts (provider, idempotency_key, order_reference, payload, processed_at, created_at, updated_at)
         VALUES ({provider}, {idempotency_key}, {order_reference}, {raw_payload}, {now_ts}, {now_ts}, {now_ts})"
    )
    .insert()
    .await;

    match inserted {
        Ok(_) => {}
        Err(err) if db::is_unique_violation(&err) => return Ok(WebhookOutcome::Duplicate),
        Err(err) => return Err(err),
    }

    match payment_status {
        "paid" | "succeeded" | "1" => {
            confirm_paid(order.id, provider.to_owned(), provider_ref.to_owned()).await?;
            let _ = workflow::resume(
                payment_token(order.id),
                PaymentSignal::Paid {
                    provider: provider.to_owned(),
                    provider_ref: provider_ref.to_owned(),
                },
            )
            .await;
        }
        "failed" | "cancelled" | "3" => {
            cancel_and_release(order.id).await?;
            let _ = workflow::resume(payment_token(order.id), PaymentSignal::Cancelled).await;
        }
        _ => {}
    }

    Ok(WebhookOutcome::Processed)
}

pub async fn total_sold_for_event(event: &Event) -> laravel::Result<i64> {
    let count =
        db::query!("SELECT COALESCE(SUM(capacity - remaining), 0) FROM ticket_tiers WHERE event_id = {event.id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);

    Ok(count)
}

async fn release_hold(order_id: i64, target_status: &str) -> laravel::Result<bool> {
    let now_ts = laravel::now().timestamp();

    db::transaction_with_attempts(5, async |tx| {
        let updated = db::query!(
            tx,
            "UPDATE orders
             SET status = {target_status}, updated_at = {now_ts}
             WHERE id = {order_id} AND status = 'pending'"
        )
        .update()
        .await?;

        if updated == 0 {
            return Ok(false);
        }

        let order = Order::find_or_fail(order_id).await?;

        db::query!(
            tx,
            "UPDATE ticket_tiers
             SET remaining = remaining + {order.quantity}, updated_at = {now_ts}
             WHERE id = {order.ticket_tier_id}"
        )
        .update()
        .await?;

        Ok(true)
    })
    .await
}

fn generate_order_reference() -> String {
    let ulid = laravel::str::ulid().to_string().to_uppercase();
    format!("TK-{}", &ulid[ulid.len() - 8..])
}

fn generate_ticket_code() -> String {
    let ulid = laravel::str::ulid().to_string().to_uppercase();
    format!("TKT-{}", &ulid[ulid.len() - 10..])
}
