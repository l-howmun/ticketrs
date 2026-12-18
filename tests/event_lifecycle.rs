use app::models::{Event, TicketTier, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::workflow;

#[laravel::test]
async fn organizer_can_create_event_with_real_schedule_timezone_and_three_tiers(
    app: Application,
) -> laravel::Result<()> {
    let organizer = User::factory().create().await?;

    app.post("/events")
        .acting_as(&organizer)
        .from("/events/create")
        .json(json!({
            "title": "Malaysia Rust Summit 2027",
            "description": "Full-day conference on Rust web systems and production deployments.",
            "venue": "KL Convention Centre",
            "city": "Kuala Lumpur",
            "organizer_name": "Rust MY",
            "starts_at": "2027-03-20T09:00",
            "ends_at": "2027-03-20T18:30",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": false,
            "payment_provider": "manual_qr",
            "payment_reference": "DUITNOW-RUSTMY",
            "payment_instructions": "Pay via DuitNow QR.",
            "published": true,
            "tiers": [
                {
                    "name": "Early Bird",
                    "description": "Discounted full-day pass",
                    "price_sen": 5000,
                    "capacity": 100,
                    "max_per_order": 4
                },
                {
                    "name": "Standard",
                    "description": "Regular conference pass",
                    "price_sen": 10000,
                    "capacity": 200,
                    "max_per_order": 5
                },
                {
                    "name": "Sponsor Supporter",
                    "description": "Front row + speaker dinner",
                    "price_sen": 35000,
                    "capacity": 20,
                    "max_per_order": 2
                }
            ]
        }))
        .await
        .assert_redirect();

    let event = Event::first_where(Event::title.eq("Malaysia Rust Summit 2027"))
        .await?
        .expect("event created");

    assert_eq!(event.timezone, "Asia/Kuala_Lumpur");
    assert_eq!(event.starts_at.to_string(), "2027-03-20T01:00:00Z");
    assert_eq!(
        event.ends_at.map(|ts| ts.to_string()).as_deref(),
        Some("2027-03-20T10:30:00Z")
    );
    assert!(event.published);

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .order_by(TicketTier::sort_order.asc())
        .get()
        .await?;

    assert_eq!(tiers.len(), 3);
    assert_eq!(tiers[0].name, "Early Bird");
    assert_eq!(tiers[0].price_sen, 5000);
    assert_eq!(tiers[0].capacity, 100);
    assert_eq!(tiers[0].remaining, 100);
    assert_eq!(tiers[0].max_per_order, 4);

    assert_eq!(tiers[1].name, "Standard");
    assert_eq!(tiers[1].price_sen, 10000);
    assert_eq!(tiers[1].max_per_order, 5);

    assert_eq!(tiers[2].name, "Sponsor Supporter");
    assert_eq!(tiers[2].price_sen, 35000);
    assert_eq!(tiers[2].max_per_order, 2);

    // Reject ends_at <= starts_at.
    app.post("/events")
        .acting_as(&organizer)
        .json(json!({
            "title": "Invalid Schedule Event",
            "description": "End time before start time.",
            "venue": "Venue",
            "city": "Kuala Lumpur",
            "organizer_name": "Rust MY",
            "starts_at": "2027-03-20T18:00",
            "ends_at": "2027-03-20T17:00",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": true,
            "payment_provider": "free",
            "tiers": [
                {
                    "name": "Free Pass",
                    "price_sen": 2500,
                    "capacity": 30
                }
            ]
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["ends_at"]);

    // Free events force every tier's price_sen to 0.
    app.post("/events")
        .acting_as(&organizer)
        .json(json!({
            "title": "Free Community Night",
            "description": "Free meetup with forced zero price.",
            "venue": "Tech Hub",
            "city": "Kuala Lumpur",
            "organizer_name": "Rust MY",
            "starts_at": "2027-04-01T19:00",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": true,
            "payment_provider": "manual_qr",
            "tiers": [
                {
                    "name": "Community Seat",
                    "price_sen": 5000,
                    "capacity": 60
                }
            ]
        }))
        .await
        .assert_redirect();

    let free_event = Event::first_where(Event::title.eq("Free Community Night"))
        .await?
        .expect("free event created");
    assert!(free_event.is_free);
    assert_eq!(free_event.payment_provider, "free");

    let free_tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(free_event.id))
        .get()
        .await?;
    assert_eq!(free_tiers.len(), 1);
    assert_eq!(free_tiers[0].price_sen, 0);
    assert_eq!(free_tiers[0].max_per_order, 5);

    Ok(())
}

#[laravel::test]
async fn organizer_can_edit_event_toggle_draft_manage_tiers_and_enforce_capacity_guard(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let tier_with_sales = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;
    let unused_tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "Unused Tier".to_owned(),
        capacity: 15_i32,
        remaining: 15_i32,
        sort_order: 1_i32,
    })
    .await?;

    // Reserve 4 tickets in tier_with_sales (allocated = 4, remaining = 6).
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier_with_sales.id,
            "buyer_name": "Aisyah",
            "buyer_email": "aisyah@example.my",
            "quantity": 4,
        }))
        .await
        .assert_created();

    // Edit page renders for owner.
    app.get(format!("/dashboard/events/{}/edit", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Events/Edit");

    // 1. Reject reducing capacity below the 4 sold/held seats.
    app.put(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .json(json!({
            "title": event.title,
            "description": event.description,
            "venue": event.venue,
            "city": event.city,
            "organizer_name": event.organizer_name,
            "starts_at": "2027-05-01T19:00",
            "ends_at": "2027-05-01T22:00",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": false,
            "payment_provider": "manual_qr",
            "published": true,
            "tiers": [
                {
                    "id": tier_with_sales.id,
                    "name": tier_with_sales.name,
                    "price_sen": 3500,
                    "capacity": 3,
                    "max_per_order": 5
                }
            ]
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["tiers.0.capacity"]);

    // 2. Reject deleting a tier that has orders.
    app.put(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .json(json!({
            "title": event.title,
            "description": event.description,
            "venue": event.venue,
            "city": event.city,
            "organizer_name": event.organizer_name,
            "starts_at": "2027-05-01T19:00",
            "ends_at": "2027-05-01T22:00",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": false,
            "payment_provider": "manual_qr",
            "published": true,
            "tiers": [
                {
                    "id": unused_tier.id,
                    "name": unused_tier.name,
                    "price_sen": 3500,
                    "capacity": 15,
                    "max_per_order": 5
                }
            ]
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["tiers"]);

    // 3. Valid update: switch to Draft, update fields, adjust capacity down to 6 (remaining -> 2),
    //    delete unused_tier, and add a brand-new VIP tier.
    app.put(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .json(json!({
            "title": "Updated Gala Night",
            "description": "Refined schedule and capacity.",
            "venue": "Dewan Filharmonik",
            "city": "Kuala Lumpur",
            "organizer_name": "KL Arts",
            "starts_at": "2027-05-10T20:00",
            "ends_at": "2027-05-10T23:00",
            "timezone": "Asia/Singapore",
            "currency": "SGD",
            "is_free": false,
            "payment_provider": "stripe",
            "payment_reference": "STRIPE-GALA",
            "payment_instructions": "Pay online.",
            "published": false,
            "tiers": [
                {
                    "id": tier_with_sales.id,
                    "name": "Early Bird Updated",
                    "description": "Includes seating",
                    "price_sen": 4000,
                    "capacity": 6,
                    "max_per_order": 3
                },
                {
                    "name": "VIP Box",
                    "description": "Backstage access",
                    "price_sen": 15000,
                    "capacity": 20,
                    "max_per_order": 2
                }
            ]
        }))
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));

    let reloaded = Event::find_or_fail(event.id).await?;
    assert_eq!(reloaded.title, "Updated Gala Night");
    assert_eq!(reloaded.timezone, "Asia/Singapore");
    assert_eq!(reloaded.currency, "SGD");
    assert!(!reloaded.published);
    assert_eq!(reloaded.starts_at.to_string(), "2027-05-10T12:00:00Z");
    assert_eq!(
        reloaded.ends_at.map(|ts| ts.to_string()).as_deref(),
        Some("2027-05-10T15:00:00Z")
    );

    // Draft event returns 404 to guests, 200 to owner.
    app.get(format!("/events/{}", event.slug)).await.assert_not_found();
    app.get(format!("/events/{}", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok();

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .order_by(TicketTier::sort_order.asc())
        .get()
        .await?;

    assert_eq!(tiers.len(), 2);
    assert_eq!(tiers[0].id, tier_with_sales.id);
    assert_eq!(tiers[0].name, "Early Bird Updated");
    assert_eq!(tiers[0].capacity, 6);
    assert_eq!(tiers[0].remaining, 2); // 6 - 4 allocated = 2
    assert_eq!(tiers[0].max_per_order, 3);

    assert_eq!(tiers[1].name, "VIP Box");
    assert_eq!(tiers[1].capacity, 20);
    assert_eq!(tiers[1].remaining, 20);
    assert_eq!(tiers[1].max_per_order, 2);

    // Unused tier was deleted.
    assert!(TicketTier::find(unused_tier.id).await?.is_none());

    // 4. Adjust capacity UP to 12 (remaining -> 8) and re-publish.
    app.put(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .json(json!({
            "title": "Updated Gala Night",
            "description": "Refined schedule and capacity.",
            "venue": "Dewan Filharmonik",
            "city": "Kuala Lumpur",
            "organizer_name": "KL Arts",
            "starts_at": "2027-05-10T20:00",
            "ends_at": "2027-05-10T23:00",
            "timezone": "Asia/Singapore",
            "currency": "SGD",
            "is_free": false,
            "payment_provider": "stripe",
            "published": true,
            "tiers": [
                {
                    "id": tier_with_sales.id,
                    "name": "Early Bird Updated",
                    "price_sen": 4000,
                    "capacity": 12,
                    "max_per_order": 3
                },
                {
                    "id": tiers[1].id,
                    "name": "VIP Box",
                    "price_sen": 15000,
                    "capacity": 20,
                    "max_per_order": 2
                }
            ]
        }))
        .await
        .assert_redirect();

    let raised = TicketTier::find_or_fail(tier_with_sales.id).await?;
    assert_eq!(raised.capacity, 12);
    assert_eq!(raised.remaining, 8); // 12 - 4 allocated = 8

    // Published event is visible to guests again.
    app.get(format!("/events/{}", event.slug)).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn event_policy_blocks_non_owners_on_edit_update_and_destroy(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let intruder = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(20)
        .create()
        .await?;

    // Guests redirect to login.
    app.get(format!("/dashboard/events/{}/edit", event.slug))
        .await
        .assert_redirect_to("/login");
    app.delete(format!("/dashboard/events/{}", event.slug))
        .await
        .assert_redirect_to("/login");

    // Non-owner receives 403 on edit, update, and destroy.
    app.get(format!("/dashboard/events/{}/edit", event.slug))
        .acting_as(&intruder)
        .await
        .assert_forbidden();

    app.put(format!("/dashboard/events/{}", event.slug))
        .acting_as(&intruder)
        .json(json!({
            "title": "Hijacked Event",
            "description": "Should be blocked",
            "venue": "Somewhere",
            "city": "Kuala Lumpur",
            "organizer_name": "Intruder",
            "starts_at": "2027-06-01T19:00",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": false,
            "payment_provider": "manual_qr",
            "published": true,
            "tiers": [
                {
                    "id": tier.id,
                    "name": "Hijacked Tier",
                    "price_sen": 100,
                    "capacity": 20
                }
            ]
        }))
        .await
        .assert_forbidden();

    app.delete(format!("/dashboard/events/{}", event.slug))
        .acting_as(&intruder)
        .await
        .assert_forbidden();

    assert!(Event::find(event.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn safe_deletion_blocks_events_with_orders_and_deletes_empty_events(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = User::factory().create().await?;

    // Event with an order cannot be deleted.
    let active_event = Event::factory().owned_by(&owner).create().await?;
    let active_tier = TicketTier::factory()
        .for_(TicketTier::event, &active_event)
        .with_capacity(10)
        .create()
        .await?;

    app.post(format!("/api/events/{}/reserve", active_event.slug))
        .json(json!({
            "ticket_tier_id": active_tier.id,
            "buyer_name": "Hafiz",
            "buyer_email": "hafiz@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    app.delete(format!("/dashboard/events/{}", active_event.slug))
        .acting_as(&owner)
        .from(&format!("/dashboard/events/{}/edit", active_event.slug))
        .await
        .assert_redirect_back_with_errors(&["event"]);

    assert!(Event::find(active_event.id).await?.is_some());
    assert!(TicketTier::find(active_tier.id).await?.is_some());

    // Event with zero orders/tickets is deleted along with its tiers.
    let empty_event = Event::factory().owned_by(&owner).create().await?;
    let empty_tier = TicketTier::factory()
        .for_(TicketTier::event, &empty_event)
        .with_capacity(25)
        .create()
        .await?;

    app.delete(format!("/dashboard/events/{}", empty_event.slug))
        .acting_as(&owner)
        .await
        .assert_redirect_to("/dashboard");

    assert!(Event::find(empty_event.id).await?.is_none());
    assert!(TicketTier::find(empty_tier.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn duplicating_event_shifts_ends_at_by_seven_days_and_preserves_timezone(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let starts_at: laravel::time::Timestamp = "2027-07-01T11:00:00Z".parse()?;
    let ends_at: laravel::time::Timestamp = "2027-07-01T14:00:00Z".parse()?;

    let event = create!(Event::factory().owned_by(&owner) {
        title: "Weekly Badminton".to_owned(),
        starts_at,
        ends_at: Some(ends_at),
        timezone: "Asia/Tokyo".to_owned(),
    })
    .await?;

    TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(16)
        .create()
        .await?;

    app.post(format!("/dashboard/events/{}/duplicate", event.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let copy = Event::first_where(Event::title.eq("Weekly Badminton (Next Edition)"))
        .await?
        .expect("duplicated event exists");

    assert_eq!(copy.timezone, "Asia/Tokyo");
    assert_eq!(copy.starts_at.to_string(), "2027-07-08T11:00:00Z");
    assert_eq!(
        copy.ends_at.map(|ts| ts.to_string()).as_deref(),
        Some("2027-07-08T14:00:00Z")
    );

    Ok(())
}
