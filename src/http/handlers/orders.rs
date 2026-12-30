use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;

use crate::actions::orders::{self, ReserveError, ReserveRequest};
use crate::actions::tickets::MAX_SELF_SERVICE_TRANSFERS;
use crate::config::services::{AppleWallet, Billplz, GoogleWallet, HitPay, Stripe, ToyyibPay};
use crate::config::ticketing::Ticketing;
use crate::http::handlers::{
    billplz_checkouts, hitpay_checkouts, order_calendars, order_cancellations, order_invoices, order_payments,
    order_receipts, order_ticket_transfers, order_tickets, stripe_checkouts, ticket_passes, toyyibpay_checkouts,
    wallet_passes,
};
use crate::models::{Event, EventPolicy, Order, OrderAddon, OrderAddonView, Ticket, TicketTier, User};
use crate::services::{billplz, hitpay, stripe, toyyibpay};
use crate::support::{custom_domains, media};

#[derive(Serialize)]
struct OrderTicketView {
    id: i64,
    code: String,
    order_id: i64,
    event_id: i64,
    ticket_tier_id: i64,
    attendee_name: String,
    attendee_email: String,
    qr_payload: String,
    checked_in_at: Option<String>,
    transfer_count: i32,
    transferred_at: Option<String>,
    is_transferred_away: bool,
    pass_url: Option<String>,
    apple_wallet_url: Option<String>,
    google_wallet_url: Option<String>,
    update_url: Option<String>,
    transfer_url: Option<String>,
}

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
    #[validate(max_length(40))]
    pub access_code: Option<String>,
    #[serde(default)]
    pub answers: BTreeMap<String, Option<String>>,
    #[serde(default)]
    pub addons: BTreeMap<String, i32>,
}

pub async fn store(
    event: Event,
    ticketing: Section<Ticketing>,
    input: ValidRequest<StoreOrder>,
) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    custom_domains::ensure_event_matches_request_host(&request, &event, &ticketing).await?;
    let result = orders::reserve(ReserveRequest {
        event_id: event.id,
        ticket_tier_id: form.ticket_tier_id,
        buyer_name: form.buyer_name,
        buyer_email: form.buyer_email,
        quantity: form.quantity,
        client_ip: request.ip_network().to_string(),
        promo_code: form.promo_code,
        access_code: form.access_code,
        answers: form.answers,
        addons: form.addons,
    })
    .await;

    let order = match result {
        Ok(order) => order,
        Err(ReserveError::EventNotPublished) => return Err(laravel::abort(404)),
        Err(ReserveError::SoldOut) => {
            invalid!(quantity => lang::get!("Sold out — not enough tickets left in this tier."));
        }
        Err(ReserveError::AddonSoldOut(name)) => {
            invalid!(addons => lang::get!("Not enough stock remaining for add-on ':name'.", name = name));
        }
        Err(ReserveError::ExceedsOrderLimit(max)) => {
            invalid!(quantity => lang::get!("Maximum :max tickets per order for this tier.", max = max));
        }
        Err(ReserveError::TooManyPendingHolds) => {
            invalid!(buyer_email => lang::get!("You already have active pending holds for this event. Complete or cancel one before reserving more."));
        }
        Err(ReserveError::TooManyHoldsFromNetwork) => {
            invalid!(buyer_email => lang::get!("Too many unpaid reservations from your network for this event. Complete or cancel one before reserving more."));
        }
        Err(ReserveError::FreeOrderLimitReached) => {
            invalid!(buyer_email => lang::get!("You've already claimed the maximum number of free tickets for this event."));
        }
        Err(ReserveError::AccessCodeRequired) => {
            invalid!(access_code => lang::get!("A valid access code is required to reserve this invite-only ticket tier."));
        }
        Err(ReserveError::SalesNotStarted) => {
            invalid!(ticket_tier_id => lang::get!("Ticket sales for this tier have not started yet."));
        }
        Err(ReserveError::SalesEnded) => {
            invalid!(ticket_tier_id => lang::get!("Ticket sales for this tier have ended."));
        }
        Err(ReserveError::TierNotFound) => {
            invalid!(ticket_tier_id => lang::get!("Selected ticket tier was not found for this event."));
        }
        Err(ReserveError::InvalidPromoCode(message)) => {
            invalid!(promo_code => message);
        }
        Err(ReserveError::InvalidAnswers(errors)) => return Err(errors.into()),
        Err(ReserveError::InvalidAddons(errors)) => return Err(errors.into()),
        Err(ReserveError::Unexpected(err)) => return Err(err),
    };

    if order.is_paid() {
        let message = if order.discount_sen > 0 {
            lang::get!("Promo code applied — your complimentary tickets are confirmed! Your QR pass is ready.")
        } else {
            lang::get!("Free tickets confirmed immediately! Your QR pass is ready.")
        };
        inertia::flash("toast", message)?;
    } else {
        let hold_label = format_hold_duration(ticketing.hold_seconds);
        inertia::flash(
            "toast",
            lang::get!(
                "Tickets atomically reserved! Complete payment before the :duration hold expires.",
                duration = hold_label
            ),
        )?;
    }

    Ok(Redirect::to(url::signed_route(show, &order)?))
}

fn format_hold_duration(seconds: i64) -> String {
    if seconds > 0 && seconds % 60 == 0 {
        lang::get!(":count-minute", count = seconds / 60)
    } else {
        lang::get!(":count-second", count = seconds.max(1))
    }
}

pub async fn show(
    auth: Auth<User>,
    order: Order,
    ticketing: Section<Ticketing>,
    stripe_config: Section<Stripe>,
    toyyibpay_config: Section<ToyyibPay>,
    billplz_config: Section<Billplz>,
    request: Request,
) -> laravel::Result<Page> {
    let apple_wallet_configured = laravel::config().section::<AppleWallet>().is_configured();
    let google_wallet_configured = laravel::config().section::<GoogleWallet>().is_configured();
    let event = Event::find_or_fail(order.event_id).await?;
    custom_domains::ensure_event_matches_request_host(&request, &event, &ticketing).await?;

    let is_organizer = match auth.user().await? {
        Some(user) if !request.has_valid_signature() => {
            user.authorize(EventPolicy::manage_finance, &event).await?;
            true
        }
        Some(user) => user.authorize(EventPolicy::manage_finance, &event).await.is_ok(),
        None if !request.has_valid_signature() => return Err(laravel::abort(403)),
        None => false,
    };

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

    let (brand_color, effective_payment_qr_url) = {
        let owner = match event.user_id {
            Some(owner_id) => User::find(owner_id).await?,
            None => None,
        };
        let brand_color = owner.as_ref().and_then(User::normalized_brand_color);
        let payment_qr_url = if event.payment_provider == "manual_qr" {
            if let Some(event_qr_url) = media::public_url(event.payment_qr_path.as_deref()) {
                Some(event_qr_url)
            } else {
                owner
                    .as_ref()
                    .and_then(|owner| media::public_url(owner.payment_qr_path.as_deref()))
            }
        } else {
            None
        };
        (brand_color, payment_qr_url)
    };

    let payment_url = url::signed_route(order_payments::store, &order)?;
    let cancel_url = url::signed_route(order_cancellations::store, &order)?;
    let calendar_url = if order.is_paid() {
        Some(url::signed_route(order_calendars::show, &order)?)
    } else {
        None
    };
    let invoice_url = if order.is_paid() {
        Some(url::signed_route(order_invoices::show, &order)?)
    } else {
        None
    };

    let (stripe_checkout_url, stripe_configured) = if order.is_pending() && event.payment_provider == "stripe" {
        let configured = stripe::resolve_secret_key(&event, &stripe_config).await?.is_some();
        (Some(url::signed_route(stripe_checkouts::store, &order)?), configured)
    } else {
        (None, false)
    };
    let (toyyibpay_checkout_url, toyyibpay_configured) = if order.is_pending() && event.payment_provider == "toyyibpay"
    {
        let configured = event.currency.eq_ignore_ascii_case("MYR")
            && toyyibpay::resolve_credentials(&event, &toyyibpay_config)
                .await?
                .is_some();
        (Some(url::signed_route(toyyibpay_checkouts::store, &order)?), configured)
    } else {
        (None, false)
    };
    let (billplz_checkout_url, billplz_configured) = if order.is_pending() && event.payment_provider == "billplz" {
        let configured = event.currency.eq_ignore_ascii_case("MYR")
            && billplz::resolve_credentials(&event, &billplz_config).await?.is_some();
        (Some(url::signed_route(billplz_checkouts::store, &order)?), configured)
    } else {
        (None, false)
    };
    let (hitpay_checkout_url, hitpay_configured) = if order.is_pending() && event.payment_provider == "hitpay" {
        let hitpay_config = laravel::config().section::<HitPay>().clone();
        let configured = hitpay::resolve_credentials(&event, &hitpay_config).await?.is_some();
        (Some(url::signed_route(hitpay_checkouts::store, &order)?), configured)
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

    let mut ticket_views = Vec::with_capacity(tickets.len());
    for ticket in tickets {
        let is_transferred_away = ticket.is_transferred_away_from(&order);
        let mask_ticket = is_transferred_away && !is_organizer;
        let can_self_manage = order.is_paid() && !ticket.is_checked_in() && !is_transferred_away;

        let qr_payload = if mask_ticket { String::new() } else { ticket.qr_payload };
        let pass_url = if order.is_paid() && !mask_ticket {
            Some(url::signed_route(ticket_passes::show, &ticket.code)?)
        } else {
            None
        };
        let apple_wallet_url = if order.is_paid() && !mask_ticket && apple_wallet_configured {
            Some(url::signed_route(wallet_passes::apple, &ticket.code)?)
        } else {
            None
        };
        let google_wallet_url = if order.is_paid() && !mask_ticket && google_wallet_configured {
            Some(url::signed_route(wallet_passes::google, &ticket.code)?)
        } else {
            None
        };
        let update_url = if can_self_manage {
            Some(url::signed_route(order_tickets::update, (&order, &ticket.code))?)
        } else {
            None
        };
        let transfer_url = if can_self_manage && ticket.transfer_count < MAX_SELF_SERVICE_TRANSFERS {
            Some(url::signed_route(
                order_ticket_transfers::store,
                (&order, &ticket.code),
            )?)
        } else {
            None
        };

        ticket_views.push(OrderTicketView {
            id: ticket.id,
            code: ticket.code,
            order_id: ticket.order_id,
            event_id: ticket.event_id,
            ticket_tier_id: ticket.ticket_tier_id,
            attendee_name: ticket.attendee_name,
            attendee_email: ticket.attendee_email,
            qr_payload,
            checked_in_at: ticket.checked_in_at.map(|ts| ts.to_string()),
            transfer_count: ticket.transfer_count,
            transferred_at: ticket.transferred_at.map(|ts| ts.to_string()),
            is_transferred_away,
            pass_url,
            apple_wallet_url,
            google_wallet_url,
            update_url,
            transfer_url,
        });
    }

    let order_addons: Vec<OrderAddonView> = OrderAddon::query()
        .filter(OrderAddon::order_id.eq(order.id))
        .order_by(OrderAddon::id.asc())
        .get()
        .await?
        .into_iter()
        .map(OrderAddonView::from)
        .collect();

    Ok(inertia::render(
        "Orders/Show",
        props! {
            order,
            event,
            tier,
            orderAddons => order_addons,
            tickets => ticket_views,
            maxTransfers => MAX_SELF_SERVICE_TRANSFERS,
            remainingHoldSeconds => remaining_hold_seconds,
            paymentUrl => payment_url,
            cancelUrl => cancel_url,
            calendarUrl => calendar_url,
            invoiceUrl => invoice_url,
            paymentQrUrl => effective_payment_qr_url,
            receiptUploadUrl => receipt_upload_url,
            receiptImageUrl => receipt_image_url,
            stripeCheckoutUrl => stripe_checkout_url,
            stripeConfigured => stripe_configured,
            toyyibpayCheckoutUrl => toyyibpay_checkout_url,
            toyyibpayConfigured => toyyibpay_configured,
            billplzCheckoutUrl => billplz_checkout_url,
            billplzConfigured => billplz_configured,
            hitpayCheckoutUrl => hitpay_checkout_url,
            hitpayConfigured => hitpay_configured,
            brandColor => brand_color,
        },
    ))
}
