use app::actions::orders::{self, Confirmation};
use app::http::handlers::orders as order_handlers;
use app::jobs::NotifyWaitlistJob;
use app::models::{Event, Order, OrderStatus, PromoCode, TicketTier, User, WaitlistEntry};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::{mail, queue, url, workflow};

#[laravel::test]
async fn tier_sales_windows_enforce_boundaries_and_shift_on_duplication(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = User::factory().create().await?;
    let start = laravel::now().plus(2.hours()).timestamp();
    let end = laravel::now().plus(4.hours()).timestamp();

    let event = Event::factory().owned_by(&owner).with_max_capacity(20).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .sales_window(Some(start), Some(end))
        .create()
        .await?;

    // 1. Before sales start: status is scheduled, API & web reject reservations.
    let api_before = app.get(format!("/api/events/{}", event.slug)).await;
    api_before.assert_ok();
    let before_json = api_before.json();
    assert_eq!(before_json["tiers"][0]["sales_status"], "scheduled");

    let before_page = app
        .get(format!("/events/{}", event.slug))
        .await
        .assert_ok()
        .assert_inertia();
    before_page.component("Events/Show");
    let before_tiers = before_page
        .prop("tiers")
        .and_then(|v| v.as_array())
        .expect("tiers prop");
    assert_eq!(before_tiers[0]["sales_status"], json!("scheduled"));

    let reserve_before = app
        .post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Early Buyer",
            "buyer_email": "early@example.my",
            "quantity": 1,
        }))
        .await;
    reserve_before.assert_unprocessable();
    assert_eq!(reserve_before.json()["error"], "sales_not_started");

    app.post(format!("/events/{}/orders", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Early Web Buyer",
            "buyer_email": "early-web@example.my",
            "quantity": 1,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["ticket_tier_id"]);

    // 2. Inside sales window: status is on_sale and reservations succeed.
    app.travel(3.hours());

    let api_open = app.get(format!("/api/events/{}", event.slug)).await;
    api_open.assert_ok();
    assert_eq!(api_open.json()["tiers"][0]["sales_status"], "on_sale");

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "On Time Buyer",
            "buyer_email": "ontime@example.my",
            "quantity": 2,
        }))
        .await
        .assert_created();

    // 3. Past sales end: status is ended, API & web reject reservations.
    app.travel(2.hours());

    let api_after = app.get(format!("/api/events/{}", event.slug)).await;
    api_after.assert_ok();
    assert_eq!(api_after.json()["tiers"][0]["sales_status"], "ended");

    let reserve_after = app
        .post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Late Buyer",
            "buyer_email": "late@example.my",
            "quantity": 1,
        }))
        .await;
    reserve_after.assert_unprocessable();
    assert_eq!(reserve_after.json()["error"], "sales_ended");

    app.post(format!("/events/{}/orders", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Late Web Buyer",
            "buyer_email": "late-web@example.my",
            "quantity": 1,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["ticket_tier_id"]);

    // 4. Duplicating event preserves max_capacity & shifts sales window by +7 days.
    app.post(format!("/dashboard/events/{}/duplicate", event.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let cloned = Event::query()
        .filter(Event::id.ne(event.id))
        .first()
        .await?
        .expect("duplicated event should exist");
    assert_eq!(cloned.max_capacity, Some(20));

    let cloned_tier = TicketTier::query()
        .filter(TicketTier::event_id.eq(cloned.id))
        .first()
        .await?
        .expect("duplicated tier should exist");
    assert_eq!(
        cloned_tier.sales_start_at.expect("shifted start").as_second(),
        start.as_second() + 7 * 86_400
    );
    assert_eq!(
        cloned_tier.sales_end_at.expect("shifted end").as_second(),
        end.as_second() + 7 * 86_400
    );

    Ok(())
}

#[laravel::test]
async fn hidden_access_tiers_fail_closed_unlock_cleanly_and_never_leak_codes(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        published: true,
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;

    let public_tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "General".to_owned(),
        price_sen: 4000_i64,
        capacity: 10_i32,
        remaining: 10_i32,
        sort_order: 0_i32,
    })
    .await?;

    let hidden_free = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .with_capacity(5)
        .hidden("SPEAKER-PASS")
        .create()
        .await?;

    let hidden_paid = create!(TicketTier::factory().for_(TicketTier::event, &event).hidden("VIP-SECRET") {
        name: "Hidden VIP".to_owned(),
        price_sen: 10000_i64,
        capacity: 5_i32,
        remaining: 5_i32,
        sort_order: 2_i32,
    })
    .await?;

    PromoCode::factory()
        .for_(PromoCode::event, &event)
        .for_tier(&hidden_paid)
        .with_code("VIP25")
        .percentage(25)
        .create()
        .await?;

    // 1. Hidden tiers and access codes are never leaked on /, /events/{slug}, or /api/events/{slug}.
    let home_text = app.get("/").await.assert_ok().text();
    assert!(!home_text.contains("SPEAKER-PASS"));
    assert!(!home_text.contains("VIP-SECRET"));
    assert!(!home_text.contains("Hidden VIP"));

    let event_page = app.get(format!("/events/{}", event.slug)).await;
    event_page.assert_ok();
    let event_text = event_page.text();
    assert!(!event_text.contains("SPEAKER-PASS"));
    assert!(!event_text.contains("VIP-SECRET"));
    assert!(!event_text.contains("Hidden VIP"));
    let inertia_page = event_page.assert_inertia();
    inertia_page.component("Events/Show");
    let cap_info = inertia_page.prop("capacityInfo").expect("capacityInfo prop");
    assert_eq!(cap_info["hasHiddenTiers"], json!(true));

    let api_res = app.get(format!("/api/events/{}", event.slug)).await;
    api_res.assert_ok();
    let api_text = api_res.text();
    assert!(!api_text.contains("SPEAKER-PASS"));
    assert!(!api_text.contains("VIP-SECRET"));
    assert!(!api_text.contains("Hidden VIP"));
    let api_json = api_res.json();
    assert_eq!(api_json["tiers"].as_array().expect("tiers array").len(), 1);
    assert_eq!(api_json["tiers"][0]["id"], public_tier.id);

    // 2. Direct reservation without valid code fails closed.
    let api_forbidden = app
        .post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": hidden_free.id,
            "buyer_name": "Sneaky Guest",
            "buyer_email": "sneaky@example.my",
            "quantity": 1,
        }))
        .await;
    api_forbidden.assert_forbidden();
    assert_eq!(api_forbidden.json()["error"], "access_code_required");

    app.post(format!("/events/{}/orders", event.slug))
        .json(json!({
            "ticket_tier_id": hidden_free.id,
            "buyer_name": "Sneaky Web",
            "buyer_email": "sneaky-web@example.my",
            "quantity": 1,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["access_code"]);

    // 3. Promo preview & waitlist fail closed on hidden tier.
    let preview_hidden = app
        .post(format!("/events/{}/promo-codes/preview", event.slug))
        .json(json!({
            "code": "OTHER",
            "ticket_tier_id": hidden_paid.id,
            "quantity": 1,
        }))
        .await;
    preview_hidden.assert_ok();
    assert_eq!(preview_hidden.json()["valid"], false);
    assert_eq!(
        preview_hidden.json()["message"],
        "Selected ticket tier was not found for this event."
    );

    app.post(format!("/events/{}/waitlist", event.slug))
        .json(json!({
            "name": "Waitlist Probe",
            "email": "probe@example.my",
            "ticket_tier_id": hidden_free.id,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["ticket_tier_id"]);

    // 4. Wrong unlock code returns unlocked: false with empty list.
    let bad_unlock = app
        .post(format!("/events/{}/tier-unlocks", event.slug))
        .json(json!({ "code": "NOPE" }))
        .await;
    bad_unlock.assert_ok();
    assert_eq!(bad_unlock.json()["unlocked"], false);
    assert_eq!(bad_unlock.json()["tiers"].as_array().expect("tiers").len(), 0);

    // 5. Valid tier access code unlocks hidden free tier (case-insensitive) without leaking access_code.
    let unlock_free = app
        .post(format!("/events/{}/tier-unlocks", event.slug))
        .json(json!({ "code": "speaker-pass" }))
        .await;
    unlock_free.assert_ok();
    let unlock_free_text = unlock_free.text();
    assert!(!unlock_free_text.contains("access_code"));
    let unlock_free_json = unlock_free.json();
    assert_eq!(unlock_free_json["unlocked"], true);
    assert_eq!(unlock_free_json["tiers"][0]["id"], hidden_free.id);

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": hidden_free.id,
            "buyer_name": "Keynote Speaker",
            "buyer_email": "speaker@example.my",
            "quantity": 1,
            "access_code": "speaker-pass",
        }))
        .await
        .assert_created();

    // 6. Tier-scoped promo code unlocks hidden paid tier and reserves directly with promo_code.
    let unlock_promo = app
        .post(format!("/api/events/{}/tier-unlocks", event.slug))
        .json(json!({ "code": "vip25" }))
        .await;
    unlock_promo.assert_ok();
    let unlock_promo_text = unlock_promo.text();
    assert!(!unlock_promo_text.contains("VIP-SECRET"));
    let unlock_promo_json = unlock_promo.json();
    assert_eq!(unlock_promo_json["unlocked"], true);
    assert_eq!(unlock_promo_json["promo_code"], "VIP25");
    assert_eq!(unlock_promo_json["tiers"][0]["id"], hidden_paid.id);

    let promo_reserve = app
        .post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": hidden_paid.id,
            "buyer_name": "VIP Guest",
            "buyer_email": "vip@example.my",
            "quantity": 1,
            "promo_code": "VIP25",
        }))
        .await;
    promo_reserve.assert_created();
    assert_eq!(promo_reserve.json()["discount_sen"], 2500);
    assert_eq!(promo_reserve.json()["total_sen"], 7500);

    // 7. Buyer's signed Orders/Show page must never serialize tier access_code.
    let vip_order = Order::first_where(Order::buyer_email.eq("vip@example.my"))
        .await?
        .expect("vip order created");
    let signed_order_url = url::signed_route(order_handlers::show, &vip_order)?;
    let order_text = app.get(&signed_order_url).await.assert_ok().text();
    assert!(!order_text.contains("VIP-SECRET"));
    assert!(!order_text.contains("SPEAKER-PASS"));

    Ok(())
}

#[laravel::test]
async fn shared_event_capacity_enforces_cap_across_tiers_comps_reclaims_and_waitlist(
    app: Application,
) -> laravel::Result<()> {
    let queue = queue::fake();
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner).with_max_capacity(3) {
        published: true,
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;

    let tier_a = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "Tier A".to_owned(),
        capacity: 5_i32,
        remaining: 5_i32,
        sort_order: 0_i32,
    })
    .await?;
    let tier_b = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "Tier B".to_owned(),
        capacity: 5_i32,
        remaining: 5_i32,
        sort_order: 1_i32,
    })
    .await?;

    // 1. Reserve 2 from Tier A; shared_remaining drops to 1 across BOTH tiers.
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier_a.id,
            "buyer_name": "Buyer A",
            "buyer_email": "buyera@example.my",
            "quantity": 2,
        }))
        .await
        .assert_created();

    let api_after_two = app.get(format!("/api/events/{}", event.slug)).await;
    api_after_two.assert_ok();
    let after_two_json = api_after_two.json();
    assert_eq!(after_two_json["event"]["shared_remaining"], 1);
    assert_eq!(after_two_json["tiers"][0]["remaining"], 1);
    assert_eq!(after_two_json["tiers"][1]["remaining"], 1);

    // 2. Trying to reserve 2 from Tier B exceeds shared cap (2 + 2 > 3) -> 409 Conflict.
    let overflow = app
        .post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier_b.id,
            "buyer_name": "Buyer Overflow",
            "buyer_email": "overflow@example.my",
            "quantity": 2,
        }))
        .await;
    overflow.assert_status(StatusCode::CONFLICT);
    assert_eq!(overflow.json()["error"], "sold_out");

    // 3. Reserve final 1 seat from Tier B -> shared cap reached (0 remaining everywhere).
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier_b.id,
            "buyer_name": "Buyer B",
            "buyer_email": "buyerb@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let api_full = app.get(format!("/api/events/{}", event.slug)).await;
    api_full.assert_ok();
    let full_json = api_full.json();
    assert_eq!(full_json["event"]["shared_remaining"], 0);
    assert_eq!(full_json["tiers"][0]["sales_status"], "sold_out");
    assert_eq!(full_json["tiers"][1]["sales_status"], "sold_out");

    // 4. Comp orders are also blocked by shared venue cap.
    app.post(format!("/dashboard/events/{}/comp-orders", event.slug))
        .acting_as(&owner)
        .json(json!({
            "ticket_tier_id": tier_a.id,
            "attendee_name": "Comp Blocked",
            "attendee_email": "comp@example.my",
            "quantity": 1,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["quantity"]);

    // 5. Organizer cannot lower max_capacity below allocated (3).
    app.put(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .json(json!({
            "title": event.title,
            "description": event.description,
            "venue": event.venue,
            "city": event.city,
            "organizer_name": event.organizer_name,
            "starts_at": "2027-06-01T19:00",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": false,
            "payment_provider": "manual_qr",
            "max_capacity": 2,
            "published": true,
            "tiers": [
                {
                    "id": tier_a.id,
                    "name": tier_a.name,
                    "price_sen": 3500,
                    "capacity": 5,
                    "max_per_order": 5
                },
                {
                    "id": tier_b.id,
                    "name": tier_b.name,
                    "price_sen": 3500,
                    "capacity": 5,
                    "max_per_order": 5
                }
            ]
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["max_capacity"]);

    // 6. Late-payment reclaim on an expired order returns Confirmation::SoldOut at shared cap.
    let expired_order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier_a,
        buyer_name: "Late Payer".to_owned(),
        buyer_email: "latepayer@example.my",
        quantity: 1,
        status: OrderStatus::Expired,
    })
    .await?;
    let confirmation = orders::confirm_paid(expired_order.id, "manual_qr".to_owned(), "LATE-REF".to_owned()).await?;
    assert_eq!(confirmation, Confirmation::SoldOut);

    // 7. Waitlist accepts signups while shared cap is full even though raw tier remaining > 0.
    app.post(format!("/events/{}/waitlist", event.slug))
        .json(json!({
            "name": "Waiting Guest",
            "email": "waiting@example.my",
        }))
        .await
        .assert_redirect();
    assert_eq!(
        WaitlistEntry::query()
            .filter(WaitlistEntry::event_id.eq(event.id))
            .count()
            .await?,
        1
    );

    // 8. Raising max_capacity from 3 to 5 reopens capacity and dispatches NotifyWaitlistJob.
    app.put(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .json(json!({
            "title": event.title,
            "description": event.description,
            "venue": event.venue,
            "city": event.city,
            "organizer_name": event.organizer_name,
            "starts_at": "2027-06-01T19:00",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": false,
            "payment_provider": "manual_qr",
            "max_capacity": 5,
            "published": true,
            "tiers": [
                {
                    "id": tier_a.id,
                    "name": tier_a.name,
                    "price_sen": 3500,
                    "capacity": 5,
                    "max_per_order": 5
                },
                {
                    "id": tier_b.id,
                    "name": tier_b.name,
                    "price_sen": 3500,
                    "capacity": 5,
                    "max_per_order": 5
                }
            ]
        }))
        .await
        .assert_redirect();

    queue.assert_pushed_where::<NotifyWaitlistJob>(|job| job.event_id == event.id);

    Ok(())
}

#[laravel::test]
async fn organizer_tier_validation_rejects_bad_windows_and_missing_access_codes(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    // 1. Reject sales_end_at <= sales_start_at.
    app.post("/events")
        .acting_as(&owner)
        .json(json!({
            "title": "Bad Window Event",
            "description": "Testing window validation",
            "venue": "Hall A",
            "city": "Kuala Lumpur",
            "organizer_name": "Organizer",
            "starts_at": "2027-07-10T19:00",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": false,
            "payment_provider": "manual_qr",
            "tiers": [
                {
                    "name": "Early",
                    "price_sen": 3000,
                    "capacity": 20,
                    "max_per_order": 4,
                    "sales_start_at": "2027-07-05T12:00",
                    "sales_end_at": "2027-07-05T12:00"
                }
            ]
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["tiers.0.sales_end_at"]);

    // 2. Reject hidden tier without access_code.
    app.post("/events")
        .acting_as(&owner)
        .json(json!({
            "title": "Missing Code Event",
            "description": "Testing hidden code validation",
            "venue": "Hall A",
            "city": "Kuala Lumpur",
            "organizer_name": "Organizer",
            "starts_at": "2027-07-10T19:00",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": false,
            "payment_provider": "manual_qr",
            "tiers": [
                {
                    "name": "Secret",
                    "price_sen": 5000,
                    "capacity": 10,
                    "max_per_order": 2,
                    "is_hidden": true,
                    "access_code": "   "
                }
            ]
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["tiers.0.access_code"]);

    // 3. Reject hidden tier with invalid characters in access_code.
    app.post("/events")
        .acting_as(&owner)
        .json(json!({
            "title": "Invalid Code Event",
            "description": "Testing hidden code chars",
            "venue": "Hall A",
            "city": "Kuala Lumpur",
            "organizer_name": "Organizer",
            "starts_at": "2027-07-10T19:00",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": false,
            "payment_provider": "manual_qr",
            "tiers": [
                {
                    "name": "Secret",
                    "price_sen": 5000,
                    "capacity": 10,
                    "max_per_order": 2,
                    "is_hidden": true,
                    "access_code": "BAD CODE!"
                }
            ]
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["tiers.0.access_code"]);

    // 4. Valid event creation persists max_capacity, sales windows, and normalized access_code.
    app.post("/events")
        .acting_as(&owner)
        .json(json!({
            "title": "Configured Summit",
            "description": "Full tier config test",
            "venue": "KLCC",
            "city": "Kuala Lumpur",
            "organizer_name": "Organizer",
            "starts_at": "2027-07-10T19:00",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": false,
            "payment_provider": "manual_qr",
            "max_capacity": 25,
            "tiers": [
                {
                    "name": "Speaker VIP",
                    "price_sen": 0,
                    "capacity": 10,
                    "max_per_order": 2,
                    "sales_start_at": "2027-07-01T09:00",
                    "sales_end_at": "2027-07-09T23:59",
                    "is_hidden": true,
                    "access_code": "vip-pass"
                }
            ]
        }))
        .await
        .assert_redirect();

    let created = Event::first_where(Event::title.eq("Configured Summit"))
        .await?
        .expect("event created");
    assert_eq!(created.max_capacity, Some(25));

    let edit_page = app
        .get(format!("/dashboard/events/{}/edit", created.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    edit_page.component("Events/Edit");
    let edit_tiers = edit_page
        .prop("tiers")
        .and_then(|v| v.as_array())
        .expect("edit tiers prop");
    assert_eq!(edit_tiers[0]["is_hidden"], json!(true));
    assert_eq!(edit_tiers[0]["access_code"], json!("VIP-PASS"));

    Ok(())
}
