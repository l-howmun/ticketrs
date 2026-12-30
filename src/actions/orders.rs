use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::validation::InvalidInput;
use laravel::workflow;
use serde::{Deserialize, Serialize};

use crate::config::ticketing::Ticketing;
use crate::events::{OrderPaid, OrderVoided};
use crate::models::{
    Event, EventAddon, EventQuestion, Order, OrderAddon, OrderAnswer, OrderStatus, PromoCode, QuestionFieldType,
    Ticket, TicketTier,
};
use crate::services::ticket_signer;
use crate::workflows::{HoldReservation, PaymentSignal, payment_token};

const MAX_PENDING_HOLDS_PER_BUYER_PER_EVENT: u64 = 2;
const MAX_TEXT_ANSWER_CHARS: usize = 500;
const MAX_ADDON_QTY_PER_ITEM: i32 = 20;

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
    #[error("A valid access code is required to reserve this invite-only ticket tier.")]
    AccessCodeRequired,
    #[error("Ticket sales for this tier have not started yet.")]
    SalesNotStarted,
    #[error("Ticket sales for this tier have ended.")]
    SalesEnded,
    #[error("Sold out — not enough tickets remaining in this tier.")]
    SoldOut,
    #[error("Not enough stock remaining for add-on '{0}'.")]
    AddonSoldOut(String),
    #[error("{0}")]
    InvalidPromoCode(String),
    #[error("Registration answers failed validation.")]
    InvalidAnswers(InvalidInput),
    #[error("Add-on selection failed validation.")]
    InvalidAddons(InvalidInput),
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
    pub promo_code: Option<String>,
    pub access_code: Option<String>,
    pub answers: BTreeMap<String, Option<String>>,
    pub addons: BTreeMap<String, i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromoValidationError {
    NotFound,
    Inactive,
    Expired,
    TierMismatch,
    Exhausted,
}

impl PromoValidationError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::NotFound => "Promo code not found for this event.",
            Self::Inactive => "This promo code is no longer active.",
            Self::Expired => "This promo code has expired.",
            Self::TierMismatch => "This promo code does not apply to the selected ticket tier.",
            Self::Exhausted => "This promo code has reached its maximum number of redemptions.",
        }
    }
}

pub async fn promo_unlocks_hidden_tier(
    event_id: i64,
    ticket_tier_id: i64,
    raw_code: &str,
    now: laravel::time::Timestamp,
) -> laravel::Result<bool> {
    let normalized = PromoCode::normalize_code(raw_code);
    if normalized.is_empty() {
        return Ok(false);
    }

    let Some(promo) = PromoCode::query()
        .filter(
            PromoCode::event_id.eq(event_id)
                & PromoCode::code.eq(&normalized)
                & PromoCode::ticket_tier_id.eq(Some(ticket_tier_id)),
        )
        .first()
        .await?
    else {
        return Ok(false);
    };

    Ok(promo.is_active && !promo.is_expired_at(now) && !promo.is_exhausted())
}

pub async fn validate_promo_code(
    event_id: i64,
    ticket_tier_id: i64,
    raw_code: &str,
    subtotal_sen: i64,
    now: laravel::time::Timestamp,
) -> laravel::Result<Result<(PromoCode, i64), PromoValidationError>> {
    let normalized = PromoCode::normalize_code(raw_code);
    let Some(promo) = PromoCode::query()
        .filter(PromoCode::event_id.eq(event_id) & PromoCode::code.eq(&normalized))
        .first()
        .await?
    else {
        return Ok(Err(PromoValidationError::NotFound));
    };

    if !promo.is_active {
        return Ok(Err(PromoValidationError::Inactive));
    }

    if promo.is_expired_at(now) {
        return Ok(Err(PromoValidationError::Expired));
    }

    if !promo.applies_to_tier(ticket_tier_id) {
        return Ok(Err(PromoValidationError::TierMismatch));
    }

    if promo.is_exhausted() {
        return Ok(Err(PromoValidationError::Exhausted));
    }

    let discount_sen = promo.compute_discount_sen(subtotal_sen);
    Ok(Ok((promo, discount_sen)))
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

    let now = laravel::now();
    let now_ts = now.timestamp();

    let normalized_access_code = req
        .access_code
        .as_deref()
        .map(TicketTier::normalize_access_code)
        .filter(|code| !code.is_empty());

    let normalized_promo_code = req
        .promo_code
        .as_deref()
        .map(PromoCode::normalize_code)
        .filter(|code| !code.is_empty());

    if tier.is_hidden {
        let access_ok = normalized_access_code
            .as_deref()
            .is_some_and(|code| tier.matches_access_code(code));
        let promo_unlock_ok = if !access_ok && tier.price_sen > 0 {
            if let Some(code) = normalized_promo_code.as_deref() {
                promo_unlocks_hidden_tier(event.id, tier.id, code, now_ts).await?
            } else {
                false
            }
        } else {
            false
        };

        if !access_ok && !promo_unlock_ok {
            return Err(ReserveError::AccessCodeRequired);
        }
    }

    if !tier.has_sales_started_at(now_ts) {
        return Err(ReserveError::SalesNotStarted);
    }

    if tier.has_sales_ended_at(now_ts) {
        return Err(ReserveError::SalesEnded);
    }

    if req.quantity < 1 || req.quantity > tier.max_per_order {
        return Err(ReserveError::ExceedsOrderLimit(tier.max_per_order));
    }

    let normalized_answers = validate_and_normalize_answers(event.id, &req.answers).await?;
    let (normalized_addons, addons_total_sen) =
        validate_and_normalize_addons(event.id, event.is_free, &req.addons).await?;

    let ticketing = laravel::config().section::<Ticketing>().clone();
    let hold_seconds = ticketing.hold_seconds;
    let hold_expires_at = now.plus(hold_seconds.seconds()).timestamp();
    let reference = generate_order_reference();
    let subtotal_sen = tier.price_sen * i64::from(req.quantity);

    let (applied_promo, discount_sen) = match normalized_promo_code.as_deref() {
        Some(_) if subtotal_sen == 0 => {
            return Err(ReserveError::InvalidPromoCode(
                "Promo codes cannot be applied to free tickets.".to_owned(),
            ));
        }
        Some(code) => match validate_promo_code(event.id, tier.id, code, subtotal_sen, now_ts).await? {
            Ok((promo, discount)) => (Some(promo), discount),
            Err(err) => return Err(ReserveError::InvalidPromoCode(err.message().to_owned())),
        },
        None => (None, 0_i64),
    };

    let pre_tax_total_sen = (subtotal_sen - discount_sen).max(0) + addons_total_sen;
    let (tax_sen, total_sen) = if event.is_free {
        (0_i64, 0_i64)
    } else {
        compute_tax_sen(pre_tax_total_sen, event.tax_rate_bps, event.tax_inclusive)
    };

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
    } else if let Some(ref promo) = applied_promo {
        // Capped comp codes enforce their own max_redemptions atomically; uncapped promo comps
        // still apply both per-email and per-IP anti-scalping caps for this code on the event.
        if promo.max_redemptions.is_none() {
            let promo_claims = Order::query().filter(
                Order::event_id.eq(event.id)
                    & Order::promo_code_id.eq(Some(promo.id))
                    & Order::status.eq(OrderStatus::Paid),
            );
            let by_email = promo_claims
                .clone()
                .filter(Order::buyer_email.eq(&req.buyer_email))
                .count()
                .await?;
            let by_ip = promo_claims
                .filter(Order::client_ip.eq(req.client_ip.as_str()))
                .count()
                .await?;
            if exceeds(by_email, ticketing.max_free_orders_per_email)
                || exceeds(by_ip, ticketing.max_free_orders_per_ip)
            {
                return Err(ReserveError::FreeOrderLimitReached);
            }
        }
    } else {
        let free_claims = Order::query().filter(
            Order::event_id.eq(event.id)
                & Order::status.eq(OrderStatus::Paid)
                & Order::total_sen.eq(0)
                & Order::is_comp.eq(false),
        );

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

    let promo_unavailable = AtomicBool::new(false);
    let addon_sold_out_name: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    let promo_code_id = applied_promo.as_ref().map(|p| p.id);
    let promo_code_snapshot = applied_promo.as_ref().map(|p| p.code.clone());

    let reserved_result: laravel::Result<Option<Order>> = db::transaction_with_attempts(5, async |tx| {
        promo_unavailable.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = addon_sold_out_name.lock() {
            *guard = None;
        }

        // Lock the parent event row first so cross-tier reservations serialize on shared capacity.
        db::query!(tx, "UPDATE events SET updated_at = {now_ts} WHERE id = {req.event_id}")
            .update()
            .await?;

        let current_event = Event::find_or_fail(req.event_id).await?;
        if let Some(max_capacity) = current_event.max_capacity {
            let allocated = db::query!(
                tx,
                "SELECT COALESCE(SUM(capacity - remaining), 0) FROM ticket_tiers WHERE event_id = {req.event_id}"
            )
            .scalar::<i64>()
            .await?
            .unwrap_or(0);

            if allocated + i64::from(req.quantity) > i64::from(max_capacity) {
                return Ok(None);
            }
        }

        let updated = db::query!(
            tx,
            "UPDATE ticket_tiers
             SET remaining = remaining - {req.quantity}, updated_at = {now_ts}
             WHERE id = {tier.id}
               AND event_id = {req.event_id}
               AND remaining >= {req.quantity}
               AND (sales_start_at IS NULL OR sales_start_at <= {now_ts})
               AND (sales_end_at IS NULL OR sales_end_at > {now_ts})"
        )
        .update()
        .await?;

        if updated == 0 {
            return Ok(None);
        }

        if let Some(promo_id) = promo_code_id {
            let is_active = true;
            let promo_updated = db::query!(
                tx,
                "UPDATE promo_codes
                 SET redeemed_count = redeemed_count + 1, updated_at = {now_ts}
                 WHERE id = {promo_id}
                   AND event_id = {req.event_id}
                   AND (ticket_tier_id IS NULL OR ticket_tier_id = {tier.id})
                   AND is_active = {is_active}
                   AND (max_redemptions IS NULL OR redeemed_count < max_redemptions)
                   AND (expires_at IS NULL OR expires_at > {now_ts})"
            )
            .update()
            .await?;

            if promo_updated == 0 {
                // Roll back the tier decrement atomically by aborting the transaction.
                promo_unavailable.store(true, Ordering::SeqCst);
                let mut error = InvalidInput::new();
                error.add(
                    "promo_code",
                    "This promo code is no longer available or has reached its maximum number of redemptions.",
                );
                return Err(error.into());
            }
        }

        for addon in &normalized_addons {
            if addon.has_capacity {
                let is_active = true;
                let addon_updated = db::query!(
                    tx,
                    "UPDATE event_addons
                     SET remaining = remaining - {addon.quantity}, updated_at = {now_ts}
                     WHERE id = {addon.event_addon_id}
                       AND event_id = {req.event_id}
                       AND is_active = {is_active}
                       AND remaining >= {addon.quantity}"
                )
                .update()
                .await?;

                if addon_updated == 0 {
                    if let Ok(mut guard) = addon_sold_out_name.lock() {
                        *guard = Some(addon.addon_name.clone());
                    }
                    let mut error = InvalidInput::new();
                    error.add(
                        "addons",
                        format!("Not enough stock remaining for add-on '{}'.", addon.addon_name),
                    );
                    return Err(error.into());
                }
            }
        }

        let order = create!(Order {
            reference: reference.clone(),
            event_id: req.event_id,
            ticket_tier_id: tier.id,
            buyer_name: req.buyer_name.clone(),
            buyer_email: req.buyer_email.clone(),
            quantity: req.quantity,
            unit_price_sen: tier.price_sen,
            promo_code_id,
            promo_code: promo_code_snapshot.clone(),
            discount_sen,
            addons_total_sen,
            tax_sen,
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

        for addon in &normalized_addons {
            create!(OrderAddon {
                order_id: order.id,
                event_addon_id: Some(addon.event_addon_id),
                addon_name: addon.addon_name.clone(),
                unit_price_sen: addon.unit_price_sen,
                quantity: addon.quantity,
                total_sen: addon.total_sen,
            })
            .await?;
        }

        Ok(Some(order))
    })
    .await;

    let reserved = match reserved_result {
        Ok(value) => value,
        Err(_err) if promo_unavailable.load(Ordering::SeqCst) => {
            return Err(ReserveError::InvalidPromoCode(
                "This promo code is no longer available or has reached its maximum number of redemptions.".to_owned(),
            ));
        }
        Err(_err) => {
            if let Some(name) = addon_sold_out_name.lock().ok().and_then(|mut g| g.take()) {
                return Err(ReserveError::AddonSoldOut(name));
            }
            return Err(_err.into());
        }
    };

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

    // Free and 100%-discounted comp orders confirm immediately without an external payment gateway.
    if total_sen == 0 {
        let (provider, prefix) = if applied_promo.is_some() {
            ("promo_comp", "PROMO")
        } else {
            ("free", "FREE")
        };
        let payment_ref = format!("{prefix}-{}", order.reference);
        confirm_paid(order.id, provider.to_owned(), payment_ref.clone()).await?;
        let _ = workflow::resume(
            payment_token(order.id),
            PaymentSignal::Paid {
                provider: provider.to_owned(),
                provider_ref: payment_ref,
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
    let addon_reclaim_sold_out = AtomicBool::new(false);

    let tx_result = db::transaction_with_attempts(5, async |tx| {
        addon_reclaim_sold_out.store(false, Ordering::SeqCst);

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
                db::query!(tx, "UPDATE events SET updated_at = {now_ts} WHERE id = {order.event_id}")
                    .update()
                    .await?;

                let current_event = Event::find_or_fail(order.event_id).await?;
                if let Some(max_capacity) = current_event.max_capacity {
                    let allocated = db::query!(
                        tx,
                        "SELECT COALESCE(SUM(capacity - remaining), 0) FROM ticket_tiers WHERE event_id = {order.event_id}"
                    )
                    .scalar::<i64>()
                    .await?
                    .unwrap_or(0);

                    if allocated + i64::from(order.quantity) > i64::from(max_capacity) {
                        return Ok(Confirmation::SoldOut);
                    }
                }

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

                let mut order_addons: Vec<OrderAddon> = OrderAddon::query()
                    .filter(OrderAddon::order_id.eq(order_id))
                    .get()
                    .await?;
                order_addons.sort_by_key(|item| item.event_addon_id);
                for item in order_addons {
                    if let Some(addon_id) = item.event_addon_id
                        && let Some(addon) = EventAddon::find(addon_id).await?
                        && addon.capacity.is_some()
                    {
                        let addon_reclaimed = db::query!(
                            tx,
                            "UPDATE event_addons
                             SET remaining = remaining - {item.quantity}, updated_at = {now_ts}
                             WHERE id = {addon_id} AND capacity IS NOT NULL AND remaining >= {item.quantity}"
                        )
                        .update()
                        .await?;
                        if addon_reclaimed == 0 {
                            addon_reclaim_sold_out.store(true, Ordering::SeqCst);
                            let mut err = InvalidInput::new();
                            err.add("addons", "Add-on stock exhausted during late payment reclaim.");
                            return Err(err.into());
                        }
                    }
                }

                if let Some(promo_id) = order.promo_code_id {
                    db::query!(
                        tx,
                        "UPDATE promo_codes
                         SET redeemed_count = redeemed_count + 1, updated_at = {now_ts}
                         WHERE id = {promo_id}"
                    )
                    .update()
                    .await?;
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
    .await;

    let confirmation = match tx_result {
        Ok(c) => c,
        Err(_err) if addon_reclaim_sold_out.load(Ordering::SeqCst) => Confirmation::SoldOut,
        Err(err) => return Err(err),
    };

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

        release_order_addons(tx, order_id, now_ts).await?;

        if let Some(promo_id) = order.promo_code_id {
            release_promo_redemption(tx, promo_id, now_ts).await?;
        }

        if order.is_bulk_invoice {
            db::query!(
                tx,
                "UPDATE bulk_batches SET status = 'voided', updated_at = {now_ts} WHERE order_id = {order_id}"
            )
            .update()
            .await?;
        }

        Ok(VoidOutcome::Voided(Box::new(order)))
    })
    .await?;

    if matches!(outcome, VoidOutcome::Voided(_)) {
        if let Err(error) = (OrderVoided { order_id }).dispatch().await {
            tracing::error!(order_id, %error, "Failed to dispatch OrderVoided event");
        }
        if let Err(error) = crate::http::handlers::waitlists::dispatch_if_reopened(event_id).await {
            tracing::error!(event_id, %error, "Failed to dispatch waitlist notifications after voiding order");
        }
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
        db::query!(tx, "UPDATE events SET updated_at = {now_ts} WHERE id = {req.event_id}")
            .update()
            .await?;

        let current_event = Event::find_or_fail(req.event_id).await?;
        if let Some(max_capacity) = current_event.max_capacity {
            let allocated = db::query!(
                tx,
                "SELECT COALESCE(SUM(capacity - remaining), 0) FROM ticket_tiers WHERE event_id = {req.event_id}"
            )
            .scalar::<i64>()
            .await?
            .unwrap_or(0);

            if allocated + i64::from(req.quantity) > i64::from(max_capacity) {
                return Ok(None);
            }
        }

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
            tax_sen: 0_i64,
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
        .filter(
            Order::status.eq(OrderStatus::Pending)
                & Order::hold_expires_at.le(now_ts)
                & Order::is_bulk_invoice.eq(false),
        )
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

                db::query!(
                    "UPDATE orders
                     SET needs_refund_at = {now_ts},
                         needs_refund_ref = {provider_ref},
                         updated_at = {now_ts}
                     WHERE id = {order.id}"
                )
                .update()
                .await?;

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

pub async fn mark_refund_resolved(order_id: i64, event_id: i64) -> laravel::Result<bool> {
    let now_ts = laravel::now().timestamp();
    let updated = db::query!(
        "UPDATE orders
         SET needs_refund_at = NULL,
             needs_refund_ref = NULL,
             updated_at = {now_ts}
         WHERE id = {order_id} AND event_id = {event_id} AND needs_refund_at IS NOT NULL"
    )
    .update()
    .await?;

    Ok(updated > 0)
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
        let is_bulk = false;
        let updated = db::query!(
            tx,
            "UPDATE orders
             SET status = {target_status}, updated_at = {now_ts}
             WHERE id = {order_id} AND status = 'pending' AND is_bulk_invoice = {is_bulk}"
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

        release_order_addons(tx, order_id, now_ts).await?;

        if let Some(promo_id) = order.promo_code_id {
            release_promo_redemption(tx, promo_id, now_ts).await?;
        }

        Ok(true)
    })
    .await
}

async fn release_order_addons(
    tx: &mut db::Transaction<'_>,
    order_id: i64,
    now_ts: laravel::time::Timestamp,
) -> laravel::Result<()> {
    let mut order_addons = OrderAddon::query()
        .filter(OrderAddon::order_id.eq(order_id))
        .get()
        .await?;
    order_addons.sort_by_key(|item| item.event_addon_id);

    for item in order_addons {
        if let Some(addon_id) = item.event_addon_id {
            db::query!(
                tx,
                "UPDATE event_addons
                 SET remaining = CASE
                     WHEN capacity IS NULL THEN NULL
                     WHEN remaining + {item.quantity} > capacity THEN capacity
                     ELSE remaining + {item.quantity}
                 END,
                 updated_at = {now_ts}
                 WHERE id = {addon_id} AND capacity IS NOT NULL"
            )
            .update()
            .await?;
        }
    }

    Ok(())
}

async fn release_promo_redemption(
    tx: &mut db::Transaction<'_>,
    promo_id: i64,
    now_ts: laravel::time::Timestamp,
) -> laravel::Result<()> {
    db::query!(
        tx,
        "UPDATE promo_codes
         SET redeemed_count = CASE WHEN redeemed_count > 0 THEN redeemed_count - 1 ELSE 0 END,
             updated_at = {now_ts}
         WHERE id = {promo_id}"
    )
    .update()
    .await?;

    Ok(())
}

struct NormalizedAddon {
    event_addon_id: i64,
    addon_name: String,
    unit_price_sen: i64,
    quantity: i32,
    total_sen: i64,
    has_capacity: bool,
}

async fn validate_and_normalize_addons(
    event_id: i64,
    event_is_free: bool,
    raw_addons: &BTreeMap<String, i32>,
) -> Result<(Vec<NormalizedAddon>, i64), ReserveError> {
    let active_addons: std::collections::HashMap<i64, EventAddon> = EventAddon::query()
        .filter(EventAddon::event_id.eq(event_id) & EventAddon::is_active.eq(true))
        .get()
        .await?
        .into_iter()
        .map(|addon| (addon.id, addon))
        .collect();

    let mut errors = InvalidInput::new();
    let mut normalized = Vec::new();
    let mut addons_total_sen = 0_i64;

    for (raw_id, &qty) in raw_addons {
        if qty <= 0 {
            continue;
        }
        let field = format!("addons.{raw_id}");
        let Ok(addon_id) = raw_id.trim().parse::<i64>() else {
            errors.add(field, "Invalid add-on identifier.");
            continue;
        };
        let Some(addon) = active_addons.get(&addon_id) else {
            errors.add(field, "Selected add-on is not available for this event.");
            continue;
        };
        if qty > MAX_ADDON_QTY_PER_ITEM || qty > addon.max_per_order {
            errors.add(
                field,
                format!(
                    "Maximum {} of '{}' per order.",
                    addon.max_per_order.min(MAX_ADDON_QTY_PER_ITEM),
                    addon.name
                ),
            );
            continue;
        }
        if event_is_free && addon.price_sen > 0 {
            errors.add(field, "Paid add-ons cannot be attached to free RSVP events.");
            continue;
        }
        let Some(line_total) = addon.price_sen.checked_mul(i64::from(qty)) else {
            errors.add(field, "Add-on price overflow.");
            continue;
        };
        let Some(next_total) = addons_total_sen.checked_add(line_total) else {
            errors.add(field, "Order add-on total overflow.");
            continue;
        };
        addons_total_sen = next_total;

        normalized.push(NormalizedAddon {
            event_addon_id: addon.id,
            addon_name: addon.name.clone(),
            unit_price_sen: addon.price_sen,
            quantity: qty,
            total_sen: line_total,
            has_capacity: addon.capacity.is_some(),
        });
    }

    if !errors.is_empty() {
        return Err(ReserveError::InvalidAddons(errors));
    }

    // Sort by add-on id ascending so concurrent transactions acquire row locks in deterministic order.
    normalized.sort_by_key(|item| item.event_addon_id);

    Ok((normalized, addons_total_sen))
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

pub fn compute_tax_sen(taxable_sen: i64, rate_bps: i32, inclusive: bool) -> (i64, i64) {
    if taxable_sen <= 0 || rate_bps <= 0 {
        return (0_i64, taxable_sen.max(0));
    }
    let taxable = i128::from(taxable_sen);
    let rate = i128::from(rate_bps);
    if inclusive {
        let denom = 10_000_i128 + rate;
        let tax = ((taxable * rate + denom / 2) / denom) as i64;
        (tax, taxable_sen)
    } else {
        let tax = ((taxable * rate + 5_000) / 10_000) as i64;
        (tax, taxable_sen.saturating_add(tax))
    }
}

pub(crate) fn generate_order_reference() -> String {
    let ulid = laravel::str::ulid().to_string().to_uppercase();
    format!("TK-{}", &ulid[ulid.len() - 8..])
}

pub(crate) fn generate_ticket_code() -> String {
    let ulid = laravel::str::ulid().to_string().to_uppercase();
    format!("TKT-{}", &ulid[ulid.len() - 10..])
}
