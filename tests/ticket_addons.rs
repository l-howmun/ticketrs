use app::http::handlers::stripe_checkouts;
use app::models::{Event, EventAddon, Order, OrderAddon, OrderStatus, PromoCode, PromoDiscountType, TicketTier, User};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{mail, url, workflow};

#[laravel::test]
async fn organizer_crud_validates_free_events_capacity_guards_auth_and_preserves_history(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;

    let free_event = create!(Event::factory().owned_by(&owner) {
        is_free: true,
        payment_provider: "free".to_owned(),
    })
    .await?;
    let paid_event = create!(Event::factory().owned_by(&owner) {
        is_free: false,
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    let other_event = create!(Event::factory().owned_by(&owner) {
        is_free: false,
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &paid_event) {
        price_sen: 3000_i64,
        capacity: 20_i32,
        remaining: 20_i32,
    })
    .await?;

    // Free event blocks paid add-on.
    app.post(format!("/dashboard/events/{}/addons", free_event.slug))
        .acting_as(&owner)
        .json(json!({
            "name": "Hoodie",
            "price_sen": 5000,
        }))
        .await
        .assert_invalid(&["price_sen"]);

    // Non-owner blocked with 403.
    app.post(format!("/dashboard/events/{}/addons", paid_event.slug))
        .acting_as(&stranger)
        .json(json!({
            "name": "Evil Merch",
            "price_sen": 1000,
        }))
        .await
        .assert_forbidden();

    // Owner creates finite add-on on paid_event.
    app.post(format!("/dashboard/events/{}/addons", paid_event.slug))
        .acting_as(&owner)
        .json(json!({
            "name": "Event T-Shirt",
            "description": "Cotton unisex tee",
            "price_sen": 2500,
            "capacity": 5,
            "max_per_order": 3,
            "is_active": true,
        }))
        .await
        .assert_redirect();

    let addon = EventAddon::first_where(EventAddon::event_id.eq(paid_event.id))
        .await?
        .expect("addon created");
    assert_eq!(addon.capacity, Some(5));
    assert_eq!(addon.remaining, Some(5));

    // Cross-event update/delete rejected 404.
    app.put(format!("/dashboard/events/{}/addons/{}", other_event.slug, addon.id))
        .acting_as(&owner)
        .json(json!({
            "name": "Hijack",
            "price_sen": 100,
        }))
        .await
        .assert_not_found();

    // Reserve 2 shirts so allocated = 2.
    app.post(format!("/api/events/{}/reserve", paid_event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Ali Buyer",
            "buyer_email": "ali@example.my",
            "quantity": 1,
            "addons": { addon.id.to_string(): 2 },
        }))
        .await
        .assert_created();

    // Reducing capacity below 2 allocated fails 422.
    app.put(format!("/dashboard/events/{}/addons/{}", paid_event.slug, addon.id))
        .acting_as(&owner)
        .json(json!({
            "name": "Event T-Shirt",
            "price_sen": 2500,
            "capacity": 1,
            "max_per_order": 3,
            "is_active": true,
        }))
        .await
        .assert_invalid(&["capacity"]);

    // Increasing capacity to 8 updates remaining to 6 (8 - 2).
    app.put(format!("/dashboard/events/{}/addons/{}", paid_event.slug, addon.id))
        .acting_as(&owner)
        .json(json!({
            "name": "Event T-Shirt v2",
            "price_sen": 2800,
            "capacity": 8,
            "max_per_order": 3,
            "is_active": true,
        }))
        .await
        .assert_redirect();
    let updated = EventAddon::find_or_fail(addon.id).await?;
    assert_eq!(updated.capacity, Some(8));
    assert_eq!(updated.remaining, Some(6));

    // Deleting add-on preserves historical order_addons snapshot.
    app.delete(format!("/dashboard/events/{}/addons/{}", paid_event.slug, addon.id))
        .acting_as(&owner)
        .await
        .assert_redirect();
    let snap = OrderAddon::query()
        .first()
        .await?
        .expect("historical order_addon survives");
    assert!(snap.event_addon_id.is_none());
    assert_eq!(snap.addon_name, "Event T-Shirt");
    assert_eq!(snap.total_sen, 5000);

    Ok(())
}

#[laravel::test]
async fn checkout_pricing_promo_scope_atomic_stock_cancel_and_void_restore_addons(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        is_free: false,
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        price_sen: 10000_i64,
        capacity: 10_i32,
        remaining: 10_i32,
    })
    .await?;
    create!(PromoCode {
        event_id: event.id,
        ticket_tier_id: None::<i64>,
        code: "HALF".to_owned(),
        discount_type: PromoDiscountType::Percentage,
        discount_value: 50_i64,
        max_redemptions: None::<i32>,
        redeemed_count: 0_i32,
        expires_at: None,
        is_active: true,
    })
    .await?;
    let limited = create!(EventAddon::factory().for_(EventAddon::event, &event).with_stock(2) {
        name: "=Parking Pass".to_owned(), // intentionally starts with '=' to test CSV formula neutralization
        price_sen: 2000_i64,
        max_per_order: 5_i32,
    })
    .await?;
    let unlimited = create!(EventAddon::factory().for_(EventAddon::event, &event) {
        name: "Lunch Box".to_owned(),
        price_sen: 1500_i64,
        max_per_order: 5_i32,
    })
    .await?;

    // Overselling limited add-on (request 3 when stock is 2) returns 409 without leaking tier stock.
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Too Many",
            "buyer_email": "too@example.my",
            "quantity": 2,
            "addons": { limited.id.to_string(): 3 },
        }))
        .await
        .assert_status(409);
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 10);
    assert_eq!(EventAddon::find_or_fail(limited.id).await?.remaining, Some(2));

    // Valid reserve: 1 ticket RM100 with 50% promo = RM50, + 2 limited (RM40) + 1 unlimited (RM15) = RM105.
    let res = app
        .post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Maya Buyer",
            "buyer_email": "maya@example.my",
            "quantity": 1,
            "promo_code": "HALF",
            "addons": {
                limited.id.to_string(): 2,
                unlimited.id.to_string(): 1,
            },
        }))
        .await;
    res.assert_created();
    let body = res.json();
    assert_eq!(body["discount_sen"], json!(5000));
    assert_eq!(body["addons_total_sen"], json!(5500));
    assert_eq!(body["total_sen"], json!(10500));
    assert_eq!(EventAddon::find_or_fail(limited.id).await?.remaining, Some(0));

    let order_ref = body["reference"].as_str().expect("ref").to_owned();
    let order = Order::first_where(Order::reference.eq(&order_ref))
        .await?
        .expect("order");

    // Cancelling releases finite add-on stock back to 2.
    let cancel_url = url::signed_route(app::http::handlers::order_cancellations::store, &order)?;
    app.post(&cancel_url).await.assert_redirect();
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Cancelled);
    assert_eq!(EventAddon::find_or_fail(limited.id).await?.remaining, Some(2));

    // Re-reserve, approve as paid, verify attendees.csv includes neutralized addons col, then void and confirm restore.
    let res2 = app
        .post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Maya Buyer",
            "buyer_email": "maya@example.my",
            "quantity": 1,
            "addons": { limited.id.to_string(): 2 },
        }))
        .await;
    res2.assert_created();
    let order2_ref = res2.json()["reference"].as_str().expect("ref").to_owned();
    app.post(format!("/dashboard/orders/{order2_ref}/approve"))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(EventAddon::find_or_fail(limited.id).await?.remaining, Some(0));

    let csv = app
        .get(format!("/dashboard/events/{}/attendees.csv", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .text();
    let header = csv.lines().next().expect("header");
    assert!(header.contains("checked_in_at,addons"));
    assert!(csv.contains("'=Parking Pass × 2"));

    app.post(format!("/dashboard/orders/{order2_ref}/void"))
        .acting_as(&owner)
        .json(json!({ "void_reason": "Refunded" }))
        .await
        .assert_redirect();
    assert_eq!(EventAddon::find_or_fail(limited.id).await?.remaining, Some(2));

    Ok(())
}

#[laravel::test]
async fn stripe_checkout_with_addons_charges_exact_total_and_duplication_and_series_clone_addons(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = create!(User::factory() {
        stripe_secret_key: Some("sk_test_addon_key_0000000000".to_owned()),
    })
    .await?;
    let event = create!(Event::factory().owned_by(&owner) {
        title: "Merch Conf".to_owned(),
        currency: "MYR".to_owned(),
        payment_provider: "stripe".to_owned(),
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        price_sen: 4000_i64,
        capacity: 10_i32,
        remaining: 10_i32,
    })
    .await?;
    let addon = create!(EventAddon::factory().for_(EventAddon::event, &event).with_stock(5) {
        name: "Tote Bag".to_owned(),
        price_sen: 1200_i64,
        remaining: Some(2_i32), // simulate 3 already sold; clones must reset to 5
    })
    .await?;

    let res = app
        .post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Stripe Buyer",
            "buyer_email": "stripe@example.my",
            "quantity": 1,
            "addons": { addon.id.to_string(): 1 },
        }))
        .await;
    res.assert_created();
    let order = Order::first_where(Order::reference.eq(res.json()["reference"].as_str().expect("ref")))
        .await?
        .expect("order");
    assert_eq!(order.total_sen, 5200);

    let checkout_url = url::signed_route(stripe_checkouts::store, &order)?;
    let http = client::fake().with(
        "api.stripe.com/v1/checkout/sessions",
        json!({
            "id": "cs_test_addons_1",
            "url": "https://checkout.stripe.com/c/pay/cs_test_addons_1"
        }),
    );
    app.post(&checkout_url)
        .header("x-inertia", "true")
        .await
        .assert_status(409);
    http.assert_sent(|req| {
        let data = req.data();
        data["line_items[0][price_data][unit_amount]"] == "5200"
            && data["line_items[0][quantity]"] == "1"
            && data["line_items[0][price_data][product_data][name]"]
                .as_str()
                .is_some_and(|name| name.contains("Add-ons"))
    });

    // Duplicate event clones add-on with fresh remaining = capacity (5).
    app.post(format!("/dashboard/events/{}/duplicate", event.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();
    let dup = Event::query()
        .filter(Event::id.ne(event.id))
        .first()
        .await?
        .expect("duplicate event");
    let dup_addon = EventAddon::first_where(EventAddon::event_id.eq(dup.id))
        .await?
        .expect("duplicated addon");
    assert_eq!(dup_addon.capacity, Some(5));
    assert_eq!(dup_addon.remaining, Some(5));

    // Series generation clones add-on with fresh remaining = capacity (5).
    app.post(format!("/dashboard/events/{}/series", event.slug))
        .acting_as(&owner)
        .json(json!({
            "cadence": "weekly",
            "count": 1,
            "publish": false,
        }))
        .await
        .assert_redirect();
    let series_occ = Event::query()
        .filter(Event::id.ne(event.id) & Event::id.ne(dup.id))
        .first()
        .await?
        .expect("series occurrence");
    let series_addon = EventAddon::first_where(EventAddon::event_id.eq(series_occ.id))
        .await?
        .expect("series addon");
    assert_eq!(series_addon.capacity, Some(5));
    assert_eq!(series_addon.remaining, Some(5));

    Ok(())
}

#[laravel::test]
async fn updating_unlimited_addon_to_finite_capacity_counts_existing_reservations(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        is_free: false,
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        price_sen: 2500_i64,
        capacity: 20_i32,
        remaining: 20_i32,
    })
    .await?;
    let addon = create!(EventAddon::factory().for_(EventAddon::event, &event) {
        name: "Workshop Kit".to_owned(),
        price_sen: 1500_i64,
        capacity: None::<i32>,
        remaining: None::<i32>,
        max_per_order: 5_i32,
    })
    .await?;

    // Reserve 3 kits while the add-on is still unlimited.
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Zara",
            "buyer_email": "zara@example.my",
            "quantity": 1,
            "addons": { addon.id.to_string(): 3 },
        }))
        .await
        .assert_created();

    // Switching to finite capacity below 3 already reserved fails validation.
    app.put(format!("/dashboard/events/{}/addons/{}", event.slug, addon.id))
        .acting_as(&owner)
        .json(json!({
            "name": "Workshop Kit",
            "price_sen": 1500,
            "capacity": 2,
            "max_per_order": 5,
            "is_active": true,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["capacity"]);

    // Switching to finite capacity 5 computes remaining = 2 (5 - 3).
    app.put(format!("/dashboard/events/{}/addons/{}", event.slug, addon.id))
        .acting_as(&owner)
        .json(json!({
            "name": "Workshop Kit",
            "price_sen": 1500,
            "capacity": 5,
            "max_per_order": 5,
            "is_active": true,
        }))
        .await
        .assert_redirect();

    let updated = EventAddon::find_or_fail(addon.id).await?;
    assert_eq!(updated.capacity, Some(5));
    assert_eq!(updated.remaining, Some(2));

    Ok(())
}
