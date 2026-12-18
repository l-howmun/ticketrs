use app::http::handlers::{order_calendars, orders, ticket_recoveries};
use app::mail::{OrderConfirmation, TicketRecovery};
use app::models::{Event, Order, OrderStatus, Ticket, TicketTier, User};
use laravel::rate_limit::TooManyAttempts;
use laravel::testing::prelude::*;
use laravel::{mail, url, workflow};

const ORGANIZER_SECRET: &str = "toyyib-organizer-webhook-secret-for-email-tests";

#[laravel::test]
async fn free_rsvp_sends_confirmation_email_with_signed_pass_url_and_ics_attachment(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let mail = mail::fake();

    let event = laravel::model::create!(Event::factory() {
        title: "Rust KL Meetup, Vol. 4; Evening Edition".to_owned(),
        venue: "WORQ KL Sentral".to_owned(),
        city: "Kuala Lumpur".to_owned(),
        is_free: true,
        payment_provider: "free".to_owned(),
    })
    .await?;

    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .with_capacity(20)
        .create()
        .await?;

    app.post(format!("/events/{}/orders", event.slug))
        .form([
            ("ticket_tier_id", tier.id.to_string()),
            ("buyer_name", "Farah Nadia".to_owned()),
            ("buyer_email", "Farah@Example.MY".to_owned()),
            ("quantity", "2".to_owned()),
        ])
        .await
        .assert_redirect();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("free order created");
    assert_eq!(order.status, OrderStatus::Paid);

    let tickets = Ticket::query()
        .filter(Ticket::order_id.eq(order.id))
        .order_by(Ticket::id.asc())
        .get()
        .await?;
    assert_eq!(tickets.len(), 2);

    mail.assert_sent_times::<OrderConfirmation>(1);
    mail.assert_sent_to::<OrderConfirmation>("farah@example.my");

    let sent = mail.sent::<OrderConfirmation>().into_iter().next().expect("sent email");
    assert!(sent.subject().contains(&event.title));
    assert!(sent.subject().contains(&order.reference));

    let html = sent.html().expect("html body");
    let text = sent.text().expect("text body");
    let pass_url = &sent.mailable().pass_url;
    assert!(pass_url.contains(&format!("/orders/{}", order.reference)));
    assert!(pass_url.contains("signature="));
    assert!(html.contains(pass_url));
    assert!(text.contains(&order.reference));
    assert!(text.contains("Free RSVP"));
    for ticket in &tickets {
        assert!(html.contains(&ticket.code));
    }

    assert_eq!(sent.attachments().len(), 1);
    let attachment = &sent.attachments()[0];
    assert!(attachment.file_name().ends_with(".ics"));
    assert_eq!(attachment.mime_type(), "text/calendar");

    let ics = String::from_utf8(attachment.bytes().await?.to_vec()).expect("valid utf-8 ics");
    assert!(ics.contains("\r\n"));
    assert!(ics.starts_with("BEGIN:VCALENDAR\r\n"));
    assert!(ics.contains("VERSION:2.0\r\n"));
    assert!(ics.contains("PRODID:-//TicketRS//Ticketing//EN\r\n"));
    assert!(ics.contains("METHOD:PUBLISH\r\n"));
    assert!(ics.contains("BEGIN:VEVENT\r\n"));
    assert!(ics.contains(&format!("UID:order-{}@ticketrs\r\n", order.reference)));
    assert!(ics.contains("SUMMARY:Rust KL Meetup\\, Vol. 4\\; Evening Edition\r\n"));
    assert!(ics.contains("LOCATION:WORQ KL Sentral\\, Kuala Lumpur\r\n"));
    assert!(ics.contains(&order.reference));
    assert!(ics.contains(pass_url));
    assert!(ics.ends_with("END:VEVENT\r\nEND:VCALENDAR\r\n"));

    Ok(())
}

#[laravel::test]
async fn pending_manual_qr_order_emails_only_after_organizer_approval(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let mail = mail::fake();

    let organizer = User::factory().create().await?;
    let event = laravel::model::create!(Event::factory().owned_by(&organizer) {
        title: "Indie Synth Night".to_owned(),
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;

    app.post(format!("/events/{}/orders", event.slug))
        .form([
            ("ticket_tier_id", tier.id.to_string()),
            ("buyer_name", "Aiman".to_owned()),
            ("buyer_email", "aiman@example.my".to_owned()),
            ("quantity", "1".to_owned()),
        ])
        .await
        .assert_redirect();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("pending manual order created");
    assert_eq!(order.status, OrderStatus::Pending);
    mail.assert_nothing_sent();

    app.post(format!("/dashboard/orders/{}/approve", order.reference))
        .acting_as(&organizer)
        .await
        .assert_redirect();

    mail.assert_sent_times::<OrderConfirmation>(1);
    mail.assert_sent_where::<OrderConfirmation>(|sent| {
        sent.has_to("aiman@example.my")
            && sent.subject().contains(&order.reference)
            && sent.attachments().len() == 1
            && sent.attachments()[0].mime_type() == "text/calendar"
    });

    // Re-approving an already paid order must not send a second confirmation email.
    app.post(format!("/dashboard/orders/{}/approve", order.reference))
        .acting_as(&organizer)
        .await
        .assert_redirect();

    mail.assert_sent_times::<OrderConfirmation>(1);

    Ok(())
}

#[laravel::test]
async fn payment_webhook_sends_confirmation_email_strictly_once_even_when_replayed(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let mail = mail::fake();

    let organizer = laravel::model::create!(User::factory() {
        payment_gateway_secret: Some(ORGANIZER_SECRET.to_owned()),
    })
    .await?;
    let event = laravel::model::create!(Event::factory().owned_by(&organizer) {
        title: "KL Dev Summit".to_owned(),
        payment_provider: "toyyibpay".to_owned(),
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(20)
        .create()
        .await?;

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Kumar",
            "buyer_email": "kumar@example.my",
            "quantity": 2,
        }))
        .await
        .assert_created();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("pending order exists");
    mail.assert_nothing_sent();

    let webhook_body = json!({
        "idempotency_key": "toyyib-email-1001",
        "order_reference": order.reference,
        "status": "paid",
        "provider_ref": "TP-EMAIL-1001",
        "amount_sen": order.total_sen,
    });

    app.post("/api/webhooks/toyyibpay")
        .header("x-webhook-secret", ORGANIZER_SECRET)
        .json(webhook_body.clone())
        .await
        .assert_ok()
        .assert_json(json!({ "outcome": "processed" }));

    mail.assert_sent_times::<OrderConfirmation>(1);
    mail.assert_sent_to::<OrderConfirmation>("kumar@example.my");

    // Identical replay hits webhook idempotency and sends nothing.
    app.post("/api/webhooks/toyyibpay")
        .header("x-webhook-secret", ORGANIZER_SECRET)
        .json(webhook_body)
        .await
        .assert_ok()
        .assert_json(json!({ "outcome": "duplicate" }));

    // Distinct idempotency key for an already-paid order hits Confirmation::AlreadyPaid and sends nothing.
    app.post("/api/webhooks/toyyibpay")
        .header("x-webhook-secret", ORGANIZER_SECRET)
        .json(json!({
            "idempotency_key": "toyyib-email-1002-late-retry",
            "order_reference": order.reference,
            "status": "paid",
            "provider_ref": "TP-EMAIL-1002",
            "amount_sen": order.total_sen,
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "outcome": "processed" }));

    mail.assert_sent_times::<OrderConfirmation>(1);

    Ok(())
}

#[laravel::test]
async fn calendar_ics_download_requires_signature_or_organizer_and_paid_status(
    app: Application,
) -> laravel::Result<()> {
    let organizer = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let starts_at: laravel::time::Timestamp = "2027-03-10T11:00:00Z".parse()?;

    let event = laravel::model::create!(Event::factory().owned_by(&organizer) {
        title: "Open Source Night, KL".to_owned(),
        venue: "APW Bangsar".to_owned(),
        city: "Kuala Lumpur".to_owned(),
        starts_at,
        ends_at: None::<laravel::time::Timestamp>,
    })
    .await?;
    let tier = TicketTier::factory().for_(TicketTier::event, &event).create().await?;

    let paid_order = laravel::model::create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        status: OrderStatus::Paid,
        paid_at: Some(laravel::now().timestamp()),
        buyer_name: "Mei Ling".to_owned(),
        buyer_email: "meiling@example.my".to_owned(),
    })
    .await?;

    let pending_order = laravel::model::create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        status: OrderStatus::Pending,
    })
    .await?;

    // Unsigned guest request is rejected with 403.
    app.get(format!("/orders/{}/calendar.ics", paid_order.reference))
        .await
        .assert_forbidden();

    // Unrelated signed-in user without signature is rejected with 403.
    app.get(format!("/orders/{}/calendar.ics", paid_order.reference))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    // Signed URL for pending order returns 404 (calendar invite is only for paid orders).
    let pending_cal_url = url::signed_route(order_calendars::show, &pending_order)?;
    app.get(&pending_cal_url).await.assert_not_found();

    // Valid signed URL for paid order succeeds with RFC 5545 calendar content and +2h DTEND fallback.
    let paid_cal_url = url::signed_route(order_calendars::show, &paid_order)?;
    let response = app.get(&paid_cal_url).await;
    response
        .assert_ok()
        .assert_header("content-type", "text/calendar; charset=utf-8");

    let disposition = response.header("content-disposition").expect("content-disposition");
    assert!(disposition.starts_with("attachment; filename=\""));
    assert!(disposition.ends_with(".ics\""));

    let body = response.text();
    assert!(body.contains("BEGIN:VCALENDAR\r\n"));
    assert!(body.contains("BEGIN:VEVENT\r\n"));
    assert!(body.contains("DTSTART:20270310T110000Z\r\n"));
    assert!(body.contains("DTEND:20270310T130000Z\r\n"));
    assert!(body.contains("SUMMARY:Open Source Night\\, KL\r\n"));
    assert!(body.contains("LOCATION:APW Bangsar\\, Kuala Lumpur\r\n"));
    assert!(body.contains(&paid_order.reference));
    assert!(body.contains("END:VEVENT\r\nEND:VCALENDAR\r\n"));

    // Event organizer can download without a URL signature.
    app.get(format!("/orders/{}/calendar.ics", paid_order.reference))
        .acting_as(&organizer)
        .await
        .assert_ok()
        .assert_header("content-type", "text/calendar; charset=utf-8");

    // Signed order pass page exposes calendarUrl for paid orders and null for pending orders.
    let paid_show_url = url::signed_route(orders::show, &paid_order)?;
    let paid_page = app.get(&paid_show_url).await.assert_ok().assert_inertia();
    paid_page.component("Orders/Show");
    assert!(
        paid_page
            .prop("calendarUrl")
            .and_then(|v| v.as_str())
            .is_some_and(|u| u.contains("/calendar.ics") && u.contains("signature="))
    );

    let pending_show_url = url::signed_route(orders::show, &pending_order)?;
    let pending_page = app.get(&pending_show_url).await.assert_ok().assert_inertia();
    pending_page.component("Orders/Show");
    assert_eq!(pending_page.prop("calendarUrl"), Some(&serde_json::Value::Null));

    Ok(())
}

#[laravel::test]
async fn ticket_recovery_emails_only_paid_orders_and_prevents_email_enumeration(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();

    app.get("/tickets/recover")
        .await
        .assert_inertia()
        .component("Orders/Recover");

    let event_a = laravel::model::create!(Event::factory() {
        title: "Jazz by the Lake".to_owned(),
        venue: "Lake Gardens".to_owned(),
        city: "Kuala Lumpur".to_owned(),
    })
    .await?;
    let tier_a = TicketTier::factory().for_(TicketTier::event, &event_a).create().await?;

    let event_b = laravel::model::create!(Event::factory() {
        title: "Rust Workshop".to_owned(),
        venue: "KL Sentral".to_owned(),
        city: "Kuala Lumpur".to_owned(),
    })
    .await?;
    let tier_b = TicketTier::factory().for_(TicketTier::event, &event_b).create().await?;

    let paid_one = laravel::model::create!(Order::factory() {
        event: &event_a,
        ticket_tier: &tier_a,
        buyer_email: "alice@example.my".to_owned(),
        status: OrderStatus::Paid,
        paid_at: Some(laravel::now().minus(1.hours()).timestamp()),
    })
    .await?;

    let paid_two = laravel::model::create!(Order::factory() {
        event: &event_b,
        ticket_tier: &tier_b,
        buyer_email: "alice@example.my".to_owned(),
        status: OrderStatus::Paid,
        paid_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let pending = laravel::model::create!(Order::factory() {
        event: &event_a,
        ticket_tier: &tier_a,
        buyer_email: "alice@example.my".to_owned(),
        status: OrderStatus::Pending,
    })
    .await?;

    let expired = laravel::model::create!(Order::factory() {
        event: &event_a,
        ticket_tier: &tier_a,
        buyer_email: "alice@example.my".to_owned(),
        status: OrderStatus::Expired,
    })
    .await?;

    let cancelled = laravel::model::create!(Order::factory() {
        event: &event_a,
        ticket_tier: &tier_a,
        buyer_email: "alice@example.my".to_owned(),
        status: OrderStatus::Cancelled,
    })
    .await?;

    let other_buyer_paid = laravel::model::create!(Order::factory() {
        event: &event_a,
        ticket_tier: &tier_a,
        buyer_email: "bob@example.my".to_owned(),
        status: OrderStatus::Paid,
        paid_at: Some(laravel::now().timestamp()),
    })
    .await?;

    app.post("/tickets/recover")
        .form([("email", "  ALICE@Example.MY  ")])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Orders/Recover")
        .flash("toast", ticket_recoveries::RECOVERY_TOAST);

    mail.assert_sent_times::<TicketRecovery>(1);
    mail.assert_sent_to::<TicketRecovery>("alice@example.my");

    let sent = mail.sent::<TicketRecovery>().into_iter().next().expect("recovery mail");
    assert_eq!(sent.mailable().orders.len(), 2);

    let refs: Vec<&str> = sent
        .mailable()
        .orders
        .iter()
        .map(|item| item.order_reference.as_str())
        .collect();
    assert_eq!(refs, vec![paid_two.reference.as_str(), paid_one.reference.as_str()]);

    let html = sent.html().expect("html body");
    assert!(html.contains(&paid_one.reference));
    assert!(html.contains(&paid_two.reference));
    assert!(html.contains(&event_a.title));
    assert!(html.contains(&event_b.title));
    assert!(!html.contains(&pending.reference));
    assert!(!html.contains(&expired.reference));
    assert!(!html.contains(&cancelled.reference));
    assert!(!html.contains(&other_buyer_paid.reference));

    // Each signed URL inside the recovery email actually opens the attendee pass page.
    for item in &sent.mailable().orders {
        app.get(&item.pass_url).await.assert_inertia().component("Orders/Show");
    }

    // Unknown email returns the exact same neutral redirect + toast and sends zero additional emails.
    app.post("/tickets/recover")
        .form([("email", "unknown@example.my")])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Orders/Recover")
        .flash("toast", ticket_recoveries::RECOVERY_TOAST);

    mail.assert_sent_times::<TicketRecovery>(1);

    // Invalid email fails validation cleanly without sending mail.
    app.post("/tickets/recover")
        .from("/tickets/recover")
        .form([("email", "not-an-email")])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    mail.assert_sent_times::<TicketRecovery>(1);

    Ok(())
}

#[laravel::test]
async fn ticket_recovery_is_strictly_rate_limited(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    for _ in 0..3 {
        app.post("/tickets/recover")
            .form([("email", "nobody@example.my")])
            .await
            .assert_redirect_to(route!(ticket_recoveries::create)?);
    }

    app.post("/tickets/recover")
        .form([("email", "nobody@example.my")])
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS)
        .assert_header("x-ratelimit-remaining", "0")
        .assert_error::<TooManyAttempts>();

    mail.assert_nothing_sent();

    Ok(())
}
