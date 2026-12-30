use app::jobs::{NotifyWaitlistJob, SendEventBroadcastJob};
use app::mail::{EventBroadcastMail, WaitlistAvailableMail};
use app::models::{Event, EventBroadcast, Order, OrderStatus, TicketTier, User, WaitlistEntry};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::{mail, queue, workflow};

#[laravel::test]
async fn waitlist_signup_validates_availability_drafts_deduplicates_and_rate_limits(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    let available_event = create!(Event::factory().owned_by(&owner) {
        published: true,
    })
    .await?;
    let available_tier = TicketTier::factory()
        .for_(TicketTier::event, &available_event)
        .with_capacity(5)
        .create()
        .await?;

    // Rejects signup when event still has seats available.
    app.post(format!("/events/{}/waitlist", available_event.slug))
        .json(json!({
            "name": "Early Bird",
            "email": "early@example.my",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);

    // Rejects tier-specific signup when the selected tier still has seats.
    app.post(format!("/events/{}/waitlist", available_event.slug))
        .json(json!({
            "name": "Tier Check",
            "email": "tier@example.my",
            "ticket_tier_id": available_tier.id,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["ticket_tier_id"]);

    // Rejects unpublished draft events with 404.
    let draft_event = create!(Event::factory().owned_by(&owner) {
        published: false,
    })
    .await?;
    let _draft_tier = create!(TicketTier::factory().for_(TicketTier::event, &draft_event) {
        capacity: 5_i32,
        remaining: 0_i32,
    })
    .await?;

    app.post(format!("/events/{}/waitlist", draft_event.slug))
        .json(json!({
            "name": "Draft Guest",
            "email": "draft@example.my",
        }))
        .await
        .assert_not_found();

    // Succeeds on sold-out published event and deduplicates case-insensitively.
    let sold_out_event = create!(Event::factory().owned_by(&owner) {
        published: true,
    })
    .await?;
    let sold_out_tier = create!(TicketTier::factory().for_(TicketTier::event, &sold_out_event) {
        capacity: 10_i32,
        remaining: 0_i32,
    })
    .await?;

    app.post(format!("/events/{}/waitlist", sold_out_event.slug))
        .json(json!({
            "name": "Aiman",
            "email": "AIMAN@Example.MY",
            "ticket_tier_id": sold_out_tier.id,
        }))
        .await
        .assert_redirect();

    app.post(format!("/events/{}/waitlist", sold_out_event.slug))
        .json(json!({
            "name": "Aiman Duplicate",
            "email": "aiman@example.my",
            "ticket_tier_id": sold_out_tier.id,
        }))
        .await
        .assert_redirect();

    let entries = WaitlistEntry::query()
        .filter(WaitlistEntry::event_id.eq(sold_out_event.id))
        .get()
        .await?;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].email, "aiman@example.my");
    assert_eq!(entries[0].ticket_tier_id, Some(sold_out_tier.id));

    // Five earlier requests (2 invalid + 1 draft 404 + 2 valid/deduped) exhausted the 5/min "waitlist" bucket.
    app.post(format!("/events/{}/waitlist", sold_out_event.slug))
        .json(json!({
            "name": "Guest Three",
            "email": "three@example.my",
        }))
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS);

    Ok(())
}

#[laravel::test]
async fn manual_notify_dispatches_job_and_job_sends_once_per_entry(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let mail = mail::fake();

    let owner = User::factory().create().await?;
    let intruder = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        published: true,
    })
    .await?;
    let mut tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        capacity: 5_i32,
        remaining: 0_i32,
    })
    .await?;

    let entry1 = create!(WaitlistEntry::factory().for_(WaitlistEntry::event, &event) {
        name: "Nadia".to_owned(),
        email: "nadia@example.my".to_owned(),
    })
    .await?;
    let entry2 = create!(WaitlistEntry::factory().for_(WaitlistEntry::event, &event) {
        name: "Farid".to_owned(),
        email: "farid@example.my".to_owned(),
    })
    .await?;

    // Guests redirect to login; intruders get 403.
    app.post(format!("/dashboard/events/{}/waitlist/notify", event.slug))
        .await
        .assert_redirect_to("/login");

    app.post(format!("/dashboard/events/{}/waitlist/notify", event.slug))
        .acting_as(&intruder)
        .await
        .assert_forbidden();

    // Rejects when no seats are available yet.
    app.post(format!("/dashboard/events/{}/waitlist/notify", event.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();
    queue.assert_not_pushed::<NotifyWaitlistJob>();

    // Reopen 2 seats and trigger manual notify.
    update!(tier { remaining: 2_i32 }).await?;

    app.post(format!("/dashboard/events/{}/waitlist/notify", event.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();

    queue.assert_pushed_times::<NotifyWaitlistJob>(1);
    queue.assert_pushed_where::<NotifyWaitlistJob>(|job| job.event_id == event.id);

    // Executing job sends WaitlistAvailableMail to both entries and marks notified_at.
    app.job(NotifyWaitlistJob { event_id: event.id })
        .await
        .assert_succeeded();

    mail.assert_sent_times::<WaitlistAvailableMail>(2);
    mail.assert_sent_to::<WaitlistAvailableMail>("nadia@example.my");
    mail.assert_sent_to::<WaitlistAvailableMail>("farid@example.my");

    assert!(WaitlistEntry::find_or_fail(entry1.id).await?.notified_at.is_some());
    assert!(WaitlistEntry::find_or_fail(entry2.id).await?.notified_at.is_some());

    // Re-running job must NOT double-email already notified entries.
    app.job(NotifyWaitlistJob { event_id: event.id })
        .await
        .assert_succeeded();
    mail.assert_sent_times::<WaitlistAvailableMail>(2);

    Ok(())
}

#[laravel::test]
async fn voiding_paid_order_on_sold_out_event_auto_dispatches_waitlist_job(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        published: true,
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(1)
        .create()
        .await?;

    // Sell out the event.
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
        .expect("order created");

    app.post(format!("/dashboard/orders/{}/approve", order.reference))
        .acting_as(&owner)
        .await
        .assert_redirect();

    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 0);

    // Waitlisted guest joins while sold out.
    create!(WaitlistEntry::factory().for_(WaitlistEntry::event, &event) {
        name: "Waiting Guest".to_owned(),
        email: "waiting@example.my".to_owned(),
    })
    .await?;

    // Voiding the paid order returns 1 seat and auto-dispatches NotifyWaitlistJob.
    app.post(format!("/dashboard/orders/{}/void", order.reference))
        .acting_as(&owner)
        .form([("void_reason", "Buyer cancelled")])
        .await
        .assert_redirect();

    queue.assert_pushed_times::<NotifyWaitlistJob>(1);
    queue.assert_pushed_where::<NotifyWaitlistJob>(|job| job.event_id == event.id);

    Ok(())
}

#[laravel::test]
async fn increasing_capacity_from_zero_auto_dispatches_waitlist_for_published_only(
    app: Application,
) -> laravel::Result<()> {
    let queue = queue::fake();

    let owner = User::factory().create().await?;
    let published_event = create!(Event::factory().owned_by(&owner) {
        published: true,
    })
    .await?;
    let published_tier = create!(TicketTier::factory().for_(TicketTier::event, &published_event) {
        capacity: 10_i32,
        remaining: 0_i32,
    })
    .await?;
    create!(WaitlistEntry::factory().for_(WaitlistEntry::event, &published_event) {
        email: "wait1@example.my".to_owned(),
    })
    .await?;

    // Updating published event capacity 10 -> 15 reopens 5 seats and triggers NotifyWaitlistJob.
    app.put(format!("/dashboard/events/{}", published_event.slug))
        .acting_as(&owner)
        .json(json!({
            "title": published_event.title,
            "description": published_event.description,
            "venue": published_event.venue,
            "city": published_event.city,
            "organizer_name": published_event.organizer_name,
            "starts_at": "2027-01-15T19:00",
            "timezone": published_event.timezone,
            "currency": published_event.currency,
            "is_free": published_event.is_free,
            "payment_provider": published_event.payment_provider,
            "published": true,
            "tiers": [{
                "id": published_tier.id,
                "name": published_tier.name,
                "price_sen": published_tier.price_sen,
                "capacity": 15,
                "max_per_order": published_tier.max_per_order,
            }],
        }))
        .await
        .assert_redirect();

    queue.assert_pushed_times::<NotifyWaitlistJob>(1);
    queue.assert_pushed_where::<NotifyWaitlistJob>(|job| job.event_id == published_event.id);

    // Unpublished draft event must NOT auto-notify waitlist even when capacity rises.
    let draft_event = create!(Event::factory().owned_by(&owner) {
        published: false,
    })
    .await?;
    let draft_tier = create!(TicketTier::factory().for_(TicketTier::event, &draft_event) {
        capacity: 10_i32,
        remaining: 0_i32,
    })
    .await?;
    create!(WaitlistEntry::factory().for_(WaitlistEntry::event, &draft_event) {
        email: "wait2@example.my".to_owned(),
    })
    .await?;

    app.put(format!("/dashboard/events/{}", draft_event.slug))
        .acting_as(&owner)
        .json(json!({
            "title": draft_event.title,
            "description": draft_event.description,
            "venue": draft_event.venue,
            "city": draft_event.city,
            "organizer_name": draft_event.organizer_name,
            "starts_at": "2027-01-15T19:00",
            "timezone": draft_event.timezone,
            "currency": draft_event.currency,
            "is_free": draft_event.is_free,
            "payment_provider": draft_event.payment_provider,
            "published": false,
            "tiers": [{
                "id": draft_tier.id,
                "name": draft_tier.name,
                "price_sen": draft_tier.price_sen,
                "capacity": 20,
                "max_per_order": draft_tier.max_per_order,
            }],
        }))
        .await
        .assert_redirect();

    queue.assert_pushed_times::<NotifyWaitlistJob>(1);

    Ok(())
}

#[laravel::test]
async fn event_broadcast_enforces_auth_rate_limit_paid_only_dedupe_escaping_and_idempotency(
    app: Application,
) -> laravel::Result<()> {
    let queue = queue::fake();
    let mail = mail::fake();

    let owner = User::factory().create().await?;
    let intruder = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        published: true,
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(20)
        .create()
        .await?;

    // Guests redirect to login on form requests and get 401 on JSON; intruders get 403.
    app.post(format!("/dashboard/events/{}/broadcasts", event.slug))
        .form([("subject", "Hi"), ("body", "Body")])
        .await
        .assert_redirect_to("/login");

    app.post(format!("/dashboard/events/{}/broadcasts", event.slug))
        .json(json!({
            "subject": "Hi",
            "body": "Body",
        }))
        .await
        .assert_unauthorized();

    app.post(format!("/dashboard/events/{}/broadcasts", event.slug))
        .acting_as(&intruder)
        .json(json!({
            "subject": "Hi",
            "body": "Body",
        }))
        .await
        .assert_forbidden();

    // Rejects broadcast when event has 0 paid orders.
    app.post(format!("/dashboard/events/{}/broadcasts", event.slug))
        .acting_as(&owner)
        .json(json!({
            "subject": "Nobody here",
            "body": "Should fail",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["body"]);
    queue.assert_not_pushed::<SendEventBroadcastJob>();

    // Seed mixed order statuses, including duplicate paid emails with different casing.
    for (email, status) in [
        ("Alice@Example.MY", OrderStatus::Paid),
        ("alice@example.my", OrderStatus::Paid),
        ("bob@example.my", OrderStatus::Paid),
        ("pending@example.my", OrderStatus::Pending),
        ("expired@example.my", OrderStatus::Expired),
        ("cancelled@example.my", OrderStatus::Cancelled),
        ("voided@example.my", OrderStatus::Voided),
    ] {
        create!(Order::factory()
            .for_(Order::event, &event)
            .for_(Order::ticket_tier, &tier) {
            buyer_email: email.to_owned(),
            status,
        })
        .await?;
    }

    // Queue broadcast with HTML-like input and multiline body.
    app.post(format!("/dashboard/events/{}/broadcasts", event.slug))
        .acting_as(&owner)
        .json(json!({
            "subject": "Doors <script>alert(1)</script> open early",
            "body": "Line one <b>bold</b>\nLine two <script>xss()</script>",
        }))
        .await
        .assert_redirect();

    let broadcast = EventBroadcast::first_where(EventBroadcast::event_id.eq(event.id))
        .await?
        .expect("broadcast created");
    assert_eq!(broadcast.recipient_count, 2);
    assert!(broadcast.sent_at.is_none());

    queue.assert_pushed_times::<SendEventBroadcastJob>(1);
    queue.assert_pushed_where::<SendEventBroadcastJob>(|job| job.broadcast_id == broadcast.id);

    // Execute job directly: emails unique paid attendees ONLY, escapes HTML, preserves <br>, marks sent_at.
    app.job(SendEventBroadcastJob {
        broadcast_id: broadcast.id,
    })
    .await
    .assert_succeeded();

    mail.assert_sent_times::<EventBroadcastMail>(2);
    mail.assert_sent_to::<EventBroadcastMail>("alice@example.my");
    mail.assert_sent_to::<EventBroadcastMail>("bob@example.my");

    mail.assert_sent_where::<EventBroadcastMail>(|sent| {
        let html = sent.html().unwrap_or("");
        sent.has_to("alice@example.my")
            && html.contains("&lt;script&gt;alert(1)&lt;/script&gt;")
            && html.contains("&lt;b&gt;bold&lt;/b&gt;")
            && html.contains("&lt;script&gt;xss()&lt;/script&gt;")
            && !html.contains("<script>xss()</script>")
            && html.contains("<br>")
    });

    let finished = EventBroadcast::find_or_fail(broadcast.id).await?;
    assert!(finished.sent_at.is_some());
    assert_eq!(finished.recipient_count, 2);

    // Re-running job must skip already-sent broadcasts.
    app.job(SendEventBroadcastJob {
        broadcast_id: broadcast.id,
    })
    .await
    .assert_succeeded();
    mail.assert_sent_times::<EventBroadcastMail>(2);

    // Rate limit enforcement: 5/hr bucket "event_broadcasts" (2 already used: 1 rejected + 1 succeeded).
    for i in 0..3 {
        app.post(format!("/dashboard/events/{}/broadcasts", event.slug))
            .acting_as(&owner)
            .json(json!({
                "subject": format!("Update {i}"),
                "body": "More info",
            }))
            .await
            .assert_redirect();
    }

    app.post(format!("/dashboard/events/{}/broadcasts", event.slug))
        .acting_as(&owner)
        .json(json!({
            "subject": "Too many",
            "body": "Should be throttled",
        }))
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS);

    // Dashboard page renders cleanly with waitlist & broadcast props.
    app.get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok();

    Ok(())
}
