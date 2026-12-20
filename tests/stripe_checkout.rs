use app::http::handlers::{orders, stripe_checkouts};
use app::mail::OrderConfirmation;
use app::models::{Event, Order, OrderStatus, Ticket, TicketTier, User};
use hmac::{Hmac, KeyInit, Mac};
use laravel::http::{Method, client};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{mail, url, workflow};
use sha2::Sha256;

const ORGANIZER_STRIPE_KEY: &str = "sk_test_organizer_fake_001";
const ORGANIZER_STRIPE_WHSEC: &str = "whsec_organizer_signing_secret_001";
const GLOBAL_STRIPE_KEY: &str = "sk_test_global_fake_002";
const GLOBAL_STRIPE_WHSEC: &str = "whsec_global_fallback_signing_secret_002";

fn app_with_global_stripe() -> Application {
    app::testing::configure()
        .with_envs([
            ("STRIPE_SECRET_KEY", GLOBAL_STRIPE_KEY),
            ("STRIPE_WEBHOOK_SECRET", GLOBAL_STRIPE_WHSEC),
        ])
        .create()
}

fn sign_stripe_payload(secret: &str, timestamp: i64, body: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(body.as_bytes());
    let sig = hex::encode(mac.finalize().into_bytes());
    format!("t={timestamp},v1={sig}")
}

async fn create_stripe_event_and_order(
    app: &Application,
    owner: &User,
    currency: &str,
    price_sen: i64,
    quantity: i32,
) -> laravel::Result<(Event, TicketTier, Order)> {
    let event = create!(Event::factory().owned_by(owner) {
        title: "KL Rust Conf 2026".to_owned(),
        currency: currency.to_owned(),
        payment_provider: "stripe".to_owned(),
    })
    .await?;

    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "VIP Pass".to_owned(),
        price_sen,
        capacity: 20_i32,
        remaining: 20_i32,
    })
    .await?;

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Aisha Rahman",
            "buyer_email": "aisha@example.my",
            "quantity": quantity,
        }))
        .await
        .assert_created();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("order created");

    Ok((event, tier, order))
}

#[laravel::test]
async fn organizer_can_save_and_clear_encrypted_stripe_credentials_without_exposing_raw_secrets(
    app: Application,
) -> laravel::Result<()> {
    let organizer = User::factory().create().await?;

    // Invalid key prefixes are rejected cleanly.
    app.put("/dashboard/payment-settings")
        .acting_as(&organizer)
        .form([
            ("default_payment_provider", "stripe"),
            ("stripe_secret_key", "pk_test_wrong_prefix"),
        ])
        .await
        .assert_invalid(&["stripe_secret_key"]);

    app.put("/dashboard/payment-settings")
        .acting_as(&organizer)
        .form([
            ("default_payment_provider", "stripe"),
            ("stripe_webhook_secret", "not_a_whsec_secret"),
        ])
        .await
        .assert_invalid(&["stripe_webhook_secret"]);

    // Valid Stripe keys save encrypted at rest.
    app.put("/dashboard/payment-settings")
        .acting_as(&organizer)
        .form([
            ("default_payment_provider", "stripe"),
            ("stripe_secret_key", ORGANIZER_STRIPE_KEY),
            ("stripe_webhook_secret", ORGANIZER_STRIPE_WHSEC),
        ])
        .await
        .assert_redirect();

    let reloaded = User::find_or_fail(organizer.id).await?;
    assert_eq!(reloaded.default_payment_provider, "stripe");
    assert_eq!(
        reloaded.stripe_secret_key.as_deref().map(String::as_str),
        Some(ORGANIZER_STRIPE_KEY)
    );
    assert_eq!(
        reloaded.stripe_webhook_secret.as_deref().map(String::as_str),
        Some(ORGANIZER_STRIPE_WHSEC)
    );

    // Dashboard exposes boolean flags & webhook URL, never raw secrets.
    let response = app.get("/dashboard").acting_as(&reloaded).await;
    response.assert_ok();
    let html = response.text();
    assert!(!html.contains(ORGANIZER_STRIPE_KEY));
    assert!(!html.contains(ORGANIZER_STRIPE_WHSEC));

    let page = response.assert_inertia();
    page.component("Dashboard/Index");
    let settings = page.prop("paymentSettings").expect("paymentSettings prop");
    assert_eq!(settings["hasStripeSecretKey"], json!(true));
    assert_eq!(settings["hasStripeWebhookSecret"], json!(true));
    assert!(
        settings["stripeWebhookUrl"]
            .as_str()
            .is_some_and(|u| u.ends_with("/api/webhooks/stripe/checkout"))
    );

    // Organizer can clear Stripe credentials cleanly.
    app.put("/dashboard/payment-settings")
        .acting_as(&reloaded)
        .form([
            ("default_payment_provider", "stripe"),
            ("clear_stripe_secret_key", "true"),
            ("clear_stripe_webhook_secret", "true"),
        ])
        .await
        .assert_redirect();

    let cleared = User::find_or_fail(organizer.id).await?;
    assert!(cleared.stripe_secret_key.is_none());
    assert!(cleared.stripe_webhook_secret.is_none());

    Ok(())
}

#[laravel::test]
async fn stripe_checkout_creates_session_and_redirects_with_exact_fields_and_signed_return_urls(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let checkout_url = "https://checkout.stripe.com/c/pay/cs_test_a1b2c3d4";
    let http = client::fake()
        .with(
            "api.stripe.com/v1/checkout/sessions",
            json!({
                "id": "cs_test_a1b2c3d4",
                "url": checkout_url,
            }),
        )
        .prevent_stray_requests();

    let owner = create!(User::factory() {
        stripe_secret_key: Some(ORGANIZER_STRIPE_KEY.to_owned()),
        stripe_webhook_secret: Some(ORGANIZER_STRIPE_WHSEC.to_owned()),
    })
    .await?;

    let (event, tier, order) = create_stripe_event_and_order(&app, &owner, "MYR", 4500, 2).await?;

    // Order show page exposes signed stripeCheckoutUrl and stripeConfigured = true.
    let signed_show_url = url::signed_route(orders::show, &order)?;
    let show_page = app.get(&signed_show_url).await.assert_ok().assert_inertia();
    show_page.component("Orders/Show");
    assert_eq!(show_page.prop("stripeConfigured"), Some(&json!(true)));
    let stripe_checkout_url = show_page
        .prop("stripeCheckoutUrl")
        .and_then(|v| v.as_str())
        .expect("stripeCheckoutUrl prop")
        .to_owned();
    assert!(stripe_checkout_url.contains("/stripe-checkout"));
    assert!(stripe_checkout_url.contains("signature="));

    // Unsigned POST is rejected with 403 and never calls Stripe.
    app.post(format!("/orders/{}/stripe-checkout", order.reference))
        .await
        .assert_forbidden();
    http.assert_nothing_sent();

    // Standard signed POST creates Stripe Checkout Session and redirects to checkout.stripe.com.
    app.post(&stripe_checkout_url).await.assert_redirect_to(checkout_url);

    // Inertia XHR POST returns 409 with X-Inertia-Location for clean external navigation.
    app.post(&stripe_checkout_url)
        .header("x-inertia", "true")
        .await
        .assert_status(StatusCode::CONFLICT)
        .assert_header("x-inertia-location", checkout_url);

    let expected_product_name = format!("{} — {}", event.title, tier.name);
    let expected_idempotency = format!("ticketrs-checkout-{}", order.reference);
    let expected_bearer = format!("Bearer {ORGANIZER_STRIPE_KEY}");
    let now_secs = laravel::now().timestamp().as_second();

    http.assert_sent(|req| {
        let body = String::from_utf8_lossy(req.body());
        let data = req.data();
        let expires_at = data["expires_at"].as_str().and_then(|v| v.parse::<i64>().ok());

        req.method() == Method::POST
            && req.url() == "https://api.stripe.com/v1/checkout/sessions"
            && req.has_header("authorization", &expected_bearer)
            && req.has_header("idempotency-key", &expected_idempotency)
            && data["mode"] == "payment"
            && data["client_reference_id"] == order.reference
            && data["metadata[order_reference]"] == order.reference
            && data["customer_email"] == order.buyer_email
            && expires_at.is_some_and(|ts| ts >= now_secs + 1850 && ts <= now_secs + 86340)
            && data["line_items[0][price_data][currency]"] == "myr"
            && data["line_items[0][price_data][unit_amount]"] == "4500"
            && data["line_items[0][price_data][product_data][name]"] == expected_product_name
            && data["line_items[0][quantity]"] == "2"
            && data["success_url"] == signed_show_url
            && data["cancel_url"] == signed_show_url
            && body.contains("signature%3D")
    });

    Ok(())
}

#[laravel::test(app = app_with_global_stripe)]
async fn stripe_checkout_uses_global_env_fallback_when_organizer_has_no_personal_key(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let checkout_url = "https://checkout.stripe.com/c/pay/cs_test_global_fallback";
    let http = client::fake()
        .with(
            "api.stripe.com/v1/checkout/sessions",
            json!({ "id": "cs_test_global_fallback", "url": checkout_url }),
        )
        .prevent_stray_requests();

    let owner = User::factory().create().await?;
    let (_event, _tier, order) = create_stripe_event_and_order(&app, &owner, "USD", 2500, 1).await?;

    let signed_checkout = url::signed_route(stripe_checkouts::store, &order)?;
    app.post(&signed_checkout).await.assert_redirect_to(checkout_url);

    let expected_bearer = format!("Bearer {GLOBAL_STRIPE_KEY}");
    http.assert_sent(|req| req.has_header("authorization", &expected_bearer));

    Ok(())
}

#[laravel::test]
async fn stripe_checkout_rejects_non_stripe_expired_and_unconfigured_orders_without_calling_stripe(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let http = client::fake().prevent_stray_requests();

    let owner = User::factory().create().await?;

    // Non-stripe (manual_qr) event returns 403.
    let manual_event = create!(Event::factory().owned_by(&owner) {
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    let manual_tier = TicketTier::factory()
        .for_(TicketTier::event, &manual_event)
        .with_capacity(5)
        .create()
        .await?;
    app.post(format!("/api/events/{}/reserve", manual_event.slug))
        .json(json!({
            "ticket_tier_id": manual_tier.id,
            "buyer_name": "Manual Buyer",
            "buyer_email": "manual@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();
    let manual_order = Order::first_where(Order::event_id.eq(manual_event.id))
        .await?
        .expect("manual order");
    let signed_manual_checkout = url::signed_route(stripe_checkouts::store, &manual_order)?;
    app.post(&signed_manual_checkout).await.assert_forbidden();

    // Unconfigured Stripe event exposes stripeConfigured = false and redirects cleanly without calling Stripe.
    let (_event, _tier, unconfigured_order) = create_stripe_event_and_order(&app, &owner, "MYR", 3000, 1).await?;
    let signed_show = url::signed_route(orders::show, &unconfigured_order)?;
    let page = app.get(&signed_show).await.assert_ok().assert_inertia();
    assert_eq!(page.prop("stripeConfigured"), Some(&json!(false)));

    let signed_unconfigured_checkout = url::signed_route(stripe_checkouts::store, &unconfigured_order)?;
    app.post(&signed_unconfigured_checkout)
        .await
        .assert_redirect_to(&signed_show);

    // Expired Stripe order releases hold first and redirects back without calling Stripe.
    let configured_owner = create!(User::factory() {
        stripe_secret_key: Some(ORGANIZER_STRIPE_KEY.to_owned()),
    })
    .await?;
    let (_event, tier, expiring_order) = create_stripe_event_and_order(&app, &configured_owner, "MYR", 3000, 2).await?;
    app.travel(11.minutes());

    let signed_expiring_show = url::signed_route(orders::show, &expiring_order)?;
    let signed_expiring_checkout = url::signed_route(stripe_checkouts::store, &expiring_order)?;
    app.post(&signed_expiring_checkout)
        .await
        .assert_redirect_to(&signed_expiring_show);

    assert_eq!(
        Order::find_or_fail(expiring_order.id).await?.status,
        OrderStatus::Expired
    );
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 20);
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn verified_stripe_webhook_settles_order_mints_qr_tickets_and_sends_confirmation_once(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let mail = mail::fake();

    let owner = create!(User::factory() {
        stripe_secret_key: Some(ORGANIZER_STRIPE_KEY.to_owned()),
        stripe_webhook_secret: Some(ORGANIZER_STRIPE_WHSEC.to_owned()),
    })
    .await?;

    let (_event, _tier, order) = create_stripe_event_and_order(&app, &owner, "MYR", 5000, 2).await?;
    let now = laravel::now().timestamp().as_second();

    let payload = json!({
        "id": "evt_1StripeCompleted001",
        "type": "checkout.session.completed",
        "data": {
            "object": {
                "id": "cs_test_paid_001",
                "client_reference_id": order.reference,
                "payment_status": "paid",
                "payment_intent": "pi_3StripeIntent001",
                "amount_total": order.total_sen,
                "currency": "myr",
                "metadata": {
                    "order_reference": order.reference
                }
            }
        }
    })
    .to_string();

    // Include an unrelated old v1 alongside the valid v1 to verify rotation tolerance.
    let valid_sig = sign_stripe_payload(ORGANIZER_STRIPE_WHSEC, now, &payload);
    let rotated_header = format!(
        "t={now},v1=0000000000000000000000000000000000000000000000000000000000000000,{}",
        valid_sig.strip_prefix(&format!("t={now},")).expect("v1 part")
    );

    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header("stripe-signature", &rotated_header)
        .body(payload.clone())
        .await
        .assert_ok()
        .assert_json(json!({
            "outcome": "processed",
            "order_reference": order.reference,
        }));

    let paid = Order::find_or_fail(order.id).await?;
    assert_eq!(paid.status, OrderStatus::Paid);
    assert_eq!(paid.payment_provider.as_deref(), Some("stripe"));
    assert_eq!(paid.payment_ref.as_deref(), Some("pi_3StripeIntent001"));
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 2);

    mail.assert_sent_times::<OrderConfirmation>(1);
    mail.assert_sent_where::<OrderConfirmation>(|sent| {
        sent.has_to("aisha@example.my")
            && sent.subject().contains(&order.reference)
            && sent.attachments().len() == 1
            && sent.attachments()[0].mime_type() == "text/calendar"
    });

    // Replaying the exact same Stripe event returns 200 duplicate with zero extra tickets or emails.
    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header("stripe-signature", &valid_sig)
        .body(payload)
        .await
        .assert_ok()
        .assert_json(json!({
            "outcome": "duplicate",
            "order_reference": order.reference,
        }));

    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 2);
    mail.assert_sent_times::<OrderConfirmation>(1);

    Ok(())
}

#[laravel::test]
async fn stripe_webhook_rejects_amount_and_currency_mismatches_without_settling(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let mail = mail::fake();

    let owner = create!(User::factory() {
        stripe_webhook_secret: Some(ORGANIZER_STRIPE_WHSEC.to_owned()),
    })
    .await?;

    let (_event, _tier, order) = create_stripe_event_and_order(&app, &owner, "MYR", 5000, 1).await?;
    let now = laravel::now().timestamp().as_second();

    let underpaid = json!({
        "id": "evt_1Underpaid",
        "type": "checkout.session.completed",
        "data": {
            "object": {
                "id": "cs_test_underpaid",
                "client_reference_id": order.reference,
                "payment_status": "paid",
                "amount_total": order.total_sen - 100,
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
            sign_stripe_payload(ORGANIZER_STRIPE_WHSEC, now, &underpaid),
        )
        .body(underpaid)
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .assert_json(json!({ "error": "amount_mismatch" }));

    let wrong_currency = json!({
        "id": "evt_1WrongCurrency",
        "type": "checkout.session.completed",
        "data": {
            "object": {
                "id": "cs_test_wrong_curr",
                "client_reference_id": order.reference,
                "payment_status": "paid",
                "amount_total": order.total_sen,
                "currency": "usd",
                "metadata": { "order_reference": order.reference }
            }
        }
    })
    .to_string();

    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            sign_stripe_payload(ORGANIZER_STRIPE_WHSEC, now, &wrong_currency),
        )
        .body(wrong_currency)
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .assert_json(json!({ "error": "currency_mismatch" }));

    // Unpaid async checkout session is ignored cleanly without settling.
    let unpaid = json!({
        "id": "evt_1AsyncUnpaid",
        "type": "checkout.session.completed",
        "data": {
            "object": {
                "id": "cs_test_async",
                "client_reference_id": order.reference,
                "payment_status": "unpaid",
                "amount_total": order.total_sen,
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
            sign_stripe_payload(ORGANIZER_STRIPE_WHSEC, now, &unpaid),
        )
        .body(unpaid)
        .await
        .assert_ok()
        .assert_json(json!({ "outcome": "ignored" }));

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 0);
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn stripe_webhook_fails_closed_on_invalid_signature_tampered_body_expired_timestamp_or_unset_secret(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();

    // 1. Unset secret fails closed with 401.
    let owner_no_secret = User::factory().create().await?;
    let (_e0, _t0, order_no_secret) = create_stripe_event_and_order(&app, &owner_no_secret, "MYR", 3500, 1).await?;
    let now = laravel::now().timestamp().as_second();
    let payload_no_secret = json!({
        "id": "evt_1NoSecret",
        "type": "checkout.session.completed",
        "data": {
            "object": {
                "id": "cs_test_no_secret",
                "client_reference_id": order_no_secret.reference,
                "payment_status": "paid",
                "amount_total": order_no_secret.total_sen,
                "currency": "myr",
                "metadata": { "order_reference": order_no_secret.reference }
            }
        }
    })
    .to_string();

    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            sign_stripe_payload("whsec_guessed_secret_value", now, &payload_no_secret),
        )
        .body(payload_no_secret)
        .await
        .assert_unauthorized();

    // 2. Configured secret rejects missing header, wrong secret, tampered body, and stale/future timestamps.
    let owner = create!(User::factory() {
        stripe_webhook_secret: Some(ORGANIZER_STRIPE_WHSEC.to_owned()),
    })
    .await?;
    let (_event, _tier, order) = create_stripe_event_and_order(&app, &owner, "MYR", 3500, 1).await?;
    let payload = json!({
        "id": "evt_1AuthCheck",
        "type": "checkout.session.completed",
        "data": {
            "object": {
                "id": "cs_test_auth",
                "client_reference_id": order.reference,
                "payment_status": "paid",
                "amount_total": order.total_sen,
                "currency": "myr",
                "metadata": { "order_reference": order.reference }
            }
        }
    })
    .to_string();

    // Missing Stripe-Signature header.
    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .body(payload.clone())
        .await
        .assert_unauthorized();

    // Wrong signing secret.
    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            sign_stripe_payload("whsec_wrong_secret_value_1234", now, &payload),
        )
        .body(payload.clone())
        .await
        .assert_unauthorized();

    // Tampered raw body (extra trailing space changes raw bytes).
    let tampered = format!("{payload} ");
    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            sign_stripe_payload(ORGANIZER_STRIPE_WHSEC, now, &payload),
        )
        .body(tampered)
        .await
        .assert_unauthorized();

    // Timestamp older than 300 seconds (301s ago).
    let stale_ts = now - 301;
    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            sign_stripe_payload(ORGANIZER_STRIPE_WHSEC, stale_ts, &payload),
        )
        .body(payload.clone())
        .await
        .assert_unauthorized();

    // Timestamp further than 300 seconds in the future (301s ahead).
    let future_ts = now + 301;
    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            sign_stripe_payload(ORGANIZER_STRIPE_WHSEC, future_ts, &payload),
        )
        .body(payload)
        .await
        .assert_unauthorized();

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);
    assert_eq!(
        Order::find_or_fail(order_no_secret.id).await?.status,
        OrderStatus::Pending
    );

    Ok(())
}

#[laravel::test]
async fn stripe_checkout_session_expired_releases_pending_hold_and_restores_remaining(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let mail = mail::fake();

    let owner = create!(User::factory() {
        stripe_webhook_secret: Some(ORGANIZER_STRIPE_WHSEC.to_owned()),
    })
    .await?;

    let (_event, tier, order) = create_stripe_event_and_order(&app, &owner, "MYR", 4000, 3).await?;
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 17);

    let now = laravel::now().timestamp().as_second();
    let payload = json!({
        "id": "evt_1SessionExpired001",
        "type": "checkout.session.expired",
        "data": {
            "object": {
                "id": "cs_test_expired_001",
                "client_reference_id": order.reference,
                "payment_status": "unpaid",
                "metadata": { "order_reference": order.reference }
            }
        }
    })
    .to_string();

    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            sign_stripe_payload(ORGANIZER_STRIPE_WHSEC, now, &payload),
        )
        .body(payload)
        .await
        .assert_ok()
        .assert_json(json!({
            "outcome": "processed",
            "order_reference": order.reference,
        }));

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Expired);
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 20);
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = app_with_global_stripe)]
async fn stripe_webhook_rejects_non_stripe_events_and_ignores_other_signed_event_types(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = User::factory().create().await?;
    let now = laravel::now().timestamp().as_second();

    // Non-stripe manual_qr event cannot be settled by Stripe webhook -> 403.
    let manual_event = create!(Event::factory().owned_by(&owner) {
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    let manual_tier = TicketTier::factory()
        .for_(TicketTier::event, &manual_event)
        .with_capacity(10)
        .create()
        .await?;
    app.post(format!("/api/events/{}/reserve", manual_event.slug))
        .json(json!({
            "ticket_tier_id": manual_tier.id,
            "buyer_name": "Manual Buyer",
            "buyer_email": "manual@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();
    let manual_order = Order::first_where(Order::event_id.eq(manual_event.id))
        .await?
        .expect("manual order");

    let manual_payload = json!({
        "id": "evt_1ManualForge",
        "type": "checkout.session.completed",
        "data": {
            "object": {
                "id": "cs_test_manual_forge",
                "client_reference_id": manual_order.reference,
                "payment_status": "paid",
                "amount_total": manual_order.total_sen,
                "currency": "myr",
                "metadata": { "order_reference": manual_order.reference }
            }
        }
    })
    .to_string();

    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            sign_stripe_payload(GLOBAL_STRIPE_WHSEC, now, &manual_payload),
        )
        .body(manual_payload)
        .await
        .assert_forbidden();

    assert_eq!(Order::find_or_fail(manual_order.id).await?.status, OrderStatus::Pending);

    // Non-stripe toyyibpay event cannot be settled by Stripe webhook -> 422.
    let toyyib_event = create!(Event::factory().owned_by(&owner) {
        payment_provider: "toyyibpay".to_owned(),
    })
    .await?;
    let toyyib_tier = TicketTier::factory()
        .for_(TicketTier::event, &toyyib_event)
        .with_capacity(10)
        .create()
        .await?;
    app.post(format!("/api/events/{}/reserve", toyyib_event.slug))
        .json(json!({
            "ticket_tier_id": toyyib_tier.id,
            "buyer_name": "Toyyib Buyer",
            "buyer_email": "toyyib@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();
    let toyyib_order = Order::first_where(Order::event_id.eq(toyyib_event.id))
        .await?
        .expect("toyyib order");

    let toyyib_payload = json!({
        "id": "evt_1ToyyibMismatch",
        "type": "checkout.session.completed",
        "data": {
            "object": {
                "id": "cs_test_toyyib_mismatch",
                "client_reference_id": toyyib_order.reference,
                "payment_status": "paid",
                "amount_total": toyyib_order.total_sen,
                "currency": "myr",
                "metadata": { "order_reference": toyyib_order.reference }
            }
        }
    })
    .to_string();

    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            sign_stripe_payload(GLOBAL_STRIPE_WHSEC, now, &toyyib_payload),
        )
        .body(toyyib_payload)
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .assert_json(json!({ "error": "provider_mismatch" }));

    assert_eq!(Order::find_or_fail(toyyib_order.id).await?.status, OrderStatus::Pending);

    // Other valid signed Stripe event types are ignored cleanly with 200.
    let ignored_payload = json!({
        "id": "evt_1PaymentIntentCreated",
        "type": "payment_intent.created",
        "data": {
            "object": {
                "id": "pi_3Unrelated",
                "amount": 5000
            }
        }
    })
    .to_string();

    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            sign_stripe_payload(GLOBAL_STRIPE_WHSEC, now, &ignored_payload),
        )
        .body(ignored_payload)
        .await
        .assert_ok()
        .assert_json(json!({ "outcome": "ignored" }));

    // Organizer with their own stripe_webhook_secret rejects the global secret (tenant isolation).
    let isolated_owner = create!(User::factory() {
        stripe_webhook_secret: Some(ORGANIZER_STRIPE_WHSEC.to_owned()),
    })
    .await?;
    let (_e, _t, isolated_order) = create_stripe_event_and_order(&app, &isolated_owner, "MYR", 3500, 1).await?;
    let isolated_payload = json!({
        "id": "evt_1TenantIsolation",
        "type": "checkout.session.completed",
        "data": {
            "object": {
                "id": "cs_test_tenant",
                "client_reference_id": isolated_order.reference,
                "payment_status": "paid",
                "amount_total": isolated_order.total_sen,
                "currency": "myr",
                "metadata": { "order_reference": isolated_order.reference }
            }
        }
    })
    .to_string();

    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            sign_stripe_payload(GLOBAL_STRIPE_WHSEC, now, &isolated_payload),
        )
        .body(isolated_payload)
        .await
        .assert_unauthorized();

    assert_eq!(
        Order::find_or_fail(isolated_order.id).await?.status,
        OrderStatus::Pending
    );

    Ok(())
}

#[laravel::test]
async fn late_stripe_payment_returns_200_records_refund_alert_and_organizer_can_resolve_it(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = create!(User::factory() {
        stripe_secret_key: Some(ORGANIZER_STRIPE_KEY.to_owned()),
        stripe_webhook_secret: Some(ORGANIZER_STRIPE_WHSEC.to_owned()),
    })
    .await?;

    let event = create!(Event::factory().owned_by(&owner) {
        title: "Sold Out Stripe Show".to_owned(),
        currency: "MYR".to_owned(),
        payment_provider: "stripe".to_owned(),
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        capacity: 1_i32,
        remaining: 1_i32,
        price_sen: 5000_i64,
    })
    .await?;

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Late Buyer",
            "buyer_email": "late@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let lapsed = Order::first_where(Order::buyer_email.eq("late@example.my"))
        .await?
        .expect("lapsed order");

    app.travel(11.minutes());
    app::actions::orders::release_all_expired().await?;
    assert_eq!(Order::find_or_fail(lapsed.id).await?.status, OrderStatus::Expired);

    // Someone else takes the last seat.
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Winner",
            "buyer_email": "winner@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let now = laravel::now().timestamp().as_second();
    let payload = json!({
        "id": "evt_1LateRefundNeeded",
        "type": "checkout.session.completed",
        "data": {
            "object": {
                "id": "cs_test_late",
                "payment_intent": "pi_late_refund_123",
                "client_reference_id": lapsed.reference,
                "payment_status": "paid",
                "amount_total": lapsed.total_sen,
                "currency": "myr",
                "metadata": { "order_reference": lapsed.reference }
            }
        }
    })
    .to_string();

    app.post("/api/webhooks/stripe/checkout")
        .header("content-type", "application/json")
        .header(
            "stripe-signature",
            sign_stripe_payload(ORGANIZER_STRIPE_WHSEC, now, &payload),
        )
        .body(payload)
        .await
        .assert_ok()
        .assert_json(json!({
            "outcome": "needs_refund",
            "order_reference": lapsed.reference,
        }));

    let flagged = Order::find_or_fail(lapsed.id).await?;
    assert_eq!(flagged.status, OrderStatus::Expired);
    assert!(flagged.needs_refund_at.is_some());
    assert_eq!(flagged.needs_refund_ref.as_deref(), Some("pi_late_refund_123"));

    // Dashboard surfaces the refund alert in both index and event detail views.
    let index_page = app
        .get("/dashboard")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    let event_rows = index_page
        .prop("events")
        .and_then(|v| v.as_array())
        .expect("events prop");
    let ev_row = event_rows
        .iter()
        .find(|row| row["slug"] == json!(event.slug))
        .expect("event row");
    assert_eq!(ev_row["needs_refund_orders"], json!(1));

    let show_page = app
        .get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    let refund_orders = show_page
        .prop("refundOrders")
        .and_then(|v| v.as_array())
        .expect("refundOrders prop");
    assert_eq!(refund_orders.len(), 1);
    assert_eq!(refund_orders[0]["reference"], json!(lapsed.reference));

    // Organizer resolves the refund alert.
    app.post(format!("/dashboard/orders/{}/refund-resolved", lapsed.reference))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let resolved = Order::find_or_fail(lapsed.id).await?;
    assert!(resolved.needs_refund_at.is_none());
    assert!(resolved.needs_refund_ref.is_none());

    Ok(())
}
