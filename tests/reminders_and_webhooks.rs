use std::net::IpAddr;

use app::actions::check_ins::{self, CheckInResult};
use app::actions::reminders;
use app::actions::tickets::{self, TicketActor};
use app::jobs::{DeliverWebhookJob, SendEventRemindersJob};
use app::mail::EventReminderMail;
use app::models::{
    Event, Order, OrderStatus, Ticket, TicketTier, User, WebhookDelivery, WebhookDeliveryStatus, WebhookEndpoint,
};
use app::services::ticket_signer;
use app::services::webhooks::{
    HEADER_DELIVERY, HEADER_EVENT, HEADER_SIGNATURE, HEADER_TIMESTAMP, is_public_ip, validate_webhook_url,
    verify_signature,
};
use laravel::http::{Method, client};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::{mail, queue, workflow};

async fn create_paid_ticket(
    event: &Event,
    tier: &TicketTier,
    order: &Order,
    code: &str,
    attendee_name: &str,
    attendee_email: &str,
) -> laravel::Result<Ticket> {
    let qr_payload = ticket_signer::sign(code, event.id, tier.id);
    create!(Ticket::factory() {
        code: code.to_owned(),
        order: order,
        event: event,
        ticket_tier: tier,
        attendee_name: attendee_name.to_owned(),
        attendee_email: attendee_email.to_owned(),
        qr_payload,
        checked_in_at: None::<laravel::time::Timestamp>,
        reminder_sent_at: None::<laravel::time::Timestamp>,
    })
    .await
}

#[laravel::test]
async fn reminders_respect_window_group_per_attendee_skip_voided_and_never_duplicate(
    app: Application,
) -> laravel::Result<()> {
    let queue = queue::fake();
    let mail = mail::fake();

    let owner = User::factory().create().await?;
    let now = laravel::now();

    // 1. Eligible event: published, send_reminders=true, starts in 12 hours.
    let eligible = create!(Event::factory().owned_by(&owner) {
        title: "Tomorrow Summit".to_owned(),
        published: true,
        send_reminders: true,
        starts_at: now.plus(12.hours()).timestamp(),
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &eligible)
        .with_capacity(20)
        .create()
        .await?;

    let order_a = create!(Order::factory() {
        event: &eligible,
        ticket_tier: &tier,
        buyer_name: "Alice Tan".to_owned(),
        buyer_email: "alice@example.my".to_owned(),
        quantity: 2,
        status: OrderStatus::Paid,
        paid_at: Some(now.timestamp()),
    })
    .await?;
    let alice_t1 = create_paid_ticket(
        &eligible,
        &tier,
        &order_a,
        "TKT-REM-A1",
        "Alice Tan",
        "alice@example.my",
    )
    .await?;
    let alice_t2 = create_paid_ticket(
        &eligible,
        &tier,
        &order_a,
        "TKT-REM-A2",
        "Alice Tan",
        "alice@example.my",
    )
    .await?;

    let order_b = create!(Order::factory() {
        event: &eligible,
        ticket_tier: &tier,
        buyer_name: "Bob Lim".to_owned(),
        buyer_email: "bob@example.my".to_owned(),
        quantity: 1,
        status: OrderStatus::Paid,
        paid_at: Some(now.timestamp()),
    })
    .await?;
    let bob_t = create_paid_ticket(&eligible, &tier, &order_b, "TKT-REM-B1", "Bob Lim", "bob@example.my").await?;

    // Voided order must NOT get a reminder.
    let voided_order = create!(Order::factory() {
        event: &eligible,
        ticket_tier: &tier,
        buyer_name: "Voided Guest".to_owned(),
        buyer_email: "voided@example.my".to_owned(),
        quantity: 1,
        status: OrderStatus::Voided,
        voided_at: Some(now.timestamp()),
    })
    .await?;
    create_paid_ticket(
        &eligible,
        &tier,
        &voided_order,
        "TKT-REM-V1",
        "Voided Guest",
        "voided@example.my",
    )
    .await?;

    // 2. Non-eligible events: >24h away, draft, send_reminders=false, already started.
    let too_far = create!(Event::factory().owned_by(&owner) {
        published: true,
        send_reminders: true,
        starts_at: now.plus(36.hours()).timestamp(),
    })
    .await?;
    let far_tier = TicketTier::factory().for_(TicketTier::event, &too_far).create().await?;
    let far_order = create!(Order::factory() {
        event: &too_far,
        ticket_tier: &far_tier,
        status: OrderStatus::Paid,
    })
    .await?;
    create_paid_ticket(&too_far, &far_tier, &far_order, "TKT-FAR-1", "Far", "far@example.my").await?;

    let draft = create!(Event::factory().owned_by(&owner) {
        published: false,
        send_reminders: true,
        starts_at: now.plus(6.hours()).timestamp(),
    })
    .await?;
    let draft_tier = TicketTier::factory().for_(TicketTier::event, &draft).create().await?;
    let draft_order = create!(Order::factory() {
        event: &draft,
        ticket_tier: &draft_tier,
        status: OrderStatus::Paid,
    })
    .await?;
    create_paid_ticket(
        &draft,
        &draft_tier,
        &draft_order,
        "TKT-DRF-1",
        "Draft",
        "draft@example.my",
    )
    .await?;

    let opted_out = create!(Event::factory().owned_by(&owner) {
        published: true,
        send_reminders: false,
        starts_at: now.plus(6.hours()).timestamp(),
    })
    .await?;
    let opt_tier = TicketTier::factory()
        .for_(TicketTier::event, &opted_out)
        .create()
        .await?;
    let opt_order = create!(Order::factory() {
        event: &opted_out,
        ticket_tier: &opt_tier,
        status: OrderStatus::Paid,
    })
    .await?;
    create_paid_ticket(&opted_out, &opt_tier, &opt_order, "TKT-OPT-1", "Opt", "opt@example.my").await?;

    let past = create!(Event::factory().owned_by(&owner) {
        published: true,
        send_reminders: true,
        starts_at: now.minus(2.hours()).timestamp(),
    })
    .await?;
    let past_tier = TicketTier::factory().for_(TicketTier::event, &past).create().await?;
    let past_order = create!(Order::factory() {
        event: &past,
        ticket_tier: &past_tier,
        status: OrderStatus::Paid,
    })
    .await?;
    create_paid_ticket(&past, &past_tier, &past_order, "TKT-PST-1", "Past", "past@example.my").await?;

    // Running command queues ONLY the eligible event.
    app.command("tickets:send-reminders").await.assert_successful();
    queue.assert_pushed_times::<SendEventRemindersJob>(1);
    queue.assert_pushed_where::<SendEventRemindersJob>(|job| job.event_id == eligible.id);

    // Executing job sends 1 grouped email to Alice (2 tickets) + 1 email to Bob (1 ticket), skips voided.
    app.job(SendEventRemindersJob { event_id: eligible.id })
        .await
        .assert_succeeded();
    mail.assert_sent_times::<EventReminderMail>(2);
    mail.assert_sent_to::<EventReminderMail>("alice@example.my");
    mail.assert_sent_to::<EventReminderMail>("bob@example.my");

    assert!(Ticket::find_or_fail(alice_t1.id).await?.reminder_sent_at.is_some());
    assert!(Ticket::find_or_fail(alice_t2.id).await?.reminder_sent_at.is_some());
    assert!(Ticket::find_or_fail(bob_t.id).await?.reminder_sent_at.is_some());

    // Re-running sender and command sends 0 duplicates.
    let second_run = reminders::send_event_reminders(eligible.id).await?;
    assert_eq!(second_run, 0);
    mail.assert_sent_times::<EventReminderMail>(2);

    // Dashboard exposes reminderSummary counts.
    let dash = app
        .get(format!("/dashboard/events/{}", eligible.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    let summary = dash.prop("reminderSummary").expect("reminderSummary prop");
    assert_eq!(summary["enabled"], json!(true));
    assert_eq!(summary["sentCount"], json!(3));
    assert_eq!(summary["pendingCount"], json!(0));

    Ok(())
}

#[test]
fn webhook_url_validator_and_ip_classifier_block_ssrf_targets() {
    let blocked_ips = [
        "127.0.0.1",
        "10.0.0.1",
        "172.16.0.5",
        "192.168.1.10",
        "169.254.169.254",
        "100.64.0.1",
        "0.0.0.0",
        "192.0.2.1",
        "198.18.0.1",
        "240.0.0.1",
        "::1",
        "::",
        "fc00::1",
        "fe80::1",
        "2001:db8::1",
        "::ffff:169.254.169.254",
    ];
    for raw in blocked_ips {
        let ip: IpAddr = raw.parse().expect("valid ip");
        assert!(!is_public_ip(ip), "expected {raw} to be blocked");
    }

    let allowed_ips = ["93.184.216.34", "1.1.1.1", "2606:2800:220:1:248:1893:25c8:1946"];
    for raw in allowed_ips {
        let ip: IpAddr = raw.parse().expect("valid ip");
        assert!(is_public_ip(ip), "expected {raw} to be allowed");
    }

    let blocked_urls = [
        "http://hooks.example.org/ticketrs",
        "https://localhost/hook",
        "https://127.0.0.1/hook",
        "https://10.0.0.1/hook",
        "https://192.168.1.1/hook",
        "https://169.254.169.254/latest/meta-data",
        "https://[::ffff:169.254.169.254]/hook",
        "https://user:pass@hooks.example.org/hook",
        "https://hooks.example.org:6379/hook",
        "https://redis/hook",
        "https://api.internal/hook",
    ];
    for url in blocked_urls {
        assert!(validate_webhook_url(url).is_err(), "expected {url} to be rejected");
    }

    assert!(validate_webhook_url("https://hooks.example.org/ticketrs").is_ok());
    assert!(validate_webhook_url("https://hooks.example.org:8443/ticketrs").is_ok());
}

#[laravel::test]
async fn organizer_webhooks_enforce_auth_cap_sign_events_and_redeliver(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        published: true,
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .with_capacity(10)
        .create()
        .await?;

    // 1. Non-owner is denied.
    app.post(format!("/dashboard/events/{}/webhooks", event.slug))
        .acting_as(&stranger)
        .json(json!({
            "url": "https://hooks.example.org/stranger",
            "events": ["order.paid"],
            "is_active": true,
        }))
        .await
        .assert_forbidden();

    // 2. SSRF URL is rejected at registration time.
    app.post(format!("/dashboard/events/{}/webhooks", event.slug))
        .acting_as(&owner)
        .json(json!({
            "url": "http://169.254.169.254/latest/meta-data",
            "events": ["order.paid"],
            "is_active": true,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["url"]);

    // 3. Owner creates a webhook subscribing to all 4 domain events.
    app.post(format!("/dashboard/events/{}/webhooks", event.slug))
        .acting_as(&owner)
        .json(json!({
            "url": "https://hooks.example.org/ticketrs",
            "description": "Primary hook",
            "events": ["order.paid", "order.voided", "ticket.checked_in", "ticket.transferred"],
            "is_active": true,
        }))
        .await
        .assert_redirect();

    let endpoint = WebhookEndpoint::first_where(WebhookEndpoint::event_id.eq(event.id))
        .await?
        .expect("endpoint created");
    let signing_secret = endpoint.signing_secret.as_str().to_owned();
    assert!(signing_secret.starts_with("whsec_"));

    // Dashboard never exposes raw signing_secret.
    let dash = app
        .get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .await;
    dash.assert_ok();
    let dash_text = dash.text();
    assert!(!dash_text.contains(&signing_secret));
    let dash_page = dash.assert_inertia();
    let endpoints_prop = dash_page
        .prop("webhookEndpoints")
        .and_then(|v| v.as_array())
        .expect("webhookEndpoints prop");
    assert_eq!(endpoints_prop.len(), 1);
    assert!(
        endpoints_prop[0]["secret_hint"]
            .as_str()
            .expect("hint")
            .starts_with("whsec_••••")
    );

    // 4. End-to-end signed deliveries for order.paid, ticket.checked_in, ticket.transferred, order.voided, webhook.test.
    let http = client::fake().with("hooks.example.org/*", "ok");

    // order.paid (free RSVP confirms immediately)
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Hook Buyer",
            "buyer_email": "hook@example.my",
            "quantity": 2,
        }))
        .await
        .assert_created();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("order created");
    let tickets = Ticket::query()
        .filter(Ticket::order_id.eq(order.id))
        .order_by(Ticket::id.asc())
        .get()
        .await?;

    // ticket.checked_in
    let scan_res = check_ins::scan_ticket(&event, &tickets[0].code).await?;
    assert!(matches!(scan_res, CheckInResult::Admitted { .. }));

    // ticket.transferred
    tickets::transfer_ticket(
        tickets[1].id,
        "New Holder".to_owned(),
        "new@example.my".to_owned(),
        TicketActor::organizer(&owner),
    )
    .await
    .expect("transfer should succeed");

    // order.voided
    app.post(format!("/dashboard/orders/{}/void", order.reference))
        .acting_as(&owner)
        .form([("void_reason", "Test void")])
        .await
        .assert_redirect();

    // webhook.test
    app.post(format!(
        "/dashboard/events/{}/webhooks/{}/test",
        event.slug, endpoint.id
    ))
    .acting_as(&owner)
    .await
    .assert_redirect();

    http.assert_sent_count(5);
    let mut seen_events = Vec::new();
    for request in http.sent() {
        assert_eq!(request.method(), Method::POST);
        let event_name = request.header(HEADER_EVENT).expect("event header").to_owned();
        let delivery_id = request.header(HEADER_DELIVERY).expect("delivery header");
        assert!(delivery_id.starts_with("whd_"));
        assert!(request.header(HEADER_TIMESTAMP).is_some());
        let sig = request.header(HEADER_SIGNATURE).expect("signature header");
        assert!(
            verify_signature(&signing_secret, sig, request.body()),
            "signature must verify for {event_name}"
        );
        seen_events.push(event_name);
    }
    for expected in [
        "order.paid",
        "ticket.checked_in",
        "ticket.transferred",
        "order.voided",
        "webhook.test",
    ] {
        assert!(
            seen_events.iter().any(|name| name == expected),
            "missing webhook event {expected} in {seen_events:?}"
        );
    }

    // 5. Failed delivery (500) records failure and manual redeliver succeeds on retry.
    let failing_delivery = create!(WebhookDelivery {
        webhook_endpoint_id: endpoint.id,
        event_id: event.id,
        delivery_id: format!("whd_{}", laravel::str::ulid()),
        event_type: "webhook.test".to_owned(),
        payload_json: json!({ "event": "webhook.test", "data": { "retry": true } }).to_string(),
        status: WebhookDeliveryStatus::Pending,
        attempts: 0_i32,
    })
    .await?;

    {
        let _fail_http = client::fake().with("hooks.example.org/*", 500);
        app.job(DeliverWebhookJob {
            delivery_id: failing_delivery.id,
        })
        .await
        .assert_failed();
    }

    let failed = WebhookDelivery::find_or_fail(failing_delivery.id).await?;
    assert_eq!(failed.status, WebhookDeliveryStatus::Failed);
    assert_eq!(failed.attempts, 1);
    assert_eq!(failed.response_status, Some(500));

    {
        let _ok_http = client::fake().with("hooks.example.org/*", 200);
        app.post(format!(
            "/dashboard/events/{}/webhook-deliveries/{}/redeliver",
            event.slug, failing_delivery.id
        ))
        .acting_as(&owner)
        .await
        .assert_redirect();
    }

    let recovered = WebhookDelivery::find_or_fail(failing_delivery.id).await?;
    assert_eq!(recovered.status, WebhookDeliveryStatus::Delivered);
    assert_eq!(recovered.attempts, 2);
    assert_eq!(recovered.response_status, Some(200));

    // 6. Enforce max 5 webhook endpoints per event.
    for i in 1..=4 {
        app.post(format!("/dashboard/events/{}/webhooks", event.slug))
            .acting_as(&owner)
            .json(json!({
                "url": format!("https://hooks.example.org/ep-{i}"),
                "events": ["order.paid"],
                "is_active": true,
            }))
            .await
            .assert_redirect();
    }
    app.post(format!("/dashboard/events/{}/webhooks", event.slug))
        .acting_as(&owner)
        .json(json!({
            "url": "https://hooks.example.org/ep-overflow",
            "events": ["order.paid"],
            "is_active": true,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["url"]);

    Ok(())
}
