use app::http::handlers::check_ins;
use app::models::{Event, Order, OrderStatus, Ticket, TicketTier, User};
use app::services::ticket_signer;
use laravel::testing::prelude::*;
use laravel::{url, workflow};

const ORGANIZER_SECRET: &str = "toyyib-organizer-webhook-secret-for-tests";

#[laravel::test]
async fn organizers_can_publish_an_event_with_two_tiers(app: Application) -> laravel::Result<()> {
    let organizer = User::factory().create().await?;

    app.post("/events")
        .acting_as(&organizer)
        .form([
            ("title", "KL Night Run 5K"),
            ("description", "Fun night run around KLCC park."),
            ("venue", "KLCC Park"),
            ("city", "Kuala Lumpur"),
            ("organizer_name", "KL Runners"),
            ("starts_at", "2027-01-15T19:00"),
            ("ends_at", "2027-01-15T22:00"),
            ("timezone", "Asia/Kuala_Lumpur"),
            ("currency", "MYR"),
            ("is_free", "false"),
            ("payment_provider", "manual_qr"),
            ("tiers[0][name]", "Early Bird"),
            ("tiers[0][price_sen]", "3000"),
            ("tiers[0][capacity]", "50"),
            ("tiers[0][max_per_order]", "4"),
            ("tiers[1][name]", "VIP Kit"),
            ("tiers[1][price_sen]", "8000"),
            ("tiers[1][capacity]", "10"),
            ("tiers[1][max_per_order]", "2"),
        ])
        .await
        .assert_redirect();

    app.assert_database_has(
        "events",
        json!({
            "user_id": organizer.id,
            "title": "KL Night Run 5K",
            "city": "Kuala Lumpur",
            "timezone": "Asia/Kuala_Lumpur",
            "payment_provider": "manual_qr",
        }),
    )
    .await;

    let event = Event::first_where(Event::title.eq("KL Night Run 5K"))
        .await?
        .expect("event created");
    assert!(event.ends_at.is_some());

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .order_by(TicketTier::sort_order.asc())
        .get()
        .await?;

    assert_eq!(tiers.len(), 2);
    assert_eq!(tiers[0].name, "Early Bird");
    assert_eq!(tiers[0].max_per_order, 4);
    assert_eq!(tiers[1].name, "VIP Kit");
    assert_eq!(tiers[1].max_per_order, 2);

    Ok(())
}

#[laravel::test]
async fn atomic_reservation_prevents_overselling(app: Application) -> laravel::Result<()> {
    let workflows = workflow::fake();
    let event = Event::factory().create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(3)
        .create()
        .await?;

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Aiman",
            "buyer_email": "aiman@example.my",
            "quantity": 2,
        }))
        .await
        .assert_created();

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Mei Ling",
            "buyer_email": "meiling@example.my",
            "quantity": 2,
        }))
        .await
        .assert_status(StatusCode::CONFLICT)
        .assert_json(json!({ "error": "sold_out" }));

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Mei Ling",
            "buyer_email": "meiling@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let refreshed = TicketTier::find_or_fail(tier.id).await?;
    assert_eq!(refreshed.remaining, 0);
    workflows.assert_started_times::<app::workflows::HoldReservation>(2);

    Ok(())
}

#[laravel::test]
async fn free_tickets_confirm_and_issue_signed_qr_immediately(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let event = Event::factory().create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .with_capacity(10)
        .create()
        .await?;

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Farah",
            "buyer_email": "farah@example.my",
            "quantity": 2,
        }))
        .await
        .assert_created()
        .assert_json(json!({ "status": "paid", "total_sen": 0 }));

    let tickets = Ticket::query().filter(Ticket::event_id.eq(event.id)).get().await?;
    assert_eq!(tickets.len(), 2);

    for ticket in &tickets {
        let verified = ticket_signer::verify(&ticket.qr_payload).expect("HMAC signature on issued QR pass must verify");
        assert_eq!(verified.code, ticket.code);
        assert_eq!(verified.event_id, event.id);
    }

    Ok(())
}

#[laravel::test]
async fn idempotent_payment_webhook_mints_tickets_strictly_once(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let organizer = laravel::model::create!(User::factory() {
        payment_gateway_secret: Some(ORGANIZER_SECRET.to_owned()),
    })
    .await?;
    let event = laravel::model::create!(Event::factory().owned_by(&organizer) {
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
        .expect("order exists");

    let webhook_body = json!({
        "idempotency_key": "toyyib-bill-998877",
        "order_reference": order.reference,
        "status": "paid",
        "provider_ref": "TP-998877",
        "amount_sen": order.total_sen,
    });

    app.post("/api/webhooks/toyyibpay")
        .header("x-webhook-secret", ORGANIZER_SECRET)
        .json(webhook_body.clone())
        .await
        .assert_ok()
        .assert_json(json!({ "outcome": "processed" }));

    app.post("/api/webhooks/toyyibpay")
        .header("x-webhook-secret", ORGANIZER_SECRET)
        .json(webhook_body)
        .await
        .assert_ok()
        .assert_json(json!({ "outcome": "duplicate" }));

    let refreshed_order = Order::find_or_fail(order.id).await?;
    assert_eq!(refreshed_order.status, OrderStatus::Paid);

    let issued_count = Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?;
    assert_eq!(issued_count, 2);

    Ok(())
}

#[laravel::test]
async fn door_scanner_requires_signed_url_and_blocks_duplicates_and_forgeries(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let event = Event::factory().create().await?;
    let other_event = Event::factory().create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .with_capacity(5)
        .create()
        .await?;

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Siti",
            "buyer_email": "siti@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let ticket = Ticket::first_where(Ticket::event_id.eq(event.id))
        .await?
        .expect("ticket issued");

    // Unsigned check-in request from a stranger is blocked with 403.
    app.post(format!("/api/events/{}/check-in", event.slug))
        .json(json!({ "payload": ticket.qr_payload }))
        .await
        .assert_forbidden();

    let signed_event_check_in = url::temporary_signed_route(check_ins::store, 24.hours(), &event)?;
    let signed_other_check_in = url::temporary_signed_route(check_ins::store, 24.hours(), &other_event)?;

    // 1. Forged / tampered HMAC signature is rejected immediately.
    let tampered = format!("{}deadbeef", &ticket.qr_payload[..ticket.qr_payload.len() - 8]);
    app.post(&signed_event_check_in)
        .json(json!({ "payload": tampered }))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .assert_json(json!({ "outcome": "invalid_signature" }));

    // 2. Valid ticket scanned at the wrong event is rejected.
    app.post(&signed_other_check_in)
        .json(json!({ "payload": ticket.qr_payload }))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .assert_json(json!({ "outcome": "wrong_event" }));

    // 3. First valid scan admits the attendee.
    app.post(&signed_event_check_in)
        .json(json!({ "payload": ticket.qr_payload }))
        .await
        .assert_ok()
        .assert_json(json!({ "outcome": "admitted", "code": ticket.code }));

    // 4. Screenshot / duplicate scan is blocked with 409 Conflict.
    app.post(&signed_event_check_in)
        .json(json!({ "payload": ticket.qr_payload }))
        .await
        .assert_status(StatusCode::CONFLICT)
        .assert_json(json!({ "outcome": "already_checked_in", "code": ticket.code }));

    Ok(())
}
