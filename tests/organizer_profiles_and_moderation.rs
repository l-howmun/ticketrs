use app::http::handlers::{orders, ticket_passes};
use app::models::{Event, Order, Ticket, TicketTier, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::{mail, url, workflow};

fn moderated_hub_app() -> Application {
    app::testing::configure()
        .with_env("TICKET_REQUIRE_ORGANIZER_APPROVAL", "true")
        .create()
}

#[laravel::test]
async fn organizer_profile_validates_handle_and_website_renders_public_page_and_links_from_events(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = create!(User::factory() {
        organizer_handle: Some("taken-club".to_owned()),
    })
    .await?;
    let _ = other;

    // Reserved handle rejected.
    app.put("/dashboard/account/profile")
        .acting_as(&owner)
        .json(json!({
            "name": owner.name,
            "email": owner.email,
            "organizer_handle": "admin",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["organizer_handle"]);

    // Duplicate handle rejected.
    app.put("/dashboard/account/profile")
        .acting_as(&owner)
        .json(json!({
            "name": owner.name,
            "email": owner.email,
            "organizer_handle": "taken-club",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["organizer_handle"]);

    // Non-HTTPS website rejected.
    app.put("/dashboard/account/profile")
        .acting_as(&owner)
        .json(json!({
            "name": owner.name,
            "email": owner.email,
            "organizer_handle": "penang-rust",
            "organizer_website": "http://example.org",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["organizer_website"]);

    // Valid uppercase handle normalizes cleanly and saves bio + HTTPS website.
    app.put("/dashboard/account/profile")
        .acting_as(&owner)
        .json(json!({
            "name": "Penang Rust Guild",
            "email": owner.email,
            "organizer_handle": "Penang-Rust",
            "organizer_bio": "Monthly Rust & WebAssembly meetups <George Town>.",
            "organizer_website": "https://penangrust.example.org",
        }))
        .await
        .assert_redirect();

    let updated = User::find_or_fail(owner.id).await?;
    assert_eq!(updated.organizer_handle.as_deref(), Some("penang-rust"));
    assert_eq!(
        updated.organizer_website.as_deref(),
        Some("https://penangrust.example.org/")
    );

    let now = laravel::now();
    let upcoming = create!(Event::factory().owned_by(&updated) {
        title: "Rust Meetup Upcoming".to_owned(),
        organizer_name: "Penang Rust Guild".to_owned(),
        published: true,
        starts_at: now.plus(7.days()).timestamp(),
    })
    .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &upcoming)
        .create()
        .await?;

    let past = create!(Event::factory().owned_by(&updated) {
        title: "Rust Meetup Past".to_owned(),
        organizer_name: "Penang Rust Guild".to_owned(),
        published: true,
        starts_at: now.minus(7.days()).timestamp(),
    })
    .await?;
    TicketTier::factory().for_(TicketTier::event, &past).create().await?;

    let draft = create!(Event::factory().owned_by(&updated) {
        title: "Secret Draft Meetup".to_owned(),
        organizer_name: "Penang Rust Guild".to_owned(),
        published: false,
        starts_at: now.plus(10.days()).timestamp(),
    })
    .await?;
    TicketTier::factory().for_(TicketTier::event, &draft).create().await?;

    // Public profile lists upcoming & past published events, hides draft, escapes OG tags.
    let profile_res = app.get("/o/penang-rust").await;
    profile_res.assert_ok();
    let html = profile_res.text();
    assert!(html.contains("&lt;George Town&gt;"));
    assert!(!html.contains("<George Town>"));

    let page = profile_res.assert_inertia();
    page.component("Organizers/Show");
    let upcoming_prop = page.prop("events").and_then(|v| v.as_array()).expect("events prop");
    assert_eq!(upcoming_prop.len(), 1);
    assert_eq!(upcoming_prop[0]["slug"], json!(upcoming.slug));
    let past_prop = page
        .prop("pastEvents")
        .and_then(|v| v.as_array())
        .expect("pastEvents prop");
    assert_eq!(past_prop.len(), 1);
    assert_eq!(past_prop[0]["slug"], json!(past.slug));

    // Unknown handle returns 404.
    app.get("/o/does-not-exist").await.assert_not_found();

    // Public event page exposes organizerProfile link.
    let event_res = app.get(format!("/events/{}", upcoming.slug)).await;
    event_res.assert_ok();
    let event_page = event_res.assert_inertia();
    assert_eq!(
        event_page.prop("organizerProfile"),
        Some(&json!({ "handle": "penang-rust", "name": "Penang Rust Guild" }))
    );

    Ok(())
}

#[laravel::test(app = moderated_hub_app)]
async fn hub_moderation_blocks_unapproved_publishing_until_admin_approves(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    // Newly registered non-admin organizer starts pending approval.
    app.post("/register")
        .json(json!({
            "name": "Pending Host",
            "email": "pending@example.my",
            "password": "StrongPassword!123",
            "password_confirmation": "StrongPassword!123",
        }))
        .await
        .assert_redirect();

    let mut host = User::first_where(User::email.eq("pending@example.my"))
        .await?
        .expect("registered host");
    assert!(!host.is_approved_organizer);

    // Give host a handle; profile must remain 404 while unapproved.
    app.put("/dashboard/account/profile")
        .acting_as(&host)
        .json(json!({
            "name": "Pending Host",
            "email": host.email,
            "organizer_handle": "pending-club",
        }))
        .await
        .assert_redirect();
    app.get("/o/pending-club").await.assert_not_found();

    let starts_at = laravel::now().plus(14.days()).date().to_string() + "T19:00";
    let base_event = json!({
        "title": "Community Gathering",
        "description": "An awesome community gathering.",
        "venue": "Main Hall",
        "city": "Penang",
        "organizer_name": "Pending Host",
        "starts_at": starts_at,
        "timezone": "Asia/Kuala_Lumpur",
        "currency": "MYR",
        "is_free": true,
        "payment_provider": "free",
        "tiers": [{
            "name": "RSVP",
            "price_sen": 0,
            "capacity": 20,
            "max_per_order": 2
        }]
    });

    // Attempting to publish immediately fails 422.
    let mut try_publish = base_event.clone();
    try_publish["published"] = json!(true);
    app.post("/events")
        .acting_as(&host)
        .json(try_publish)
        .await
        .assert_unprocessable()
        .assert_invalid(&["published"]);

    // Saving as draft succeeds.
    let mut draft_payload = base_event.clone();
    draft_payload["published"] = json!(false);
    app.post("/events")
        .acting_as(&host)
        .json(draft_payload)
        .await
        .assert_redirect();

    let draft = Event::first_where(Event::user_id.eq(Some(host.id)))
        .await?
        .expect("draft event created");
    assert!(!draft.published);

    // Attempting to publish via update fails 422 while unapproved.
    let mut try_update = base_event.clone();
    try_update["published"] = json!(true);
    app.put(format!("/dashboard/events/{}", draft.slug))
        .acting_as(&host)
        .json(try_update.clone())
        .await
        .assert_unprocessable()
        .assert_invalid(&["published"]);

    // Non-admin cannot approve themselves.
    app.post(format!("/dashboard/admin/organizers/{}/approval", host.id))
        .acting_as(&host)
        .json(json!({ "approved": true }))
        .await
        .assert_forbidden();

    // Admin approves organizer via dashboard endpoint.
    app.post(format!("/dashboard/admin/organizers/{}/approval", host.id))
        .acting_as(&admin)
        .json(json!({ "approved": true }))
        .await
        .assert_redirect();

    host = User::find_or_fail(host.id).await?;
    assert!(host.is_approved_organizer);

    // Publishing and public profile now succeed.
    app.put(format!("/dashboard/events/{}", draft.slug))
        .acting_as(&host)
        .json(try_update)
        .await
        .assert_redirect();
    assert!(Event::find_or_fail(draft.id).await?.published);
    app.get("/o/pending-club").await.assert_ok();

    // CLI users:approve --revoke pauses publishing again, then re-approves cleanly.
    app.command("users:approve pending@example.my --revoke")
        .await
        .assert_successful();
    assert!(!User::find_or_fail(host.id).await?.is_approved_organizer);
    app.get("/o/pending-club").await.assert_not_found();

    app.command("users:approve pending@example.my")
        .await
        .assert_successful();
    assert!(User::find_or_fail(host.id).await?.is_approved_organizer);
    app.get("/o/pending-club").await.assert_ok();

    Ok(())
}

#[laravel::test(app = moderated_hub_app)]
async fn duplicating_draft_respects_hub_moderation_and_preserves_draft_state(app: Application) -> laravel::Result<()> {
    let pending_host = User::factory().pending_approval().create().await?;
    let approved_host = User::factory().create().await?;

    let pending_draft = create!(Event::factory().owned_by(&pending_host) {
        title: "Pending Host Draft".to_owned(),
        published: false,
    })
    .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &pending_draft)
        .create()
        .await?;

    app.post(format!("/dashboard/events/{}/duplicate", pending_draft.slug))
        .acting_as(&pending_host)
        .await
        .assert_redirect();

    let pending_clone = Event::first_where(Event::title.eq("Pending Host Draft (Next Edition)"))
        .await?
        .expect("pending host duplicate created");
    assert!(!pending_clone.published);

    let approved_draft = create!(Event::factory().owned_by(&approved_host) {
        title: "Approved Host Draft".to_owned(),
        published: false,
    })
    .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &approved_draft)
        .create()
        .await?;

    app.post(format!("/dashboard/events/{}/duplicate", approved_draft.slug))
        .acting_as(&approved_host)
        .await
        .assert_redirect();

    let approved_draft_clone = Event::first_where(Event::title.eq("Approved Host Draft (Next Edition)"))
        .await?
        .expect("approved draft duplicate created");
    assert!(!approved_draft_clone.published);

    let approved_live = create!(Event::factory().owned_by(&approved_host) {
        title: "Approved Host Live".to_owned(),
        published: true,
    })
    .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &approved_live)
        .create()
        .await?;

    app.post(format!("/dashboard/events/{}/duplicate", approved_live.slug))
        .acting_as(&approved_host)
        .await
        .assert_redirect();

    let approved_live_clone = Event::first_where(Event::title.eq("Approved Host Live (Next Edition)"))
        .await?
        .expect("approved live duplicate created");
    assert!(approved_live_clone.published);

    Ok(())
}

#[laravel::test]
async fn organizer_brand_theme_validates_normalizes_updates_and_clears_hex(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    for invalid_color in ["#10b981; background:url(https://evil.test)", "#fff"] {
        app.put("/dashboard/account/profile")
            .acting_as(&owner)
            .json(json!({
                "name": owner.name,
                "email": owner.email,
                "organizer_handle": "theme-guild",
                "organizer_brand_color": invalid_color,
            }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["organizer_brand_color"]);
    }

    app.put("/dashboard/account/profile")
        .acting_as(&owner)
        .json(json!({
            "name": "Theme Guild",
            "email": owner.email,
            "organizer_handle": "theme-guild",
            "organizer_brand_color": "#6366F1",
        }))
        .await
        .assert_redirect();

    let updated = User::find_or_fail(owner.id).await?;
    assert_eq!(updated.organizer_brand_color.as_deref(), Some("#6366f1"));

    {
        let account_res = app.get("/dashboard/account").acting_as(&updated).await;
        account_res.assert_ok();
        assert_eq!(
            account_res
                .assert_inertia()
                .prop("profile")
                .and_then(|profile| profile.get("organizerBrandColor")),
            Some(&json!("#6366f1"))
        );
    }

    // Updating email and brand color together persists organizer_brand_color on the email_changed branch.
    app.put("/dashboard/account/profile")
        .acting_as(&updated)
        .json(json!({
            "name": "Theme Guild",
            "email": "theme-new@example.my",
            "organizer_handle": "theme-guild",
            "organizer_brand_color": "#0EA5E9",
            "current_password": "password",
        }))
        .await
        .assert_redirect();

    let rethemed = User::find_or_fail(owner.id).await?;
    assert_eq!(rethemed.email, "theme-new@example.my");
    assert_eq!(rethemed.organizer_brand_color.as_deref(), Some("#0ea5e9"));

    // Clearing brand color resets back to None / null across public surfaces.
    app.put("/dashboard/account/profile")
        .acting_as(&rethemed)
        .json(json!({
            "name": "Theme Guild",
            "email": rethemed.email,
            "organizer_handle": "theme-guild",
            "organizer_brand_color": "",
        }))
        .await
        .assert_redirect();

    assert!(User::find_or_fail(owner.id).await?.organizer_brand_color.is_none());

    let cleared_profile = app.get("/o/theme-guild").await;
    cleared_profile.assert_ok();
    assert_eq!(
        cleared_profile
            .assert_inertia()
            .prop("organizer")
            .and_then(|organizer| organizer.get("brandColor")),
        Some(&json!(null))
    );

    Ok(())
}

#[laravel::test]
async fn organizer_brand_theme_propagates_to_profile_event_order_pass_and_scanner(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = create!(User::factory() {
        name: "Theme Guild".to_owned(),
        organizer_handle: Some("theme-guild".to_owned()),
        organizer_brand_color: Some("#6366f1".to_owned()),
    })
    .await?;

    let event = create!(Event::factory().owned_by(&owner) {
        title: "Themed Free Meetup".to_owned(),
        organizer_name: "Theme Guild".to_owned(),
        published: true,
        is_free: true,
        payment_provider: "free".to_owned(),
        starts_at: laravel::now().plus(7.days()).timestamp(),
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "RSVP".to_owned(),
        price_sen: 0,
        capacity: 25,
        remaining: 25,
    })
    .await?;

    {
        let profile_res = app.get("/o/theme-guild").await;
        profile_res.assert_ok();
        assert_eq!(
            profile_res
                .assert_inertia()
                .prop("organizer")
                .and_then(|organizer| organizer.get("brandColor")),
            Some(&json!("#6366f1"))
        );
    }

    {
        let event_res = app.get(format!("/events/{}", event.slug)).await;
        event_res.assert_ok();
        assert_eq!(event_res.assert_inertia().prop("brandColor"), Some(&json!("#6366f1")));
    }

    app.post(format!("/events/{}/orders", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Ada Attendee",
            "buyer_email": "ada@example.my",
            "quantity": 1,
        }))
        .await
        .assert_redirect();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("free order created");
    let ticket = Ticket::first_where(Ticket::order_id.eq(order.id))
        .await?
        .expect("ticket issued");

    {
        let order_res = app.get(url::signed_route(orders::show, &order)?).await;
        order_res.assert_ok();
        assert_eq!(order_res.assert_inertia().prop("brandColor"), Some(&json!("#6366f1")));
    }

    {
        let pass_res = app.get(url::signed_route(ticket_passes::show, &ticket.code)?).await;
        pass_res.assert_ok();
        assert_eq!(pass_res.assert_inertia().prop("brandColor"), Some(&json!("#6366f1")));
    }

    {
        let scanner_res = app
            .get(format!("/events/{}/scanner", event.slug))
            .acting_as(&owner)
            .await;
        scanner_res.assert_ok();
        assert_eq!(scanner_res.assert_inertia().prop("brandColor"), Some(&json!("#6366f1")));
    }

    Ok(())
}
