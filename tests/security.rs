use app::config::ticketing::{DEV_SIGNING_SECRET, Ticketing};
use app::http::handlers::{order_cancellations, order_payments, orders};
use app::models::{Event, Order, OrderStatus, Ticket, TicketTier, User};
use laravel::auth::social::{self, Provider};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{url, workflow};

fn app_with_global_webhook_secret() -> Application {
    app::testing::configure()
        .with_env("TICKET_WEBHOOK_SECRET", "global-webhook-secret-value-123456")
        .create()
}

fn app_with_scanner_key() -> Application {
    app::testing::configure()
        .with_envs([
            ("TICKET_WEBHOOK_SECRET", "webhook-only-secret-value-123456"),
            ("TICKET_SCANNER_API_KEY", "scanner-only-api-key-value-123456"),
        ])
        .create()
}

fn production_app_with_sandbox_flag_on() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("TICKET_ENABLE_SANDBOX_PAYMENTS", "true"),
            (
                "TICKET_SIGNING_SECRET",
                "prod-signing-secret-that-is-at-least-32-bytes-long",
            ),
        ])
        .create()
}

#[laravel::test]
async fn webhook_fails_closed_when_secret_is_unset_or_invalid(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        payment_provider: "toyyibpay".to_owned(),
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Buyer One",
            "buyer_email": "buyer1@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("order exists");

    let payload = json!({
        "idempotency_key": "unauth-attempt-1",
        "order_reference": order.reference,
        "status": "paid",
    });

    // Missing secret header fails closed with 401.
    app.post("/api/webhooks/toyyibpay")
        .json(payload.clone())
        .await
        .assert_unauthorized();

    // Arbitrary secret header still fails closed when no secret is configured anywhere.
    app.post("/api/webhooks/toyyibpay")
        .header("x-webhook-secret", "guessed-secret")
        .json(payload)
        .await
        .assert_unauthorized();

    let reloaded = Order::find_or_fail(order.id).await?;
    assert_eq!(reloaded.status, OrderStatus::Pending);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 0);

    Ok(())
}

#[laravel::test(app = app_with_global_webhook_secret)]
async fn webhook_rejects_manual_qr_events_and_provider_mismatches(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = User::factory().create().await?;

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
        .expect("manual order exists");

    app.post("/api/webhooks/manual_qr")
        .header("x-webhook-secret", "global-webhook-secret-value-123456")
        .json(json!({
            "idempotency_key": "manual-forge-1",
            "order_reference": manual_order.reference,
            "status": "paid",
        }))
        .await
        .assert_forbidden();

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
            "buyer_name": "Gateway Buyer",
            "buyer_email": "gateway@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let toyyib_order = Order::first_where(Order::event_id.eq(toyyib_event.id))
        .await?
        .expect("toyyib order exists");

    // Wrong provider in path is rejected even with valid secret.
    app.post("/api/webhooks/stripe")
        .header("x-webhook-secret", "global-webhook-secret-value-123456")
        .json(json!({
            "idempotency_key": "wrong-provider-1",
            "order_reference": toyyib_order.reference,
            "status": "paid",
        }))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY);

    assert_eq!(Order::find_or_fail(manual_order.id).await?.status, OrderStatus::Pending);
    assert_eq!(Order::find_or_fail(toyyib_order.id).await?.status, OrderStatus::Pending);

    Ok(())
}

#[laravel::test]
async fn sandbox_payments_are_disabled_by_default(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let event = Event::factory().create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Sandbox Tester",
            "buyer_email": "sandbox@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("order exists");
    let signed_pay = url::signed_route(order_payments::store, &order)?;

    app.post(&signed_pay)
        .form([("method", "duitnow_qr")])
        .await
        .assert_forbidden();

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);

    Ok(())
}

#[laravel::test(app = production_app_with_sandbox_flag_on)]
async fn sandbox_payments_cannot_run_in_production_even_when_env_flag_is_true(app: Application) {
    assert!(app.config().app.env.is_production());
    assert!(app.config().section::<Ticketing>().enable_sandbox_payments);
    assert!(!app.config().section::<Ticketing>().sandbox_enabled());
}

#[laravel::test]
async fn unsigned_order_access_cancellation_and_payment_are_blocked(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = User::factory().create().await?;
    let intruder = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(5)
        .create()
        .await?;

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Private Buyer",
            "buyer_email": "private@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("order exists");

    // Unsigned order view, cancellation, and payment attempts are blocked.
    app.get(format!("/orders/{}", order.reference)).await.assert_forbidden();
    app.get(format!("/orders/{}", order.reference))
        .acting_as(&intruder)
        .await
        .assert_forbidden();
    app.post(format!("/orders/{}/cancellations", order.reference))
        .await
        .assert_forbidden();
    app.post(format!("/orders/{}/payments", order.reference))
        .form([("method", "duitnow_qr")])
        .await
        .assert_forbidden();

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);

    // Event organizer can view their event's order without a signature.
    app.get(format!("/orders/{}", order.reference))
        .acting_as(&owner)
        .await
        .assert_ok();

    // Buyer with the signed URL can view and cancel their own order.
    let signed_show = url::signed_route(orders::show, &order)?;
    app.get(&signed_show).await.assert_ok();

    let signed_cancel = url::signed_route(order_cancellations::store, &order)?;
    app.post(&signed_cancel).await.assert_redirect();

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Cancelled);
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 5);

    Ok(())
}

#[laravel::test]
async fn weak_passwords_are_rejected_and_registration_is_rate_limited(app: Application) -> laravel::Result<()> {
    // Common/weak password must be rejected by PasswordRule.
    app.post("/register")
        .form([
            ("name", "Weak User"),
            ("email", "weak@example.my"),
            ("password", "password123"),
            ("password_confirmation", "password123"),
        ])
        .await
        .assert_redirect();

    assert!(User::first_where(User::email.eq("weak@example.my")).await?.is_none());

    // Strong password succeeds, but leaves email_verified_at unset.
    app.post("/register")
        .form([
            ("name", "Strong Organizer"),
            ("email", "strong@example.my"),
            ("password", "Str0ng!Pass#2026"),
            ("password_confirmation", "Str0ng!Pass#2026"),
        ])
        .await
        .assert_redirect_to("/dashboard");

    let created = User::first_where(User::email.eq("strong@example.my"))
        .await?
        .expect("user created");
    assert!(created.email_verified_at.is_none());

    // Repeated sign-up attempts hit the 5/minute throttle bucket.
    for i in 0..4 {
        let _ = app
            .post("/register")
            .form([
                ("name", "Spam Bot"),
                ("email", &format!("spam{i}@example.my")),
                ("password", "Str0ng!Pass#2026"),
                ("password_confirmation", "Str0ng!Pass#2026"),
            ])
            .await;
    }

    app.post("/register")
        .form([
            ("name", "Spam Bot Blocked"),
            ("email", "spam-blocked@example.my"),
            ("password", "Str0ng!Pass#2026"),
            ("password_confirmation", "Str0ng!Pass#2026"),
        ])
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS);

    Ok(())
}

#[laravel::test]
async fn unverified_password_registration_cannot_pre_hijack_oauth_account(app: Application) -> laravel::Result<()> {
    // Attacker pre-registers the victim's email before the victim signs up.
    app.post("/register")
        .form([
            ("name", "Attacker Prehijack"),
            ("email", "victim@example.my"),
            ("password", "Attacker!Pass#2026"),
            ("password_confirmation", "Attacker!Pass#2026"),
        ])
        .await
        .assert_redirect_to("/dashboard");

    let prehijacked = User::first_where(User::email.eq("victim@example.my"))
        .await?
        .expect("prehijacked user exists");
    assert!(prehijacked.email_verified_at.is_none());
    assert!(prehijacked.password.is_some());

    // Victim later signs in with Google OAuth using their verified email.
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-victim-999")
            .name("Real Victim")
            .verified_email("victim@example.my"),
    );

    app.get("/auth/google/callback").await.assert_redirect_to("/dashboard");

    // Pre-hijack mitigation must have wiped the attacker's unverified password.
    let recovered = User::first_where(User::email.eq("victim@example.my"))
        .await?
        .expect("user exists");
    assert!(recovered.email_verified_at.is_some());
    assert!(recovered.password.is_none());

    // Attacker can no longer log in using the pre-registered password.
    app.post("/login")
        .form([("email", "victim@example.my"), ("password", "Attacker!Pass#2026")])
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn reservation_caps_concurrent_pending_holds_per_email(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let event = Event::factory().create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(50)
        .create()
        .await?;

    for _ in 0..2 {
        app.post(format!("/api/events/{}/reserve", event.slug))
            .json(json!({
                "ticket_tier_id": tier.id,
                "buyer_name": "Hoarder",
                "buyer_email": "hoarder@example.my",
                "quantity": 1,
            }))
            .await
            .assert_created();
    }

    // Third concurrent pending hold by the same buyer email is rejected.
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Hoarder",
            "buyer_email": "hoarder@example.my",
            "quantity": 1,
        }))
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS)
        .assert_json(json!({ "error": "too_many_pending_holds" }));

    Ok(())
}

#[laravel::test]
async fn unpublished_events_are_hidden_from_public_views_api_and_reservations(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = User::factory().create().await?;
    let draft = create!(Event::factory().owned_by(&owner) {
        published: false,
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &draft)
        .with_capacity(10)
        .create()
        .await?;

    app.get(format!("/events/{}", draft.slug)).await.assert_not_found();
    app.get(format!("/api/events/{}", draft.slug)).await.assert_not_found();
    app.post(format!("/api/events/{}/reserve", draft.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Sneaky Buyer",
            "buyer_email": "sneaky@example.my",
            "quantity": 1,
        }))
        .await
        .assert_not_found();

    // The organizer who owns the draft can still preview it.
    app.get(format!("/events/{}", draft.slug))
        .acting_as(&owner)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn public_api_uses_dto_and_csv_export_neutralizes_formulas(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        payment_reference: Some("INTERNAL-BANK-REF-999".to_owned()),
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .with_capacity(10)
        .create()
        .await?;

    // Public API DTO should not leak internal fields like user_id or payment_reference.
    let api_json = app.get(format!("/api/events/{}", event.slug)).await.assert_ok().text();
    assert!(!api_json.contains("user_id"));
    assert!(!api_json.contains("INTERNAL-BANK-REF-999"));

    // Reserve a free ticket with a spreadsheet formula payload as the attendee name.
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "=HYPERLINK(\"http://evil.test\",\"Click\")",
            "buyer_email": "formula@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let csv = app
        .get(format!("/dashboard/events/{}/attendees.csv", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .text();

    assert!(csv.contains("'=HYPERLINK("));
    assert!(!csv.contains(",=HYPERLINK("));

    Ok(())
}

#[laravel::test(app = app_with_scanner_key)]
async fn check_in_rejects_webhook_secret_and_accepts_dedicated_scanner_key(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let event = Event::factory().create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .with_capacity(5)
        .create()
        .await?;

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Door Guest",
            "buyer_email": "door@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let ticket = Ticket::first_where(Ticket::event_id.eq(event.id))
        .await?
        .expect("ticket issued");

    // Webhook secret must not authorize door check-in.
    app.post(format!("/api/events/{}/check-in", event.slug))
        .header("x-webhook-secret", "webhook-only-secret-value-123456")
        .json(json!({ "payload": ticket.qr_payload }))
        .await
        .assert_forbidden();

    // Dedicated scanner API key authorizes check-in.
    app.post(format!("/api/events/{}/check-in", event.slug))
        .header("x-scanner-key", "scanner-only-api-key-value-123456")
        .json(json!({ "payload": ticket.qr_payload }))
        .await
        .assert_ok()
        .assert_json(json!({ "outcome": "admitted" }));

    Ok(())
}

#[laravel::test]
async fn production_signing_secret_guard_rejects_dev_placeholder(app: Application) {
    let mut cfg = app.config().section::<Ticketing>().clone();

    cfg.signing_secret = DEV_SIGNING_SECRET.to_owned();
    assert!(!cfg.has_production_safe_signing_secret());

    cfg.signing_secret = "too-short".to_owned();
    assert!(!cfg.has_production_safe_signing_secret());

    cfg.signing_secret = "a-strong-random-signing-secret-with-more-than-32-chars".to_owned();
    assert!(cfg.has_production_safe_signing_secret());
}

const ORGANIZER_SECRET: &str = "organizer-webhook-secret-0123456789abcdef";
const GLOBAL_SECRET: &str = "global-webhook-secret-value-123456";

fn app_with_tight_reservation_caps() -> Application {
    app::testing::configure()
        .with_envs([
            ("TICKET_MAX_ACTIVE_HOLDS_PER_IP", "2"),
            ("TICKET_MAX_FREE_ORDERS_PER_EMAIL", "1"),
            ("TICKET_MAX_FREE_ORDERS_PER_IP", "2"),
        ])
        .create()
}

fn app_requiring_signed_webhooks() -> Application {
    app::testing::configure()
        .with_envs([
            ("TICKET_WEBHOOK_SECRET", GLOBAL_SECRET),
            ("TICKET_WEBHOOK_REQUIRE_SIGNATURE", "true"),
        ])
        .create()
}

fn app_with_sandbox_enabled() -> Application {
    app::testing::configure()
        .with_env("TICKET_ENABLE_SANDBOX_PAYMENTS", "true")
        .create()
}

fn app_behind_trusted_proxy() -> Application {
    app::testing::configure()
        .with_env("TRUSTED_PROXIES", "10.0.0.0/8")
        .create()
}

fn app_with_first_user_admin() -> Application {
    app::testing::configure()
        .with_env("TICKET_FIRST_USER_IS_ADMIN", "true")
        .create()
}

async fn gateway_event_with_tier(capacity: i32) -> laravel::Result<(User, Event, TicketTier)> {
    let owner = create!(User::factory() {
        payment_gateway_secret: Some(ORGANIZER_SECRET.to_owned()),
    })
    .await?;
    let event = create!(Event::factory().owned_by(&owner) {
        payment_provider: "toyyibpay".to_owned(),
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(capacity)
        .create()
        .await?;

    Ok((owner, event, tier))
}

async fn reserve(app: &Application, event: &Event, tier: &TicketTier, email: &str) -> laravel::Result<Order> {
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Buyer",
            "buyer_email": email,
            "quantity": 1,
        }))
        .await
        .assert_created();

    Ok(
        Order::first_where(Order::event_id.eq(event.id) & Order::buyer_email.eq(email))
            .await?
            .expect("order exists"),
    )
}

fn sign_body(secret: &str, body: &str) -> String {
    use hmac::{Hmac, KeyInit, Mac};

    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(body.as_bytes());
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

#[laravel::test(app = app_with_tight_reservation_caps)]
async fn unpaid_holds_are_capped_per_ip(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let event = Event::factory().create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(50)
        .create()
        .await?;

    for i in 0..2 {
        app.post(format!("/api/events/{}/reserve", event.slug))
            .with_ip([198, 51, 100, 7])
            .json(json!({
                "ticket_tier_id": tier.id,
                "buyer_name": "Scalper",
                "buyer_email": format!("scalper{i}@example.my"),
                "quantity": 1,
            }))
            .await
            .assert_created();
    }

    // Rotating email addresses doesn't get around the per-IP cap.
    app.post(format!("/api/events/{}/reserve", event.slug))
        .with_ip([198, 51, 100, 7])
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Scalper",
            "buyer_email": "scalper-rotated@example.my",
            "quantity": 1,
        }))
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS)
        .assert_json(json!({ "error": "too_many_holds_from_network" }));

    app.post(format!("/api/events/{}/reserve", event.slug))
        .with_ip([198, 51, 100, 8])
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Neighbour",
            "buyer_email": "neighbour@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test(app = app_with_tight_reservation_caps)]
async fn free_claims_are_capped_per_email_and_per_ip(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let event = Event::factory().create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .with_capacity(50)
        .create()
        .await?;

    let claim = |email: &'static str| {
        app.post(format!("/api/events/{}/reserve", event.slug))
            .with_ip([198, 51, 100, 9])
            .json(json!({
                "ticket_tier_id": tier.id,
                "buyer_name": "Free Rider",
                "buyer_email": email,
                "quantity": 1,
            }))
    };

    claim("one@example.my").await.assert_created();
    claim("one@example.my")
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS)
        .assert_json(json!({ "error": "free_order_limit_reached" }));
    claim("two@example.my").await.assert_created();
    claim("three@example.my")
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS)
        .assert_json(json!({ "error": "free_order_limit_reached" }));

    assert_eq!(Ticket::query().filter(Ticket::event_id.eq(event.id)).count().await?, 2);

    Ok(())
}

#[laravel::test(app = app_behind_trusted_proxy)]
async fn trusted_proxies_resolve_the_real_client_ip(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let event = Event::factory().create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;

    app.post(format!("/api/events/{}/reserve", event.slug))
        .with_ip([10, 0, 0, 5])
        .header("x-forwarded-for", "203.0.113.44")
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Proxied Buyer",
            "buyer_email": "proxied@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("order exists");
    assert_eq!(order.client_ip.as_deref(), Some("203.0.113.44"));

    Ok(())
}

#[laravel::test]
async fn organizer_webhook_secrets_must_be_long_and_short_legacy_secrets_fail_closed(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let organizer = User::factory().create().await?;

    app.put("/dashboard/payment-settings")
        .acting_as(&organizer)
        .form([
            ("default_payment_provider", "toyyibpay"),
            ("payment_gateway_secret", "1234"),
        ])
        .await
        .assert_invalid(&["payment_gateway_secret"]);

    assert!(User::find_or_fail(organizer.id).await?.payment_gateway_secret.is_none());

    // A short secret saved before the minimum existed no longer authorizes webhooks.
    let legacy = create!(User::factory() {
        payment_gateway_secret: Some("1234".to_owned()),
    })
    .await?;
    let event = create!(Event::factory().owned_by(&legacy) {
        payment_provider: "toyyibpay".to_owned(),
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(5)
        .create()
        .await?;
    let order = reserve(&app, &event, &tier, "legacy-buyer@example.my").await?;

    app.post("/api/webhooks/toyyibpay")
        .header("x-webhook-secret", "1234")
        .json(json!({
            "idempotency_key": "brute-1",
            "order_reference": order.reference,
            "status": "paid",
            "amount_sen": order.total_sen,
        }))
        .await
        .assert_unauthorized();

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);

    Ok(())
}

#[laravel::test]
async fn webhook_must_report_the_exact_amount_paid(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let (_owner, event, tier) = gateway_event_with_tier(5).await?;
    let order = reserve(&app, &event, &tier, "amount@example.my").await?;

    for (key, amount) in [("no-amount", None), ("underpaid", Some(order.total_sen - 1))] {
        app.post("/api/webhooks/toyyibpay")
            .header("x-webhook-secret", ORGANIZER_SECRET)
            .json(json!({
                "idempotency_key": key,
                "order_reference": order.reference,
                "status": "paid",
                "amount_sen": amount,
            }))
            .await
            .assert_status(StatusCode::UNPROCESSABLE_ENTITY);
    }

    app.post("/api/webhooks/toyyibpay")
        .header("x-webhook-secret", ORGANIZER_SECRET)
        .json(json!({
            "idempotency_key": "wrong-currency",
            "order_reference": order.reference,
            "status": "paid",
            "amount_sen": order.total_sen,
            "currency": "USD",
        }))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .assert_json(json!({ "error": "currency_mismatch" }));

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);

    app.post("/api/webhooks/toyyibpay")
        .header("x-webhook-secret", ORGANIZER_SECRET)
        .json(json!({
            "idempotency_key": "exact",
            "order_reference": order.reference,
            "status": "paid",
            "amount_sen": order.total_sen,
            "currency": event.currency,
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "outcome": "processed" }));

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Paid);

    Ok(())
}

#[laravel::test(app = app_requiring_signed_webhooks)]
async fn signed_webhooks_verify_the_raw_body(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let (_owner, event, tier) = gateway_event_with_tier(5).await?;
    let order = reserve(&app, &event, &tier, "signed@example.my").await?;

    let body = json!({
        "idempotency_key": "signed-1",
        "order_reference": order.reference,
        "status": "paid",
        "amount_sen": order.total_sen,
    })
    .to_string();

    // The plain secret header is refused when signatures are required.
    app.post("/api/webhooks/toyyibpay")
        .header("content-type", "application/json")
        .header("x-webhook-secret", GLOBAL_SECRET)
        .body(body.clone())
        .await
        .assert_unauthorized();

    // A signature over a different body is refused.
    app.post("/api/webhooks/toyyibpay")
        .header("content-type", "application/json")
        .header("x-webhook-signature", sign_body(GLOBAL_SECRET, "{}"))
        .body(body.clone())
        .await
        .assert_unauthorized();

    app.post("/api/webhooks/toyyibpay")
        .header("content-type", "application/json")
        .header("x-webhook-signature", sign_body(ORGANIZER_SECRET, &body))
        .body(body)
        .await
        .assert_ok()
        .assert_json(json!({ "outcome": "processed" }));

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Paid);

    Ok(())
}

#[laravel::test]
async fn idempotency_keys_are_scoped_to_each_order(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let (_owner, event, tier) = gateway_event_with_tier(5).await?;
    let first = reserve(&app, &event, &tier, "first@example.my").await?;
    let second = reserve(&app, &event, &tier, "second@example.my").await?;

    for order in [&first, &second] {
        app.post("/api/webhooks/toyyibpay")
            .header("x-webhook-secret", ORGANIZER_SECRET)
            .json(json!({
                "idempotency_key": "shared-key",
                "order_reference": order.reference,
                "status": "paid",
                "amount_sen": order.total_sen,
            }))
            .await
            .assert_ok()
            .assert_json(json!({ "outcome": "processed" }));
    }

    assert_eq!(Order::find_or_fail(first.id).await?.status, OrderStatus::Paid);
    assert_eq!(Order::find_or_fail(second.id).await?.status, OrderStatus::Paid);

    Ok(())
}

#[laravel::test]
async fn late_payments_reclaim_seats_or_are_flagged_for_refund(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let (_owner, event, tier) = gateway_event_with_tier(1).await?;
    let late = reserve(&app, &event, &tier, "late@example.my").await?;

    app.travel(11.minutes());
    app::actions::orders::release_all_expired().await?;
    assert_eq!(Order::find_or_fail(late.id).await?.status, OrderStatus::Expired);

    // The seat is still free, so the late payment reclaims it and issues the ticket.
    app.post("/api/webhooks/toyyibpay")
        .header("x-webhook-secret", ORGANIZER_SECRET)
        .json(json!({
            "idempotency_key": "late-1",
            "order_reference": late.reference,
            "status": "paid",
            "amount_sen": late.total_sen,
        }))
        .await
        .assert_ok();

    assert_eq!(Order::find_or_fail(late.id).await?.status, OrderStatus::Paid);
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 0);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(late.id)).count().await?, 1);

    // Once someone else takes the seat, a late payment is flagged instead of overselling.
    let (_owner, event, tier) = gateway_event_with_tier(1).await?;
    let lapsed = reserve(&app, &event, &tier, "lapsed@example.my").await?;
    app.travel(11.minutes());
    app::actions::orders::release_all_expired().await?;
    reserve(&app, &event, &tier, "took-the-seat@example.my").await?;

    app.post("/api/webhooks/toyyibpay")
        .header("x-webhook-secret", ORGANIZER_SECRET)
        .json(json!({
            "idempotency_key": "late-2",
            "order_reference": lapsed.reference,
            "status": "paid",
            "amount_sen": lapsed.total_sen,
        }))
        .await
        .assert_status(StatusCode::CONFLICT)
        .assert_json(json!({ "outcome": "needs_refund" }));

    assert_eq!(Order::find_or_fail(lapsed.id).await?.status, OrderStatus::Expired);
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 0);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(lapsed.id)).count().await?, 0);

    Ok(())
}

#[laravel::test(app = app_with_sandbox_enabled)]
async fn sandbox_checkout_cannot_settle_non_sandbox_events(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(5)
        .create()
        .await?;
    let order = reserve(&app, &event, &tier, "self-pay@example.my").await?;

    let signed_pay = url::signed_route(order_payments::store, &order)?;
    app.post(&signed_pay)
        .form([("method", "duitnow_qr")])
        .await
        .assert_forbidden();

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);

    Ok(())
}

#[laravel::test]
async fn new_accounts_are_not_admins_unless_promoted_from_the_console(app: Application) -> laravel::Result<()> {
    app.post("/register")
        .form([
            ("name", "First Visitor"),
            ("email", "first@example.my"),
            ("password", "Str0ng!Pass#2026"),
            ("password_confirmation", "Str0ng!Pass#2026"),
        ])
        .await
        .assert_redirect_to("/dashboard");

    let first = User::first_where(User::email.eq("first@example.my"))
        .await?
        .expect("user exists");
    assert!(!first.is_admin);

    app.command("users:make-admin first@example.my")
        .await
        .assert_successful();
    assert!(User::find_or_fail(first.id).await?.is_admin);

    app.command("users:make-admin first@example.my --revoke")
        .await
        .assert_successful();
    assert!(!User::find_or_fail(first.id).await?.is_admin);

    app.command("users:make-admin nobody@example.my").await.assert_failed();

    Ok(())
}

#[laravel::test(app = app_with_first_user_admin)]
async fn first_user_admin_can_be_opted_into(app: Application) -> laravel::Result<()> {
    app.post("/register")
        .form([
            ("name", "Owner"),
            ("email", "owner@example.my"),
            ("password", "Str0ng!Pass#2026"),
            ("password_confirmation", "Str0ng!Pass#2026"),
        ])
        .await
        .assert_redirect_to("/dashboard");

    let owner = User::first_where(User::email.eq("owner@example.my"))
        .await?
        .expect("user exists");
    assert!(owner.is_admin);

    Ok(())
}

#[laravel::test]
async fn web_responses_include_modern_security_headers_and_logout_clears_site_data(
    app: Application,
) -> laravel::Result<()> {
    let response = app.get("/").await;
    response.assert_ok();
    assert_eq!(response.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(response.header("x-frame-options"), Some("SAMEORIGIN"));
    assert_eq!(
        response.header("referrer-policy"),
        Some("strict-origin-when-cross-origin")
    );
    assert_eq!(
        response.header("cross-origin-opener-policy"),
        Some("same-origin-allow-popups")
    );
    assert_eq!(
        response.header("permissions-policy"),
        Some("camera=(self), geolocation=(), microphone=()")
    );
    assert_eq!(
        response.header("content-security-policy"),
        Some("frame-ancestors 'self'; object-src 'none'; base-uri 'none'")
    );

    let user = User::factory().create().await?;
    let logout = app.post("/logout").acting_as(&user).await;
    logout.assert_redirect_to("/");
    assert_eq!(
        logout.header("clear-site-data"),
        Some("\"cookies\", \"storage\", \"cache\"")
    );

    Ok(())
}

#[laravel::test]
async fn ipv6_rate_limits_and_network_holds_group_by_64_subnet(app: Application) -> laravel::Result<()> {
    use std::net::Ipv6Addr;

    let _workflows = workflow::fake();
    let event = Event::factory().create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;

    for i in 1..=4 {
        let ip = Ipv6Addr::new(0x2001, 0xdb8, 0xabcd, 0xef01, 0, 0, 0, i);
        let email = format!("ipv6-hold-{i}@example.my");
        app.post(format!("/api/events/{}/reserve", event.slug))
            .with_ip(ip)
            .json(json!({
                "ticket_tier_id": tier.id,
                "buyer_name": "IPv6 Buyer",
                "buyer_email": email,
                "quantity": 1,
            }))
            .await
            .assert_created();

        let order = Order::first_where(Order::event_id.eq(event.id) & Order::buyer_email.eq(email))
            .await?
            .expect("order exists");
        assert_eq!(order.client_ip.as_deref(), Some("2001:db8:abcd:ef01::/64"));
    }

    app.post(format!("/api/events/{}/reserve", event.slug))
        .with_ip(Ipv6Addr::new(0x2001, 0xdb8, 0xabcd, 0xef01, 0, 0, 0, 5))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "IPv6 Rotated",
            "buyer_email": "ipv6-hold-5@example.my",
            "quantity": 1,
        }))
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS)
        .assert_json(json!({ "error": "too_many_holds_from_network" }));

    app.post(format!("/api/events/{}/reserve", event.slug))
        .with_ip(Ipv6Addr::new(0x2001, 0xdb8, 0xabcd, 0xef02, 0, 0, 0, 1))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Other Subnet",
            "buyer_email": "ipv6-other-subnet@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let user = User::factory().create().await?;
    for i in 1..=5 {
        let ip = Ipv6Addr::new(0x2001, 0xdb8, 0x1111, 0x2222, 0, 0, 0, i);
        app.post("/login")
            .header("accept", "application/json")
            .with_ip(ip)
            .form([("email", user.email.as_str()), ("password", "Wrong!Pass#2026")])
            .await
            .assert_status(StatusCode::UNPROCESSABLE_ENTITY);
    }

    app.post("/login")
        .header("accept", "application/json")
        .with_ip(Ipv6Addr::new(0x2001, 0xdb8, 0x1111, 0x2222, 0, 0, 0, 6))
        .form([("email", user.email.as_str()), ("password", "Wrong!Pass#2026")])
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS);

    app.post("/login")
        .header("accept", "application/json")
        .with_ip(Ipv6Addr::new(0x2001, 0xdb8, 0x1111, 0x2223, 0, 0, 0, 1))
        .form([("email", user.email.as_str()), ("password", "Wrong!Pass#2026")])
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY);

    Ok(())
}

#[laravel::test]
async fn embed_widget_allows_framing_and_enforces_publish_and_custom_domain_isolation(
    app: Application,
) -> laravel::Result<()> {
    let owner = create!(User::factory() {
        organizer_handle: Some("embed-owner".to_owned()),
        organizer_custom_domain: Some("tickets.owner-club.example".to_owned()),
        is_approved_organizer: true,
    })
    .await?;
    let other_organizer = create!(User::factory() {
        organizer_handle: Some("embed-other".to_owned()),
        organizer_custom_domain: Some("tickets.other-club.example".to_owned()),
        is_approved_organizer: true,
    })
    .await?;

    let published = create!(Event::factory().owned_by(&owner) {
        published: true,
    })
    .await?;
    let _tier = TicketTier::factory()
        .for_(TicketTier::event, &published)
        .with_capacity(20)
        .create()
        .await?;
    let draft = create!(Event::factory().owned_by(&owner) {
        published: false,
    })
    .await?;

    let embed_response = app.get(format!("/embed/events/{}", published.slug)).await;
    embed_response.assert_ok();
    assert_eq!(embed_response.header("x-frame-options"), None);
    assert_eq!(embed_response.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(
        embed_response.header("content-security-policy"),
        Some("object-src 'none'; base-uri 'none'")
    );
    assert_eq!(
        embed_response.header("referrer-policy"),
        Some("strict-origin-when-cross-origin")
    );
    embed_response.assert_inertia().component("Events/Embed");

    // Unpublished events never render in the public embed widget, even for the owner.
    app.get(format!("/embed/events/{}", draft.slug))
        .await
        .assert_not_found();
    app.get(format!("/embed/events/{}", draft.slug))
        .acting_as(&owner)
        .await
        .assert_not_found();

    // Custom-domain tenant isolation applies to embed widgets.
    app.get(format!("/embed/events/{}", published.slug))
        .header("host", other_organizer.organizer_custom_domain.as_deref().unwrap())
        .await
        .assert_not_found();
    app.get(format!("/embed/events/{}", published.slug))
        .header("host", owner.organizer_custom_domain.as_deref().unwrap())
        .await
        .assert_ok();

    Ok(())
}
