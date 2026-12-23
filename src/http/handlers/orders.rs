use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::url;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::orders::{self, ReserveError, ReserveRequest};
use crate::config::services::Stripe;
use crate::http::handlers::{order_calendars, order_cancellations, order_payments, order_receipts, stripe_checkouts};
use crate::models::{Event, EventPolicy, Order, Ticket, TicketTier, User};
use crate::services::stripe;
use crate::support::media;

#[laravel::input]
#[validate(anyone)]
pub struct StoreOrder {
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
    #[serde(default)]
    pub answers: BTreeMap<String, Option<String>>,
}

pub async fn store(event: Event, input: ValidRequest<StoreOrder>) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    let result = orders::reserve(ReserveRequest {
        event_id: event.id,
        ticket_tier_id: form.ticket_tier_id,
        buyer_name: form.buyer_name,
        buyer_email: form.buyer_email,
        quantity: form.quantity,
        client_ip: request.ip_network().to_string(),
        promo_code: form.promo_code,
        answers: form.answers,
    })
    .await;

    let order = match result {
        Ok(order) => order,
        Err(ReserveError::EventNotPublished) => return Err(laravel::abort(404)),
        Err(ReserveError::SoldOut) => {
            invalid!(quantity => "Sold out — not enough tickets left in this tier.");
        }
        Err(ReserveError::ExceedsOrderLimit(max)) => {
            invalid!(quantity => format!("Maximum {max} tickets per order for this tier."));
        }
        Err(ReserveError::TooManyPendingHolds) => {
            invalid!(buyer_email => "You already have active pending holds for this event. Complete or cancel one before reserving more.");
        }
        Err(ReserveError::TooManyHoldsFromNetwork) => {
            invalid!(buyer_email => "Too many unpaid reservations from your network for this event. Complete or cancel one before reserving more.");
        }
        Err(ReserveError::FreeOrderLimitReached) => {
            invalid!(buyer_email => "You've already claimed the maximum number of free tickets for this event.");
        }
        Err(ReserveError::TierNotFound) => {
            invalid!(ticket_tier_id => "Selected ticket tier was not found for this event.");
        }
        Err(ReserveError::InvalidPromoCode(message)) => {
            invalid!(promo_code => message);
        }
        Err(ReserveError::InvalidAnswers(errors)) => return Err(errors.into()),
        Err(ReserveError::Unexpected(err)) => return Err(err),
    };

    if order.is_paid() {
        let message = if order.discount_sen > 0 {
            "Promo code applied — your complimentary tickets are confirmed! Your QR pass is ready."
        } else {
            "Free tickets confirmed immediately! Your QR pass is ready."
        };
        inertia::flash("toast", message)?;
    } else {
        inertia::flash(
            "toast",
            "Tickets atomically reserved! Complete payment before the 10-minute hold expires.",
        )?;
    }

    Ok(Redirect::to(url::signed_route(show, &order)?))
}

pub async fn show(
    auth: Auth<User>,
    order: Order,
    stripe_config: Section<Stripe>,
    request: Request,
) -> laravel::Result<Page> {
    let event = Event::find_or_fail(order.event_id).await?;

    if !request.has_valid_signature() {
        match auth.user().await? {
            Some(user) => user.authorize(EventPolicy::manage, &event).await?,
            None => return Err(laravel::abort(403)),
        }
    }

    let _ = orders::release_all_expired().await;

    let order = Order::find_or_fail(order.id).await?;
    let tier = TicketTier::find_or_fail(order.ticket_tier_id).await?;
    let tickets = Ticket::query()
        .filter(Ticket::order_id.eq(order.id))
        .order_by(Ticket::id.asc())
        .get()
        .await?;

    let remaining_hold_seconds = if order.is_pending() {
        let diff = order.hold_expires_at.as_second() - laravel::now().timestamp().as_second();
        diff.max(0)
    } else {
        0
    };

    let effective_payment_qr_url = if event.payment_provider == "manual_qr" {
        if let Some(event_qr_url) = media::public_url(event.payment_qr_path.as_deref()) {
            Some(event_qr_url)
        } else if let Some(owner_id) = event.user_id {
            User::find(owner_id)
                .await?
                .and_then(|owner| media::public_url(owner.payment_qr_path.as_deref()))
        } else {
            None
        }
    } else {
        None
    };

    let payment_url = url::signed_route(order_payments::store, &order)?;
    let cancel_url = url::signed_route(order_cancellations::store, &order)?;
    let calendar_url = if order.is_paid() {
        Some(url::signed_route(order_calendars::show, &order)?)
    } else {
        None
    };

    let (stripe_checkout_url, stripe_configured) = if order.is_pending() && event.payment_provider == "stripe" {
        let configured = stripe::resolve_secret_key(&event, &stripe_config).await?.is_some();
        (Some(url::signed_route(stripe_checkouts::store, &order)?), configured)
    } else {
        (None, false)
    };

    let receipt_upload_url = if order.is_pending() && event.payment_provider == "manual_qr" {
        Some(url::signed_route(order_receipts::store, &order)?)
    } else {
        None
    };
    let receipt_image_url = if order.receipt_image_path.is_some() {
        Some(url::signed_route(order_receipts::show, &order)?)
    } else {
        None
    };

    Ok(inertia::render(
        "Orders/Show",
        props! {
            order,
            event,
            tier,
            tickets,
            remainingHoldSeconds => remaining_hold_seconds,
            paymentUrl => payment_url,
            cancelUrl => cancel_url,
            calendarUrl => calendar_url,
            paymentQrUrl => effective_payment_qr_url,
            receiptUploadUrl => receipt_upload_url,
            receiptImageUrl => receipt_image_url,
            stripeCheckoutUrl => stripe_checkout_url,
            stripeConfigured => stripe_configured,
        },
    ))
}
