use app::actions::orders as order_actions;
use app::http::handlers::{orders as order_handlers, stripe_checkouts};
use app::mail::OrderConfirmation;
use app::models::{Event, Order, OrderStatus, PromoCode, PromoDiscountType, Ticket, TicketTier, User};
use hmac::{Hmac, KeyInit, Mac};
use laravel::http::{Method, client};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{mail, url, workflow};
use sha2::Sha256;

const ORGANIZER_STRIPE_KEY: &str = "sk_test_promo_stripe_key_001";
const ORGANIZER_STRIPE_WHSEC: &str = "whsec_promo_signing_secret_001";

fn sign_stripe_payload(secret: &str, timestamp: i64, body: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("valid key");
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(body.as_bytes());
    let sig = hex::encode(mac.finalize().into_bytes());
    format!("t={timestamp},v1={sig}")
}

#[laravel::test]
async fn organizer_can_crud_promo_codes_with_policy_cross_event_and_validation_guards(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let intruder = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let other_event = Event::factory().owned_by(&owner).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(20)
        .create()
        .await?;
    let other_tier = TicketTier::factory()
        .for_(TicketTier::event, &other_event)
        .with_capacity(20)
        .create()
        .await?;

    // Unauthenticated web -> redirect to /login; JSON -> 401.
    app.post(format!("/dashboard/events/{}/promo-codes", event.slug))
        .form([
            ("code", "EARLY20"),
            ("discount_type", "percentage"),
            ("discount_value", "20"),
        ])
        .await
        .assert_redirect_to("/login");

    app.post(format!("/dashboard/events/{}/promo-codes", event.slug))
        .json(json!({
            "code": "EARLY20",
            "discount_type": "percentage",
            "discount_value": 20,
        }))
        .await
        .assert_unauthorized();

    // Non-owner blocked by EventPolicy::manage.
    app.post(format!("/dashboard/events/{}/promo-codes", event.slug))
        .acting_as(&intruder)
        .json(json!({
            "code": "EARLY20",
            "discount_type": "percentage",
            "discount_value": 20,
        }))
        .await
        .assert_forbidden();

    // Validation rules: code chars, percentage range, fixed >= 1, max_redemptions >= 1, cross-event tier.
    app.post(format!("/dashboard/events/{}/promo-codes", event.slug))
        .acting_as(&owner)
        .json(json!({
            "code": "BAD CODE!",
            "discount_type": "percentage",
            "discount_value": 20,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);

    app.post(format!("/dashboard/events/{}/promo-codes", event.slug))
        .acting_as(&owner)
        .json(json!({
            "code": "OVER100",
            "discount_type": "percentage",
            "discount_value": 101,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["discount_value"]);

    app.post(format!("/dashboard/events/{}/promo-codes", event.slug))
        .acting_as(&owner)
        .json(json!({
            "code": "ZEROFIXED",
            "discount_type": "fixed",
            "discount_value": 0,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["discount_value"]);

    app.post(format!("/dashboard/events/{}/promo-codes", event.slug))
        .acting_as(&owner)
        .json(json!({
            "code": "ZEROMAX",
            "discount_type": "percentage",
            "discount_value": 10,
            "max_redemptions": 0,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["max_redemptions"]);

    app.post(format!("/dashboard/events/{}/promo-codes", event.slug))
        .acting_as(&owner)
        .json(json!({
            "code": "WRONGTIER",
            "discount_type": "percentage",
            "discount_value": 10,
            "ticket_tier_id": other_tier.id,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["ticket_tier_id"]);

    // Valid create normalizes code to uppercase trimmed string.
    app.post(format!("/dashboard/events/{}/promo-codes", event.slug))
        .acting_as(&owner)
        .json(json!({
            "code": "  early-20  ",
            "discount_type": "percentage",
            "discount_value": 20,
            "ticket_tier_id": tier.id,
            "max_redemptions": 5,
            "is_active": true,
        }))
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));

    let created = PromoCode::first_where(PromoCode::event_id.eq(event.id))
        .await?
        .expect("promo code created");
    assert_eq!(created.code, "EARLY-20");
    assert_eq!(created.discount_type, PromoDiscountType::Percentage);
    assert_eq!(created.discount_value, 20);
    assert_eq!(created.ticket_tier_id, Some(tier.id));
    assert_eq!(created.max_redemptions, Some(5));
    assert_eq!(created.redeemed_count, 0);
    assert!(created.is_active);

    // Duplicate code within same event (case-insensitive) fails validation.
    app.post(format!("/dashboard/events/{}/promo-codes", event.slug))
        .acting_as(&owner)
        .json(json!({
            "code": "early-20",
            "discount_type": "fixed",
            "discount_value": 500,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);

    // Same code on a different event is allowed.
    app.post(format!("/dashboard/events/{}/promo-codes", other_event.slug))
        .acting_as(&owner)
        .json(json!({
            "code": "EARLY-20",
            "discount_type": "comp",
            "discount_value": 0,
        }))
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", other_event.slug));

    let other_promo = PromoCode::first_where(PromoCode::event_id.eq(other_event.id))
        .await?
        .expect("other promo created");
    assert_eq!(other_promo.discount_type, PromoDiscountType::Comp);
    assert_eq!(other_promo.discount_value, 100);

    // Cross-event update & delete return 404.
    app.put(format!(
        "/dashboard/events/{}/promo-codes/{}",
        other_event.slug, created.id
    ))
    .acting_as(&owner)
    .json(json!({
        "code": "HIJACK",
        "discount_type": "percentage",
        "discount_value": 50,
    }))
    .await
    .assert_not_found();

    app.delete(format!(
        "/dashboard/events/{}/promo-codes/{}",
        other_event.slug, created.id
    ))
    .acting_as(&owner)
    .await
    .assert_not_found();

    // Non-owner blocked on update & delete.
    app.put(format!("/dashboard/events/{}/promo-codes/{}", event.slug, created.id))
        .acting_as(&intruder)
        .json(json!({
            "code": "EARLY-20",
            "discount_type": "percentage",
            "discount_value": 50,
        }))
        .await
        .assert_forbidden();

    app.delete(format!("/dashboard/events/{}/promo-codes/{}", event.slug, created.id))
        .acting_as(&intruder)
        .await
        .assert_forbidden();

    // Cannot lower max_redemptions below redeemed_count.
    laravel::db::query!("UPDATE promo_codes SET redeemed_count = 3 WHERE id = {created.id}")
        .update()
        .await?;

    app.put(format!("/dashboard/events/{}/promo-codes/{}", event.slug, created.id))
        .acting_as(&owner)
        .json(json!({
            "code": "EARLY-20",
            "discount_type": "percentage",
            "discount_value": 25,
            "max_redemptions": 2,
            "is_active": true,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["max_redemptions"]);

    // Updating with max_redemptions == redeemed_count succeeds.
    app.put(format!("/dashboard/events/{}/promo-codes/{}", event.slug, created.id))
        .acting_as(&owner)
        .json(json!({
            "code": "EARLY-25",
            "discount_type": "percentage",
            "discount_value": 25,
            "max_redemptions": 3,
            "is_active": false,
        }))
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));

    let updated = PromoCode::find_or_fail(created.id).await?;
    assert_eq!(updated.code, "EARLY-25");
    assert_eq!(updated.discount_value, 25);
    assert_eq!(updated.max_redemptions, Some(3));
    assert!(!updated.is_active);

    // Dashboard exposes promoCodes prop.
    app.get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard/EventShow")
        .has("promoCodes");

    // Delete succeeds.
    app.delete(format!("/dashboard/events/{}/promo-codes/{}", event.slug, created.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));

    assert!(PromoCode::find(created.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn preview_endpoint_calculates_discounts_and_validates_all_states(app: Application) -> laravel::Result<()> {
    let event = Event::factory().create().await?;
    let ga = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "GA".to_owned(),
        price_sen: 3500_i64,
        capacity: 50_i32,
        remaining: 50_i32,
    })
    .await?;
    let vip = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "VIP".to_owned(),
        price_sen: 10000_i64,
        capacity: 10_i32,
        remaining: 10_i32,
    })
    .await?;

    PromoCode::factory()
        .for_(PromoCode::event, &event)
        .with_code("PCT25")
        .percentage(25)
        .create()
        .await?;
    PromoCode::factory()
        .for_(PromoCode::event, &event)
        .with_code("BIGFIXED")
        .fixed(9900)
        .create()
        .await?;
    PromoCode::factory()
        .for_(PromoCode::event, &event)
        .with_code("VIPONLY")
        .fixed(2000)
        .for_tier(&vip)
        .create()
        .await?;
    PromoCode::factory()
        .for_(PromoCode::event, &event)
        .with_code("COMP100")
        .comp()
        .create()
        .await?;
    PromoCode::factory()
        .for_(PromoCode::event, &event)
        .with_code("EXPIRED")
        .expired()
        .create()
        .await?;
    PromoCode::factory()
        .for_(PromoCode::event, &event)
        .with_code("PAUSED")
        .inactive()
        .create()
        .await?;
    create!(PromoCode::factory().for_(PromoCode::event, &event).with_code("MAXED").max_uses(2) {
        redeemed_count: 2_i32,
    })
    .await?;

    // Percentage math (case-insensitive trimmed code): 25% of 2 * 3500 = 1750 -> final 5250.
    app.post(format!("/events/{}/promo-codes/preview", event.slug))
        .json(json!({ "code": " pct25 ", "ticket_tier_id": ga.id, "quantity": 2 }))
        .await
        .assert_ok()
        .assert_json(json!({
            "valid": true,
            "code": "PCT25",
            "discount_type": "percentage",
            "discount_sen": 1750,
            "subtotal_sen": 7000,
            "final_total_sen": 5250,
        }));

    // Fixed discount greater than subtotal clamps cleanly to 0.
    app.post(format!("/events/{}/promo-codes/preview", event.slug))
        .json(json!({ "code": "BIGFIXED", "ticket_tier_id": ga.id, "quantity": 2 }))
        .await
        .assert_ok()
        .assert_json(json!({
            "valid": true,
            "code": "BIGFIXED",
            "discount_type": "fixed",
            "discount_sen": 7000,
            "subtotal_sen": 7000,
            "final_total_sen": 0,
        }));

    // Comp code yields 100% discount.
    app.post(format!("/events/{}/promo-codes/preview", event.slug))
        .json(json!({ "code": "COMP100", "ticket_tier_id": vip.id, "quantity": 1 }))
        .await
        .assert_ok()
        .assert_json(json!({
            "valid": true,
            "code": "COMP100",
            "discount_type": "comp",
            "discount_sen": 10000,
            "subtotal_sen": 10000,
            "final_total_sen": 0,
        }));

    // Tier mismatch rejected.
    app.post(format!("/events/{}/promo-codes/preview", event.slug))
        .json(json!({ "code": "VIPONLY", "ticket_tier_id": ga.id, "quantity": 1 }))
        .await
        .assert_ok()
        .assert_json(json!({
            "valid": false,
            "discount_sen": 0,
            "final_total_sen": 3500,
        }));

    // Matches VIP tier.
    app.post(format!("/events/{}/promo-codes/preview", event.slug))
        .json(json!({ "code": "VIPONLY", "ticket_tier_id": vip.id, "quantity": 1 }))
        .await
        .assert_ok()
        .assert_json(json!({
            "valid": true,
            "code": "VIPONLY",
            "discount_type": "fixed",
            "discount_sen": 2000,
            "subtotal_sen": 10000,
            "final_total_sen": 8000,
        }));

    // Expired, inactive, exhausted, and unknown codes all fail cleanly.
    for bad in ["EXPIRED", "PAUSED", "MAXED", "NOPE"] {
        app.post(format!("/events/{}/promo-codes/preview", event.slug))
            .json(json!({ "code": bad, "ticket_tier_id": ga.id, "quantity": 1 }))
            .await
            .assert_ok()
            .assert_json(json!({
                "valid": false,
                "final_total_sen": 3500,
            }));
    }

    // Overflow safety check on huge subtotal.
    let huge = PromoCode::factory()
        .for_(PromoCode::event, &event)
        .percentage(50)
        .create()
        .await?;
    assert_eq!(huge.compute_discount_sen(i64::MAX), i64::MAX / 2);

    Ok(())
}

#[laravel::test]
async fn atomic_redemption_limit_and_release_on_expiry_cancel_and_void_without_double_decrement(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let mail = mail::fake();
    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        price_sen: 5000_i64,
        capacity: 20_i32,
        remaining: 20_i32,
    })
    .await?;

    let promo = PromoCode::factory()
        .for_(PromoCode::event, &event)
        .with_code("LIMIT2")
        .fixed(1000)
        .max_uses(2)
        .create()
        .await?;

    // Order 1 (will expire).
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Buyer One",
            "buyer_email": "one@example.my",
            "quantity": 1,
            "promo_code": "limit2",
        }))
        .await
        .assert_created()
        .assert_json(json!({
            "promo_code": "LIMIT2",
            "discount_sen": 1000,
            "total_sen": 4000,
        }));

    // Order 2 (will be cancelled).
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Buyer Two",
            "buyer_email": "two@example.my",
            "quantity": 2,
            "promo_code": "LIMIT2",
        }))
        .await
        .assert_created()
        .assert_json(json!({
            "discount_sen": 1000,
            "total_sen": 9000,
        }));

    assert_eq!(PromoCode::find_or_fail(promo.id).await?.redeemed_count, 2);

    // Order 3 blocked because max_redemptions (2) is exhausted; tier inventory untouched.
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Buyer Three",
            "buyer_email": "three@example.my",
            "quantity": 1,
            "promo_code": "LIMIT2",
        }))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .assert_json(json!({ "error": "invalid_promo_code" }));
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 17);

    let order1 = Order::first_where(Order::buyer_email.eq("one@example.my"))
        .await?
        .expect("order 1");
    let order2 = Order::first_where(Order::buyer_email.eq("two@example.my"))
        .await?
        .expect("order 2");

    // Expire order 1 -> redeemed_count drops from 2 to 1. Repeating does not double-decrement.
    assert!(order_actions::expire_and_release(order1.id).await?);
    assert!(!order_actions::expire_and_release(order1.id).await?);
    assert_eq!(PromoCode::find_or_fail(promo.id).await?.redeemed_count, 1);

    // Cancel order 2 -> redeemed_count drops from 1 to 0. Repeating does not double-decrement.
    assert!(order_actions::cancel_and_release(order2.id).await?);
    assert!(!order_actions::cancel_and_release(order2.id).await?);
    assert_eq!(PromoCode::find_or_fail(promo.id).await?.redeemed_count, 0);

    // Now Order 4 can redeem, get paid, and then be voided by the organizer.
    app.post(format!("/events/{}/orders", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Buyer Four",
            "buyer_email": "four@example.my",
            "quantity": 1,
            "promo_code": "LIMIT2",
        }))
        .await
        .assert_redirect();

    let order4 = Order::first_where(Order::buyer_email.eq("four@example.my"))
        .await?
        .expect("order 4");
    assert_eq!(order4.discount_sen, 1000);
    assert_eq!(order4.total_sen, 4000);
    assert_eq!(PromoCode::find_or_fail(promo.id).await?.redeemed_count, 1);

    order_actions::confirm_paid(order4.id, "sandbox".to_owned(), "SBX-4".to_owned()).await?;

    // Void order 4 twice -> only decrements redeemed_count once (back to 0).
    app.post(format!("/dashboard/orders/{}/void", order4.reference))
        .acting_as(&owner)
        .form([("void_reason", "Buyer requested refund")])
        .await
        .assert_redirect();
    assert_eq!(Order::find_or_fail(order4.id).await?.status, OrderStatus::Voided);
    assert_eq!(PromoCode::find_or_fail(promo.id).await?.redeemed_count, 0);

    app.post(format!("/dashboard/orders/{}/void", order4.reference))
        .acting_as(&owner)
        .form([("void_reason", "Duplicate void")])
        .await
        .assert_redirect();
    assert_eq!(PromoCode::find_or_fail(promo.id).await?.redeemed_count, 0);
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 20);

    // Orders/Show renders discounted breakdown props.
    let signed_order4 = url::signed_route(order_handlers::show, &order4)?;
    let body = app.get(&signed_order4).await.assert_ok().text();
    assert!(body.contains("LIMIT2"));
    assert!(body.contains("1000"));

    mail.assert_sent_times::<OrderConfirmation>(1);

    Ok(())
}

#[laravel::test]
async fn comp_promo_code_settles_immediately_with_qr_tickets_and_confirmation_email(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let mail = mail::fake();

    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        payment_provider: "stripe".to_owned(),
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        price_sen: 8000_i64,
        capacity: 10_i32,
        remaining: 10_i32,
    })
    .await?;

    let comp = PromoCode::factory()
        .for_(PromoCode::event, &event)
        .with_code("SPEAKER100")
        .comp()
        .max_uses(3)
        .create()
        .await?;

    // Web checkout with 100% comp code settles immediately as Paid with QR tickets and confirmation email.
    app.post(format!("/events/{}/orders", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Guest Speaker",
            "buyer_email": "speaker@example.my",
            "quantity": 2,
            "promo_code": "speaker100",
        }))
        .await
        .assert_redirect();

    let order = Order::first_where(Order::buyer_email.eq("speaker@example.my"))
        .await?
        .expect("comp order created");
    assert_eq!(order.status, OrderStatus::Paid);
    assert_eq!(order.unit_price_sen, 8000);
    assert_eq!(order.discount_sen, 16000);
    assert_eq!(order.total_sen, 0);
    assert_eq!(order.promo_code_id, Some(comp.id));
    assert_eq!(order.promo_code.as_deref(), Some("SPEAKER100"));
    assert_eq!(order.payment_provider.as_deref(), Some("promo_comp"));
    assert!(order.paid_at.is_some());

    let tickets = Ticket::query().filter(Ticket::order_id.eq(order.id)).get().await?;
    assert_eq!(tickets.len(), 2);
    assert!(tickets.iter().all(|t| t.qr_payload.starts_with("TK1.")));

    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 8);
    assert_eq!(PromoCode::find_or_fail(comp.id).await?.redeemed_count, 1);

    mail.assert_sent_times::<OrderConfirmation>(1);
    mail.assert_sent_where::<OrderConfirmation>(|sent| {
        sent.has_to("speaker@example.my")
            && sent.subject().contains(&order.reference)
            && sent.attachments().len() == 1
            && sent.attachments()[0].mime_type() == "text/calendar"
    });

    Ok(())
}

#[laravel::test]
async fn discounted_stripe_checkout_charges_exact_discounted_total_and_webhook_enforces_it(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let mail = mail::fake();
    let checkout_url = "https://checkout.stripe.com/c/pay/cs_test_promo_discount";
    let http = client::fake()
        .with(
            "api.stripe.com/v1/checkout/sessions",
            json!({
                "id": "cs_test_promo_discount",
                "url": checkout_url,
            }),
        )
        .prevent_stray_requests();

    let owner = create!(User::factory() {
        stripe_secret_key: Some(ORGANIZER_STRIPE_KEY.to_owned()),
        stripe_webhook_secret: Some(ORGANIZER_STRIPE_WHSEC.to_owned()),
    })
    .await?;

    let event = create!(Event::factory().owned_by(&owner) {
        title: "Promo Conf".to_owned(),
        currency: "MYR".to_owned(),
        payment_provider: "stripe".to_owned(),
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "Standard".to_owned(),
        price_sen: 5000_i64,
        capacity: 20_i32,
        remaining: 20_i32,
    })
    .await?;

    PromoCode::factory()
        .for_(PromoCode::event, &event)
        .with_code("SAVE10")
        .fixed(1000)
        .create()
        .await?;

    // 3 * 5000 - 1000 = 14000 (not evenly divisible by 3 -> Stripe must get single line item of 14000).
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Stripe Buyer",
            "buyer_email": "stripe-promo@example.my",
            "quantity": 3,
            "promo_code": "SAVE10",
        }))
        .await
        .assert_created();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("order created");
    assert_eq!(order.unit_price_sen, 5000);
    assert_eq!(order.discount_sen, 1000);
    assert_eq!(order.total_sen, 14000);

    let signed_checkout = url::signed_route(stripe_checkouts::store, &order)?;
    app.post(&signed_checkout).await.assert_redirect_to(checkout_url);

    http.assert_sent(|req| {
        let data = req.data();
        req.method() == Method::POST
            && req.url() == "https://api.stripe.com/v1/checkout/sessions"
            && data["line_items[0][price_data][currency]"] == "myr"
            && data["line_items[0][price_data][unit_amount]"] == "14000"
            && data["line_items[0][quantity]"] == "1"
            && data["line_items[0][price_data][product_data][name]"]
                .as_str()
                .is_some_and(|s| s.contains("SAVE10"))
    });

    let now = laravel::now().timestamp().as_second();

    // Webhook claiming the OLD full un-discounted price (15000) must be rejected with 422.
    let wrong_full_amount = json!({
        "id": "evt_promo_wrong_full",
        "type": "checkout.session.completed",
        "data": {
            "object": {
                "id": "cs_test_promo_wrong",
                "client_reference_id": order.reference,
                "payment_status": "paid",
                "payment_intent": "pi_promo_wrong",
                "amount_total": 15000,
                "currency": "myr",
                "metadata": { "order_reference": order.reference }
            }
        }
    })
    .to_string();

    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            sign_stripe_payload(ORGANIZER_STRIPE_WHSEC, now, &wrong_full_amount),
        )
        .body(wrong_full_amount)
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .assert_json(json!({ "error": "amount_mismatch" }));

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);

    // Webhook matching exact discounted total (14000) settles and issues QR tickets.
    let discounted_paid = json!({
        "id": "evt_promo_exact_paid",
        "type": "checkout.session.completed",
        "data": {
            "object": {
                "id": "cs_test_promo_exact",
                "client_reference_id": order.reference,
                "payment_status": "paid",
                "payment_intent": "pi_promo_exact",
                "amount_total": 14000,
                "currency": "myr",
                "metadata": { "order_reference": order.reference }
            }
        }
    })
    .to_string();

    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            sign_stripe_payload(ORGANIZER_STRIPE_WHSEC, now, &discounted_paid),
        )
        .body(discounted_paid)
        .await
        .assert_ok()
        .assert_json(json!({
            "outcome": "processed",
            "order_reference": order.reference,
        }));

    let paid = Order::find_or_fail(order.id).await?;
    assert_eq!(paid.status, OrderStatus::Paid);
    assert_eq!(paid.total_sen, 14000);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 3);
    mail.assert_sent_times::<OrderConfirmation>(1);

    Ok(())
}

fn app_with_free_caps() -> Application {
    app::testing::configure()
        .with_envs([
            ("TICKET_MAX_FREE_ORDERS_PER_EMAIL", "1"),
            ("TICKET_MAX_FREE_ORDERS_PER_IP", "2"),
        ])
        .create()
}

#[laravel::test]
async fn promo_codes_are_rejected_on_free_tiers_and_preview_is_404_for_drafts(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let free_tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .with_capacity(10)
        .create()
        .await?;

    let promo = PromoCode::factory()
        .for_(PromoCode::event, &event)
        .with_code("FREEBIE")
        .comp()
        .create()
        .await?;

    // Preview on free tier rejects cleanly.
    app.post(format!("/events/{}/promo-codes/preview", event.slug))
        .json(json!({
            "code": "FREEBIE",
            "ticket_tier_id": free_tier.id,
            "quantity": 1,
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "valid": false,
            "discount_sen": 0,
            "subtotal_sen": 0,
            "final_total_sen": 0,
            "message": "Promo codes cannot be applied to free tickets.",
        }));

    // API and web checkout reject promo codes on free tiers without incrementing redeemed_count.
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": free_tier.id,
            "buyer_name": "Free Buyer",
            "buyer_email": "free@example.my",
            "quantity": 1,
            "promo_code": "FREEBIE",
        }))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .assert_json(json!({
            "error": "invalid_promo_code",
            "message": "Promo codes cannot be applied to free tickets.",
        }));

    app.post(format!("/events/{}/orders", event.slug))
        .json(json!({
            "ticket_tier_id": free_tier.id,
            "buyer_name": "Free Buyer",
            "buyer_email": "free2@example.my",
            "quantity": 1,
            "promo_code": "FREEBIE",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["promo_code"]);

    assert_eq!(PromoCode::find_or_fail(promo.id).await?.redeemed_count, 0);
    assert_eq!(TicketTier::find_or_fail(free_tier.id).await?.remaining, 10);
    assert_eq!(Order::query().filter(Order::event_id.eq(event.id)).count().await?, 0);

    // Unpublished draft event preview returns 404.
    let draft_event = create!(Event::factory().owned_by(&owner) {
        published: false,
    })
    .await?;
    let draft_tier = TicketTier::factory()
        .for_(TicketTier::event, &draft_event)
        .with_capacity(10)
        .create()
        .await?;

    app.post(format!("/events/{}/promo-codes/preview", draft_event.slug))
        .json(json!({
            "code": "FREEBIE",
            "ticket_tier_id": draft_tier.id,
            "quantity": 1,
        }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = app_with_free_caps)]
async fn uncapped_comp_promo_enforces_email_and_ip_anti_scalping_caps(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        price_sen: 5000_i64,
        capacity: 20_i32,
        remaining: 20_i32,
    })
    .await?;

    let comp = PromoCode::factory()
        .for_(PromoCode::event, &event)
        .with_code("OPENCOMP")
        .comp()
        .create()
        .await?;

    // First claim succeeds.
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "First",
            "buyer_email": "first@example.my",
            "quantity": 1,
            "promo_code": "OPENCOMP",
        }))
        .await
        .assert_created();

    // Same email blocked by per-email cap (1).
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "First Again",
            "buyer_email": "first@example.my",
            "quantity": 1,
            "promo_code": "OPENCOMP",
        }))
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS)
        .assert_json(json!({ "error": "free_order_limit_reached" }));

    // Second distinct email from same test IP succeeds (IP cap = 2).
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Second",
            "buyer_email": "second@example.my",
            "quantity": 1,
            "promo_code": "OPENCOMP",
        }))
        .await
        .assert_created();

    // Third distinct email from same IP blocked by per-IP cap (2).
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Third",
            "buyer_email": "third@example.my",
            "quantity": 1,
            "promo_code": "OPENCOMP",
        }))
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS)
        .assert_json(json!({ "error": "free_order_limit_reached" }));

    assert_eq!(PromoCode::find_or_fail(comp.id).await?.redeemed_count, 2);
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 18);

    Ok(())
}

#[laravel::test]
async fn deleting_promo_code_preserves_order_snapshot_and_voids_cleanly(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        price_sen: 6000_i64,
        capacity: 10_i32,
        remaining: 10_i32,
    })
    .await?;

    let promo = PromoCode::factory()
        .for_(PromoCode::event, &event)
        .with_code("HISTORY20")
        .percentage(20)
        .create()
        .await?;

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "History Buyer",
            "buyer_email": "history@example.my",
            "quantity": 1,
            "promo_code": "HISTORY20",
        }))
        .await
        .assert_created();

    let order = Order::first_where(Order::buyer_email.eq("history@example.my"))
        .await?
        .expect("order created");
    order_actions::confirm_paid(order.id, "sandbox".to_owned(), "SBX-HIST".to_owned()).await?;

    // Delete promo code (FK ON DELETE SET NULL).
    app.delete(format!("/dashboard/events/{}/promo-codes/{}", event.slug, promo.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));

    assert!(PromoCode::find(promo.id).await?.is_none());

    let after_delete = Order::find_or_fail(order.id).await?;
    assert!(after_delete.promo_code_id.is_none());
    assert_eq!(after_delete.promo_code.as_deref(), Some("HISTORY20"));
    assert_eq!(after_delete.discount_sen, 1200);
    assert_eq!(after_delete.total_sen, 4800);

    // Order voids cleanly with promo_code_id == None and restores inventory.
    app.post(format!("/dashboard/orders/{}/void", order.reference))
        .acting_as(&owner)
        .form([("void_reason", "Refund after promo deleted")])
        .await
        .assert_redirect();

    let voided = Order::find_or_fail(order.id).await?;
    assert_eq!(voided.status, OrderStatus::Voided);
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 10);

    Ok(())
}
