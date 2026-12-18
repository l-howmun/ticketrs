use std::collections::BTreeMap;

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::validation::InvalidInput;
use laravel::workflow;
use serde::{Deserialize, Serialize};

use crate::config::ticketing::Ticketing;
use crate::events::OrderPaid;
use crate::models::{Event, EventQuestion, Order, OrderAnswer, OrderStatus, QuestionFieldType, Ticket, TicketTier};
use crate::services::ticket_signer;
use crate::workflows::{HoldReservation, PaymentSignal, payment_token};

const MAX_PENDING_HOLDS_PER_BUYER_PER_EVENT: u64 = 2;
const MAX_TEXT_ANSWER_CHARS: usize = 500;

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
    #[error("Too many unpaid reservations from your network for this event. Complete or cancel one first.")]
    TooManyHoldsFromNetwork,
    #[error("The free ticket limit for this event has been reached.")]
    FreeOrderLimitReached,
    #[error("Sold out — not enough tickets remaining in this tier.")]
    SoldOut,
    #[error("Registration answers failed validation.")]
    InvalidAnswers(InvalidInput),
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
    /// Paid after the hold lapsed and the tier sold out meanwhile; the buyer needs a refund.
    NeedsRefund,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confirmation {
    Issued,
    AlreadyPaid,
    SoldOut,
    Voided,
}

#[derive(Debug)]
pub enum VoidOutcome {
    Voided(Box<Order>),
    NotPaid(OrderStatus),
    WrongEvent,
}

#[derive(Debug, thiserror::Error)]
pub enum CompOrderError {
    #[error("The selected ticket tier does not belong to this event.")]
    TierNotFound,
    #[error("Quantity must be between 1 and 20 tickets.")]
    InvalidQuantity,
    #[error("Sold out — not enough tickets remaining in this tier.")]
    SoldOut,
    #[error("{0}")]
    Unexpected(laravel::Error),
}

impl From<laravel::Error> for CompOrderError {
    fn from(err: laravel::Error) -> Self {
        Self::Unexpected(err)
    }
}

pub struct CompOrderRequest {
    pub event_id: i64,
    pub ticket_tier_id: i64,
    pub attendee_name: String,
    pub attendee_email: String,
    pub quantity: i32,
}

pub struct ReserveRequest {
    pub event_id: i64,
    pub ticket_tier_id: i64,
    pub buyer_name: String,
    pub buyer_email: String,
    pub quantity: i32,
    pub client_ip: String,
    pub answers: BTreeMap<String, Option<String>>,
}

struct NormalizedAnswer {
    event_question_id: i64,
    question_label: String,
    answer_value: String,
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

    let normalized_answers = validate_and_normalize_answers(event.id, &req.answers).await?;

    let ticketing = laravel::config().section::<Ticketing>().clone();
    let hold_seconds = ticketing.hold_seconds;
    let now = laravel::now();
    let now_ts = now.timestamp();
    let hold_expires_at = now.plus(hold_seconds.seconds()).timestamp();
    let reference = generate_order_reference();
    let total_sen = tier.price_sen * i64::from(req.quantity);

    if total_sen > 0 {
        let active_holds = Order::query().filter(
            Order::event_id.eq(event.id) & Order::status.eq(OrderStatus::Pending) & Order::hold_expires_at.gt(now_ts),
        );

        let by_email = active_holds
            .clone()
            .filter(Order::buyer_email.eq(&req.buyer_email))
            .count()
            .await?;
        if by_email >= MAX_PENDING_HOLDS_PER_BUYER_PER_EVENT {
            return Err(ReserveError::TooManyPendingHolds);
        }

        let by_ip = active_holds
            .filter(Order::client_ip.eq(req.client_ip.as_str()))
            .count()
            .await?;
        if exceeds(by_ip, ticketing.max_active_holds_per_ip) {
            return Err(ReserveError::TooManyHoldsFromNetwork);
        }
    } else {
        let free_claims = Order::query()
            .filter(Order::event_id.eq(event.id) & Order::status.eq(OrderStatus::Paid) & Order::total_sen.eq(0));

        let by_email = free_claims
            .clone()
            .filter(Order::buyer_email.eq(&req.buyer_email))
            .count()
            .await?;
        let by_ip = free_claims
            .filter(Order::client_ip.eq(req.client_ip.as_str()))
            .count()
            .await?;

        if exceeds(by_email, ticketing.max_free_orders_per_email) || exceeds(by_ip, ticketing.max_free_orders_per_ip) {
            return Err(ReserveError::FreeOrderLimitReached);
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
            client_ip: Some(req.client_ip.clone()),
        })
        .await?;

        for answer in &normalized_answers {
            create!(OrderAnswer {
                order_id: order.id,
                event_question_id: Some(answer.event_question_id),
                question_label: answer.question_label.clone(),
                answer_value: answer.answer_value.clone(),
            })
            .await?;
        }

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

/// Marks an order paid and mints its tickets. A payment that lands after the hold lapsed
/// reclaims its seats if the tier still has them, so late payers aren't silently dropped.
pub async fn confirm_paid(order_id: i64, provider: String, provider_ref: String) -> laravel::Result<Confirmation> {
    let now_ts = laravel::now().timestamp();

    let confirmation = db::transaction_with_attempts(5, async |tx| {
        // Lock the order row first so concurrent confirmations and hold releases serialize.
        db::query!(tx, "UPDATE orders SET updated_at = {now_ts} WHERE id = {order_id}")
            .update()
            .await?;

        let order = Order::find_or_fail(order_id).await?;

        match order.status {
            OrderStatus::Paid => return Ok(Confirmation::AlreadyPaid),
            OrderStatus::Voided => return Ok(Confirmation::Voided),
            OrderStatus::Pending => {}
            OrderStatus::Expired | OrderStatus::Cancelled => {
                let reclaimed = db::query!(
                    tx,
                    "UPDATE ticket_tiers
                     SET remaining = remaining - {order.quantity}, updated_at = {now_ts}
                     WHERE id = {order.ticket_tier_id} AND remaining >= {order.quantity}"
                )
                .update()
                .await?;

                if reclaimed == 0 {
                    return Ok(Confirmation::SoldOut);
                }
            }
        }

        db::query!(
            tx,
            "UPDATE orders
             SET status = 'paid',
                 paid_at = {now_ts},
                 payment_provider = {provider},
                 payment_ref = {provider_ref},
                 updated_at = {now_ts}
             WHERE id = {order_id}"
        )
        .update()
        .await?;

        mint_tickets(&order).await?;

        Ok(Confirmation::Issued)
    })
    .await?;

    if confirmation == Confirmation::Issued
        && let Err(error) = (OrderPaid { order_id }).dispatch().await
    {
        tracing::error!(order_id, %error, "Failed to dispatch OrderPaid confirmation email");
    }

    Ok(confirmation)
}

pub async fn void_paid_order(order_id: i64, event_id: i64, reason: Option<String>) -> laravel::Result<VoidOutcome> {
    let now_ts = laravel::now().timestamp();
    let trimmed_reason = reason
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());

    let outcome = db::transaction_with_attempts(5, async |tx| {
        let updated = db::query!(
            tx,
            "UPDATE orders
             SET status = 'voided',
                 voided_at = {now_ts},
                 void_reason = {trimmed_reason},
                 updated_at = {now_ts}
             WHERE id = {order_id} AND event_id = {event_id} AND status = 'paid'"
        )
        .update()
        .await?;

        if updated == 0 {
            let order = Order::find_or_fail(order_id).await?;
            if order.event_id != event_id {
                return Ok(VoidOutcome::WrongEvent);
            }
            return Ok(VoidOutcome::NotPaid(order.status));
        }

        let order = Order::find_or_fail(order_id).await?;

        db::query!(
            tx,
            "UPDATE ticket_tiers
             SET remaining = CASE
                 WHEN remaining + {order.quantity} > capacity THEN capacity
                 ELSE remaining + {order.quantity}
             END,
             updated_at = {now_ts}
             WHERE id = {order.ticket_tier_id} AND event_id = {event_id}"
        )
        .update()
        .await?;

        Ok(VoidOutcome::Voided(Box::new(order)))
    })
    .await?;

    if matches!(outcome, VoidOutcome::Voided(_))
        && let Err(error) = crate::http::handlers::waitlists::dispatch_if_reopened(event_id).await
    {
        tracing::error!(event_id, %error, "Failed to dispatch waitlist notifications after voiding order");
    }

    Ok(outcome)
}

pub async fn issue_comp_order(req: CompOrderRequest) -> Result<Order, CompOrderError> {
    if !(1..=20).contains(&req.quantity) {
        return Err(CompOrderError::InvalidQuantity);
    }

    let tier = TicketTier::query()
        .filter(TicketTier::id.eq(req.ticket_tier_id) & TicketTier::event_id.eq(req.event_id))
        .first()
        .await?
        .ok_or(CompOrderError::TierNotFound)?;

    let now_ts = laravel::now().timestamp();
    let reference = generate_order_reference();
    let payment_ref = format!("COMP-{reference}");

    let issued: Option<Order> = db::transaction_with_attempts(5, async |tx| {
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
            buyer_name: req.attendee_name.clone(),
            buyer_email: req.attendee_email.clone(),
            quantity: req.quantity,
            unit_price_sen: 0_i64,
            total_sen: 0_i64,
            status: OrderStatus::Paid,
            hold_expires_at: now_ts,
            paid_at: Some(now_ts),
            is_comp: true,
            payment_provider: Some("comp".to_owned()),
            payment_ref: Some(payment_ref.clone()),
        })
        .await?;

        mint_tickets(&order).await?;

        Ok(Some(order))
    })
    .await?;

    let Some(order) = issued else {
        return Err(CompOrderError::SoldOut);
    };

    if let Err(error) = (OrderPaid { order_id: order.id }).dispatch().await {
        tracing::error!(order_id = order.id, %error, "Failed to dispatch OrderPaid confirmation email for comp order");
    }

    Ok(order)
}

async fn mint_tickets(order: &Order) -> laravel::Result<()> {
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

    Ok(())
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
    // Scope keys to the order so one organizer can't pre-claim keys meant for another's orders.
    let scoped_key = format!("{order_reference}:{idempotency_key}");
    let inserted = db::query!(
        "INSERT INTO webhook_receipts (provider, idempotency_key, order_reference, payload, processed_at, created_at, updated_at)
         VALUES ({provider}, {scoped_key}, {order_reference}, {raw_payload}, {now_ts}, {now_ts}, {now_ts})"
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
            let confirmation = confirm_paid(order.id, provider.to_owned(), provider_ref.to_owned()).await?;

            if confirmation == Confirmation::SoldOut || confirmation == Confirmation::Voided {
                tracing::error!(
                    order.reference = order.reference.as_str(),
                    provider,
                    ?confirmation,
                    "Payment arrived for a voided order or lapsed sold-out hold; refund required"
                );

                return Ok(WebhookOutcome::NeedsRefund);
            }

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
        "expired" => {
            expire_and_release(order.id).await?;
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

fn exceeds(count: u64, cap: u64) -> bool {
    cap > 0 && count >= cap
}

async fn validate_and_normalize_answers(
    event_id: i64,
    raw_answers: &BTreeMap<String, Option<String>>,
) -> Result<Vec<NormalizedAnswer>, ReserveError> {
    let questions = EventQuestion::query()
        .filter(EventQuestion::event_id.eq(event_id))
        .order_by(EventQuestion::sort_order.asc())
        .order_by(EventQuestion::id.asc())
        .get()
        .await?;

    let mut errors = InvalidInput::new();
    let mut normalized = Vec::with_capacity(questions.len());

    for question in questions {
        let raw = raw_answers
            .get(&question.id.to_string())
            .and_then(|value| value.as_deref())
            .unwrap_or("")
            .trim();
        let field = format!("answers.{}", question.id);

        match question.field_type {
            QuestionFieldType::Text => {
                if raw.is_empty() {
                    if question.is_required {
                        errors.add(field, "This field is required.");
                    }
                    continue;
                }

                if raw.chars().count() > MAX_TEXT_ANSWER_CHARS {
                    errors.add(
                        field,
                        format!("Answer must be {MAX_TEXT_ANSWER_CHARS} characters or fewer."),
                    );
                    continue;
                }

                normalized.push(NormalizedAnswer {
                    event_question_id: question.id,
                    question_label: question.label,
                    answer_value: raw.to_owned(),
                });
            }
            QuestionFieldType::Select => {
                if raw.is_empty() {
                    if question.is_required {
                        errors.add(field, "Please select an option.");
                    }
                    continue;
                }

                let options = question.options();
                if !options.iter().any(|option| option == raw) {
                    errors.add(field, "Please select a valid option.");
                    continue;
                }

                normalized.push(NormalizedAnswer {
                    event_question_id: question.id,
                    question_label: question.label,
                    answer_value: raw.to_owned(),
                });
            }
            QuestionFieldType::Checkbox => {
                let checked = match raw.to_ascii_lowercase().as_str() {
                    "true" | "1" | "yes" | "on" => true,
                    "" | "false" | "0" | "no" | "off" => false,
                    _ => {
                        errors.add(field, "Invalid checkbox selection.");
                        continue;
                    }
                };

                if question.is_required && !checked {
                    errors.add(field, "Please check this box to continue.");
                    continue;
                }

                normalized.push(NormalizedAnswer {
                    event_question_id: question.id,
                    question_label: question.label,
                    answer_value: if checked { "Yes" } else { "No" }.to_owned(),
                });
            }
        }
    }

    if !errors.is_empty() {
        return Err(ReserveError::InvalidAnswers(errors));
    }

    Ok(normalized)
}

fn generate_order_reference() -> String {
    let ulid = laravel::str::ulid().to_string().to_uppercase();
    format!("TK-{}", &ulid[ulid.len() - 8..])
}

fn generate_ticket_code() -> String {
    let ulid = laravel::str::ulid().to_string().to_uppercase();
    format!("TKT-{}", &ulid[ulid.len() - 10..])
}
