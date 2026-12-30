use std::fs;
use std::path::PathBuf;

use app::http::handlers::{orders, ticket_passes};
use app::models::{Event, Order, Ticket, TicketTier, User};
use laravel::crypt::{Cipher, Encrypter};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::{mail, url, workflow};

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn hub_app() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "https://hub.example.com")
        .create()
}

fn temp_sqlite_app(db_path: &std::path::Path, env: &str, app_key: &str) -> Application {
    let db_url = format!(
        "sqlite://{}?mode=rwc&journal_mode=wal&busy_timeout=5000",
        db_path.display()
    );
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", env),
            ("APP_DEBUG", "false"),
            ("APP_KEY", app_key),
            ("APP_URL", "https://hub.example.com"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("DB_CONNECTION", "sqlite"),
            ("FEATURE_STORE", "memory"),
            ("FILESYSTEM_DISK", "local"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("TICKET_REQUIRE_ORGANIZER_APPROVAL", "true"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .with_env("DATABASE_URL", db_url)
        .create()
}

#[laravel::test(app = hub_app)]
async fn custom_domain_validation_normalizes_and_enforces_rules(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = create!(User::factory() {
        organizer_handle: Some("taken-org".to_owned()),
        organizer_custom_domain: Some("tickets.taken.org".to_owned()),
    })
    .await?;
    let _ = other;

    // Missing organizer handle rejected.
    app.put("/dashboard/account/profile")
        .acting_as(&owner)
        .json(json!({
            "name": owner.name,
            "email": owner.email,
            "organizer_custom_domain": "tickets.penangrust.org",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["organizer_custom_domain"]);

    for bad_domain in [
        "https://tickets.penangrust.org",
        "tickets.penangrust.org/events",
        "tickets.penangrust.org:8443",
        "127.0.0.1",
        "localhost",
        "hub.example.com",
        "tickets.taken.org",
        "bad_host.org",
        "singlelabel",
    ] {
        app.put("/dashboard/account/profile")
            .acting_as(&owner)
            .json(json!({
                "name": owner.name,
                "email": owner.email,
                "organizer_handle": "penang-rust",
                "organizer_custom_domain": bad_domain,
            }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["organizer_custom_domain"]);
    }

    // Uppercase domain with trailing dot normalizes cleanly.
    app.put("/dashboard/account/profile")
        .acting_as(&owner)
        .json(json!({
            "name": "Penang Rust",
            "email": owner.email,
            "organizer_handle": "penang-rust",
            "organizer_custom_domain": "Tickets.PenangRust.ORG.",
        }))
        .await
        .assert_redirect();

    let updated = User::find_or_fail(owner.id).await?;
    assert_eq!(
        updated.organizer_custom_domain.as_deref(),
        Some("tickets.penangrust.org")
    );

    Ok(())
}

#[laravel::test(app = hub_app)]
async fn custom_domain_routes_root_scopes_tenants_and_preserves_signed_urls(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let org_a = create!(User::factory() {
        name: "Penang Rust Guild".to_owned(),
        organizer_handle: Some("penang-rust".to_owned()),
        organizer_brand_color: Some("#f97316".to_owned()),
        organizer_custom_domain: Some("tickets.penangrust.org".to_owned()),
    })
    .await?;
    let org_b = create!(User::factory() {
        name: "KL Go Club".to_owned(),
        organizer_handle: Some("kl-go".to_owned()),
    })
    .await?;

    let event_a = create!(Event::factory().owned_by(&org_a) {
        title: "Penang Rust Meetup".to_owned(),
        is_free: true,
        payment_provider: "free".to_owned(),
        published: true,
        starts_at: laravel::now().plus(7.days()).timestamp(),
    })
    .await?;
    let tier_a = create!(TicketTier::factory().for_(TicketTier::event, &event_a) {
        price_sen: 0,
        capacity: 50,
        remaining: 50,
    })
    .await?;

    let event_b = create!(Event::factory().owned_by(&org_b) {
        title: "KL Go Meetup".to_owned(),
        is_free: true,
        payment_provider: "free".to_owned(),
        published: true,
        starts_at: laravel::now().plus(7.days()).timestamp(),
    })
    .await?;
    let tier_b = create!(TicketTier::factory().for_(TicketTier::event, &event_b) {
        price_sen: 0,
        capacity: 50,
        remaining: 50,
    })
    .await?;

    // Primary hub root still renders Events/Index.
    app.get("/")
        .header("host", "hub.example.com")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Events/Index");

    // Custom domain root renders Organizers/Show with branding and site.customDomain.
    let custom_root = app.get("/").header("host", "tickets.penangrust.org").await;
    custom_root.assert_ok();
    let root_page = custom_root.assert_inertia();
    root_page.component("Organizers/Show");
    assert_eq!(
        root_page
            .prop("site")
            .and_then(|s| s.get("customDomain"))
            .and_then(|d| d.get("host")),
        Some(&json!("tickets.penangrust.org"))
    );
    assert_eq!(
        root_page
            .prop("site")
            .and_then(|s| s.get("customDomain"))
            .and_then(|d| d.get("brandColor")),
        Some(&json!("#f97316"))
    );
    let root_events = root_page
        .prop("events")
        .and_then(|v| v.as_array())
        .expect("events array");
    assert_eq!(root_events.len(), 1);
    assert_eq!(root_events[0]["slug"], json!(event_a.slug));

    // Tenant scoping: owner's event is 200, other organizer's event/profile/checkout are 404.
    app.get(format!("/events/{}", event_a.slug))
        .header("host", "tickets.penangrust.org")
        .await
        .assert_ok();
    app.get(format!("/events/{}", event_b.slug))
        .header("host", "tickets.penangrust.org")
        .await
        .assert_not_found();
    app.get("/o/kl-go")
        .header("host", "tickets.penangrust.org")
        .await
        .assert_not_found();
    app.post(format!("/events/{}/orders", event_b.slug))
        .header("host", "tickets.penangrust.org")
        .json(json!({
            "ticket_tier_id": tier_b.id,
            "buyer_name": "Visitor",
            "buyer_email": "visitor@example.org",
            "quantity": 1,
        }))
        .await
        .assert_not_found();

    // Create order on org_b and verify its signed pass URL returns 404 on org_a's custom domain.
    app.post(format!("/events/{}/orders", event_b.slug))
        .header("host", "hub.example.com")
        .json(json!({
            "ticket_tier_id": tier_b.id,
            "buyer_name": "Budi",
            "buyer_email": "budi@example.my",
            "quantity": 1,
        }))
        .await
        .assert_redirect();
    let order_b = Order::first_where(Order::event_id.eq(event_b.id))
        .await?
        .expect("order_b created");
    let ticket_b = Ticket::first_where(Ticket::order_id.eq(order_b.id))
        .await?
        .expect("ticket_b minted");
    let pass_b_path = url::signed_route(ticket_passes::show, &ticket_b.code)?;
    let pass_b_rel = pass_b_path
        .strip_prefix("https://hub.example.com")
        .unwrap_or(pass_b_path.as_str());
    app.get(pass_b_rel)
        .header("host", "tickets.penangrust.org")
        .await
        .assert_not_found();

    // Checkout on custom domain redirects to custom-domain signed order URL.
    let checkout_res = app
        .post(format!("/events/{}/orders", event_a.slug))
        .header("host", "tickets.penangrust.org")
        .json(json!({
            "ticket_tier_id": tier_a.id,
            "buyer_name": "Aina",
            "buyer_email": "aina@example.my",
            "quantity": 1,
        }))
        .await;
    checkout_res.assert_redirect();
    let location = checkout_res.header("location").expect("redirect location").to_owned();
    assert!(
        location.starts_with("https://tickets.penangrust.org/orders/") && location.contains("signature="),
        "unexpected custom-domain redirect location: {location}"
    );

    let order_a = Order::first_where(Order::event_id.eq(event_a.id))
        .await?
        .expect("order_a created");
    let ticket_a = Ticket::first_where(Ticket::order_id.eq(order_a.id))
        .await?
        .expect("ticket_a minted");

    // Extract path+query for custom-domain signed URL verification.
    let path_and_query = location
        .strip_prefix("https://tickets.penangrust.org")
        .expect("prefix stripped");
    let order_res = app.get(path_and_query).header("host", "tickets.penangrust.org").await;
    order_res.assert_ok();

    let custom_pass_url = order_res
        .assert_inertia()
        .prop("tickets")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|t| t.get("pass_url"))
        .and_then(|v| v.as_str())
        .expect("ticket pass_url")
        .to_owned();
    assert!(custom_pass_url.starts_with("https://tickets.penangrust.org/passes/"));
    let custom_pass_rel = custom_pass_url
        .strip_prefix("https://tickets.penangrust.org")
        .expect("pass prefix stripped");
    let pass_res = app.get(custom_pass_rel).header("host", "tickets.penangrust.org").await;
    pass_res.assert_ok();

    let custom_update_url = pass_res
        .assert_inertia()
        .prop("updateUrl")
        .and_then(|v| v.as_str())
        .expect("ticket updateUrl")
        .to_owned();
    let custom_update_rel = custom_update_url
        .strip_prefix("https://tickets.penangrust.org")
        .expect("update prefix stripped");
    app.put(custom_update_rel)
        .header("host", "tickets.penangrust.org")
        .json(json!({
            "attendee_name": "Aina Sofea",
            "attendee_email": "aina.sofea@example.my",
        }))
        .await
        .assert_redirect();

    let reloaded_ticket = Ticket::find_or_fail(ticket_a.id).await?;
    assert_eq!(reloaded_ticket.attendee_name, "Aina Sofea");

    // Primary-host signed order and pass URLs remain valid even after custom domain changes/removal.
    let primary_order_url = url::signed_route(orders::show, &order_a)?;
    let primary_pass_url = url::signed_route(ticket_passes::show, &ticket_a.code)?;

    let mut org_a = org_a;
    update!(org_a {
        organizer_custom_domain: Some("new.penangrust.org".to_owned()),
    })
    .await?;
    app.get(&primary_order_url)
        .header("host", "hub.example.com")
        .await
        .assert_ok();
    app.get(&primary_pass_url)
        .header("host", "hub.example.com")
        .await
        .assert_ok();

    update!(org_a {
        organizer_custom_domain: None::<String>,
    })
    .await?;
    app.get(&primary_order_url)
        .header("host", "hub.example.com")
        .await
        .assert_ok();
    app.get(&primary_pass_url)
        .header("host", "hub.example.com")
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn production_host_trust_allows_primary_and_approved_domains_and_rejects_unapproved_or_unknown()
-> laravel::Result<()> {
    let tmp_dir = std::env::temp_dir().join(format!("ticketrs-domains-test-{}", laravel::str::ulid()));
    fs::create_dir_all(&tmp_dir)?;
    let _guard = TempDirGuard(tmp_dir.clone());
    let db_path = tmp_dir.join("ticketrs.sqlite");
    let app_key = Encrypter::generate_key(Cipher::Aes256Cbc);

    let setup_app = temp_sqlite_app(&db_path, "testing", &app_key);
    setup_app.command("migrate --force").await.assert_successful();
    setup_app
        .scope(async || {
            create!(User::factory() {
                name: "Approved Hub".to_owned(),
                organizer_handle: Some("approved-hub".to_owned()),
                organizer_custom_domain: Some("tickets.approved.org".to_owned()),
                is_approved_organizer: true,
            })
            .await?;
            create!(User::factory() {
                name: "Pending Hub".to_owned(),
                organizer_handle: Some("pending-hub".to_owned()),
                organizer_custom_domain: Some("tickets.pending.org".to_owned()),
                is_approved_organizer: false,
            })
            .await?;
            Ok::<(), laravel::Error>(())
        })
        .await?;

    let prod_app = temp_sqlite_app(&db_path, "production", &app_key);

    // Primary hub host is trusted.
    prod_app
        .get("/")
        .header("host", "hub.example.com")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Events/Index");

    // Approved organizer's custom domain is trusted and renders Organizers/Show.
    prod_app
        .get("/")
        .header("host", "tickets.approved.org")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizers/Show");

    // Unapproved organizer's custom domain is rejected with 400 in production.
    prod_app
        .get("/")
        .header("host", "tickets.pending.org")
        .await
        .assert_status(400);

    // Unknown forged host is rejected with 400 in production.
    prod_app
        .get("/")
        .header("host", "evil.attacker.com")
        .await
        .assert_status(400);

    Ok(())
}

#[laravel::test]
async fn custom_domain_cache_populates_and_invalidates_on_profile_and_approval_changes(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let organizer = create!(User::factory() {
        name: "Cache Guild".to_owned(),
        organizer_handle: Some("cache-guild".to_owned()),
        organizer_custom_domain: Some("old.guild.org".to_owned()),
        is_approved_organizer: true,
    })
    .await?;

    // Warm cache for old domain.
    app.get("/")
        .header("host", "old.guild.org")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizers/Show");
    let old_key = app::support::custom_domains::cache_key("old.guild.org");
    assert!(laravel::cache::has(&old_key).await?);

    // Changing the domain invalidates the old entry and serves the new domain immediately.
    app.put("/dashboard/account/profile")
        .acting_as(&organizer)
        .json(json!({
            "name": organizer.name,
            "email": organizer.email,
            "organizer_handle": "cache-guild",
            "organizer_custom_domain": "new.guild.org",
        }))
        .await
        .assert_redirect();
    assert!(!laravel::cache::has(&old_key).await?);

    app.get("/")
        .header("host", "old.guild.org")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Events/Index");
    app.get("/")
        .header("host", "new.guild.org")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizers/Show");
    let new_key = app::support::custom_domains::cache_key("new.guild.org");
    assert!(laravel::cache::has(&new_key).await?);

    // Admin revoking approval invalidates the domain cache immediately.
    app.post(format!("/dashboard/admin/organizers/{}/approval", organizer.id))
        .acting_as(&admin)
        .json(json!({ "approved": false }))
        .await
        .assert_redirect();
    assert!(!laravel::cache::has(&new_key).await?);

    Ok(())
}
