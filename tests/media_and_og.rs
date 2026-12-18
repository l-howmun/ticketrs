use app::http::handlers::orders;
use app::models::{Event, Order, TicketTier, User};
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::{url, workflow};

fn sample_png() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00, 0x00, 0x01]);
    bytes
}

fn sample_jpeg() -> Vec<u8> {
    vec![
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01, 0xFF, 0xD9,
    ]
}

fn sample_webp() -> Vec<u8> {
    vec![
        b'R', b'I', b'F', b'F', 0x14, 0x00, 0x00, 0x00, b'W', b'E', b'B', b'P', b'V', b'P', b'8', b' ', 0x08, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ]
}

fn app_with_custom_url() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "https://tickets.example.my")
        .create()
}

#[laravel::test]
async fn organizers_can_upload_replace_and_remove_valid_png_jpeg_and_webp_media(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let owner = User::factory().create().await?;

    // 1. Create event via multipart form with JPEG cover + WebP payment QR.
    let jpeg = sample_jpeg();
    let webp = sample_webp();

    app.post("/events")
        .acting_as(&owner)
        .from("/events/create")
        .attach("cover_image", Attachment::from_data(jpeg.clone(), "poster.jpeg"))
        .attach("payment_qr", Attachment::from_data(webp.clone(), "duitnow.webp"))
        .form([
            ("title", "KL Night Market Social"),
            ("description", "Food stalls, indie bands, and local makers."),
            ("venue", "Sentul Depot"),
            ("city", "Kuala Lumpur"),
            ("organizer_name", "Depot Collective"),
            ("starts_at", "2027-08-15T18:00"),
            ("timezone", "Asia/Kuala_Lumpur"),
            ("currency", "MYR"),
            ("is_free", "false"),
            ("payment_provider", "manual_qr"),
            ("payment_instructions", "Scan DuitNow QR."),
            ("published", "true"),
            ("tiers[0][name]", "General Entry"),
            ("tiers[0][price_sen]", "2500"),
            ("tiers[0][capacity]", "80"),
            ("tiers[0][max_per_order]", "4"),
        ])
        .await
        .assert_redirect();

    let event = Event::first_where(Event::title.eq("KL Night Market Social"))
        .await?
        .expect("event created");
    let initial_cover = event.cover_image_path.clone().expect("cover path saved");
    let initial_qr = event.payment_qr_path.clone().expect("qr path saved");

    assert!(initial_cover.starts_with("covers/") && initial_cover.ends_with(".jpg"));
    assert!(initial_qr.starts_with("payment-qrs/") && initial_qr.ends_with(".webp"));
    disk.assert_exists(&initial_cover).await;
    disk.assert_exists(&initial_qr).await;

    // 2. Serve uploaded cover and QR with strict headers.
    let cover_response = app.get(format!("/media/{initial_cover}")).await;
    cover_response
        .assert_ok()
        .assert_header("content-type", "image/jpeg")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "public, max-age=31536000, immutable");
    assert_eq!(cover_response.bytes().as_ref(), jpeg.as_slice());

    let qr_response = app.get(format!("/media/{initial_qr}")).await;
    qr_response
        .assert_ok()
        .assert_header("content-type", "image/webp")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "public, max-age=31536000, immutable");
    assert_eq!(qr_response.bytes().as_ref(), webp.as_slice());

    // 3. Replace event cover with a PNG; old JPEG is cleaned up.
    let png = sample_png();
    app.post(format!("/dashboard/events/{}/cover-image", event.slug))
        .acting_as(&owner)
        .attach("cover_image", Attachment::from_data(png.clone(), "new-cover.png"))
        .await
        .assert_redirect();

    let updated = Event::find_or_fail(event.id).await?;
    let replaced_cover = updated.cover_image_path.clone().expect("new cover saved");
    assert!(replaced_cover.starts_with("covers/") && replaced_cover.ends_with(".png"));
    assert_ne!(replaced_cover, initial_cover);
    disk.assert_missing(&initial_cover).await;
    disk.assert_exists(&replaced_cover).await;

    let png_response = app.get(format!("/media/{replaced_cover}")).await;
    png_response
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff");
    assert_eq!(png_response.bytes().as_ref(), png.as_slice());

    // 4. Remove event cover and event QR.
    app.delete(format!("/dashboard/events/{}/cover-image", event.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();
    app.delete(format!("/dashboard/events/{}/payment-qr", event.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let cleared = Event::find_or_fail(event.id).await?;
    assert!(cleared.cover_image_path.is_none());
    assert!(cleared.payment_qr_path.is_none());
    disk.assert_missing(&replaced_cover).await;
    disk.assert_missing(&initial_qr).await;
    app.get(format!("/media/{replaced_cover}")).await.assert_not_found();

    // 5. Upload and remove organizer default payment QR.
    app.post("/dashboard/payment-settings/qr")
        .acting_as(&owner)
        .attach("payment_qr", Attachment::from_data(png.clone(), "default-qr.png"))
        .await
        .assert_redirect_to("/dashboard");

    let saved_owner = User::find_or_fail(owner.id).await?;
    let default_qr = saved_owner.payment_qr_path.clone().expect("default qr saved");
    assert!(default_qr.starts_with("payment-qrs/") && default_qr.ends_with(".png"));
    disk.assert_exists(&default_qr).await;

    app.delete("/dashboard/payment-settings/qr")
        .acting_as(&owner)
        .await
        .assert_redirect_to("/dashboard");

    assert!(User::find_or_fail(owner.id).await?.payment_qr_path.is_none());
    disk.assert_missing(&default_qr).await;

    Ok(())
}

#[laravel::test]
async fn malicious_and_oversized_image_uploads_are_rejected(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;

    // SVG disguised as PNG
    let svg_payload = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>".to_vec();
    app.post(format!("/dashboard/events/{}/cover-image", event.slug))
        .acting_as(&owner)
        .from(&format!("/dashboard/events/{}/edit", event.slug))
        .attach("cover_image", Attachment::from_data(svg_payload.clone(), "evil.png"))
        .await
        .assert_redirect_back_with_errors(&["cover_image"]);

    // HTML disguised as PNG on organizer default QR
    let html_payload = b"<!DOCTYPE html><html><body><script>alert('xss')</script></body></html>".to_vec();
    app.post("/dashboard/payment-settings/qr")
        .acting_as(&owner)
        .from("/dashboard")
        .attach("payment_qr", Attachment::from_data(html_payload, "qr.png"))
        .await
        .assert_redirect_back_with_errors(&["payment_qr"]);

    // Plain text disguised as WebP on event payment QR
    app.post(format!("/dashboard/events/{}/payment-qr", event.slug))
        .acting_as(&owner)
        .from(&format!("/dashboard/events/{}/edit", event.slug))
        .attach(
            "payment_qr",
            Attachment::from_data(b"just plain text".to_vec(), "fake.webp"),
        )
        .await
        .assert_redirect_back_with_errors(&["payment_qr"]);

    // Oversized payment QR (> 2 MB) even with valid PNG magic bytes
    let mut oversized_qr = sample_png();
    oversized_qr.resize(2 * 1024 * 1024 + 64, 0u8);
    app.post(format!("/dashboard/events/{}/payment-qr", event.slug))
        .acting_as(&owner)
        .from(&format!("/dashboard/events/{}/edit", event.slug))
        .attach("payment_qr", Attachment::from_data(oversized_qr, "huge-qr.png"))
        .await
        .assert_redirect_back_with_errors(&["payment_qr"]);

    // Oversized event cover (> 5 MB) even with valid PNG magic bytes
    let mut oversized_cover = sample_png();
    oversized_cover.resize(5 * 1024 * 1024 + 64, 0u8);
    app.post(format!("/dashboard/events/{}/cover-image", event.slug))
        .acting_as(&owner)
        .from(&format!("/dashboard/events/{}/edit", event.slug))
        .attach("cover_image", Attachment::from_data(oversized_cover, "huge-cover.png"))
        .await
        .assert_redirect_back_with_errors(&["cover_image"]);

    let reloaded_event = Event::find_or_fail(event.id).await?;
    assert!(reloaded_event.cover_image_path.is_none());
    assert!(reloaded_event.payment_qr_path.is_none());
    assert!(User::find_or_fail(owner.id).await?.payment_qr_path.is_none());

    Ok(())
}

#[laravel::test]
async fn media_endpoint_blocks_path_traversal_and_disallowed_folders_or_extensions(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    storage::put("secrets/top-secret.png", sample_png()).await?;
    storage::put("covers/evil.svg", "<svg></svg>").await?;
    storage::put("covers/page.html", "<h1>nope</h1>").await?;

    for path in [
        "/media/secrets/top-secret.png",
        "/media/private/top-secret.png",
        "/media/covers/evil.svg",
        "/media/covers/page.html",
        "/media/covers/evil.png.html",
        "/media/covers/..%2Fsecrets%2Ftop-secret.png",
        "/media/covers/..%5Csecrets%5Ctop-secret.png",
        "/media/covers/missing123.png",
        "/media/..%2F/top-secret.png",
    ] {
        app.get(path).await.assert_not_found();
    }

    Ok(())
}

#[laravel::test(app = app_with_custom_url)]
async fn event_page_renders_escaped_opengraph_and_twitter_tags_in_initial_html(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let owner = User::factory().create().await?;

    let long_description = format!(
        "Join <script>alert(\"xss\")</script> & friends! {}",
        "Amazing live performances and community workshops. ".repeat(6)
    );
    let event = create!(Event::factory().owned_by(&owner) {
        title: "Rock & \"Roll\" <Script> Fest".to_owned(),
        description: long_description,
    })
    .await?;

    app.post(format!("/dashboard/events/{}/cover-image", event.slug))
        .acting_as(&owner)
        .attach("cover_image", Attachment::from_data(sample_png(), "banner.png"))
        .await
        .assert_redirect();

    let updated = Event::find_or_fail(event.id).await?;
    let cover_path = updated.cover_image_path.expect("cover saved");
    let expected_cover_url = format!("https://tickets.example.my/media/{cover_path}");
    let expected_event_url = format!("https://tickets.example.my/events/{}", updated.slug);

    let response = app.get(format!("/events/{}", updated.slug)).await;
    response.assert_ok();

    let html = response.text();
    assert!(html.contains(r#"property="og:type" content="website""#));
    assert!(html.contains(&format!(r#"property="og:url" content="{expected_event_url}""#)));
    assert!(html.contains(&format!(r#"property="og:image" content="{expected_cover_url}""#)));
    assert!(!html.contains("/brand/social-preview.png"));
    assert!(html.contains(r#"name="twitter:card" content="summary_large_image""#));

    // Title and description must be HTML-escaped (no raw script tags injected into <head>).
    assert!(html.contains("Rock &amp; &quot;Roll&quot; &lt;Script&gt; Fest"));
    assert!(html.contains("&lt;script&gt;alert(&quot;xss&quot;)&lt;/script&gt;"));
    assert!(!html.contains("<script>alert(\"xss\")</script>"));

    // Home page renders default brand OpenGraph preview, favicon, and theme color.
    let home_html = app.get("/").await.assert_ok().text();
    assert!(home_html.contains(r#"property="og:type" content="website""#));
    assert!(home_html.contains(r#"property="og:url" content="https://tickets.example.my""#));
    assert!(home_html.contains(r#"property="og:image" content="https://tickets.example.my/brand/social-preview.png""#));
    assert!(home_html.contains(r#"name="twitter:card" content="summary_large_image""#));
    assert!(home_html.contains(r#"href="/favicon.svg""#));
    assert!(home_html.contains(r##"name="theme-color" content="#09090b""##));

    // Event without cover inherits the default TicketRS social preview card.
    let plain_event = Event::factory().owned_by(&owner).create().await?;
    let plain_html = app
        .get(format!("/events/{}", plain_event.slug))
        .await
        .assert_ok()
        .text();
    assert!(plain_html.contains(r#"name="twitter:card" content="summary_large_image""#));
    assert!(
        plain_html.contains(r#"property="og:image" content="https://tickets.example.my/brand/social-preview.png""#)
    );

    Ok(())
}

#[laravel::test]
async fn orders_show_exposes_event_qr_and_falls_back_to_organizer_default_qr(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let _workflows = workflow::fake();

    let owner = User::factory().create().await?;
    app.post("/dashboard/payment-settings/qr")
        .acting_as(&owner)
        .attach("payment_qr", Attachment::from_data(sample_png(), "owner-qr.png"))
        .await
        .assert_redirect();

    let owner = User::find_or_fail(owner.id).await?;
    let owner_qr_path = owner.payment_qr_path.clone().expect("owner default qr set");

    let event = create!(Event::factory().owned_by(&owner) {
        payment_provider: "manual_qr".to_owned(),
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
            "buyer_name": "Nadia",
            "buyer_email": "nadia@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("order created");
    let signed_order_url = url::signed_route(orders::show, &order)?;

    // 1. Falls back to organizer's default QR when event has no per-event QR.
    let page = app.get(&signed_order_url).await.assert_ok().assert_inertia();
    page.component("Orders/Show");
    assert_eq!(
        page.prop("paymentQrUrl"),
        Some(&json!(format!("/media/{owner_qr_path}")))
    );

    // 2. Event-specific QR overrides organizer default QR.
    app.post(format!("/dashboard/events/{}/payment-qr", event.slug))
        .acting_as(&owner)
        .attach("payment_qr", Attachment::from_data(sample_webp(), "event-qr.webp"))
        .await
        .assert_redirect();

    let updated_event = Event::find_or_fail(event.id).await?;
    let event_qr_path = updated_event.payment_qr_path.clone().expect("event qr set");

    let page = app.get(&signed_order_url).await.assert_ok().assert_inertia();
    page.component("Orders/Show");
    assert_eq!(
        page.prop("paymentQrUrl"),
        Some(&json!(format!("/media/{event_qr_path}")))
    );

    // 3. Non-manual_qr events do not expose paymentQrUrl.
    let mut stripe_event = updated_event;
    update!(stripe_event {
        payment_provider: "stripe".to_owned(),
    })
    .await?;

    let page = app.get(&signed_order_url).await.assert_ok().assert_inertia();
    page.component("Orders/Show");
    assert_eq!(page.prop("paymentQrUrl"), Some(&serde_json::Value::Null));

    Ok(())
}

#[laravel::test]
async fn duplicating_event_copies_media_independently_and_handles_missing_files_gracefully(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        title: "Sunday Futsal".to_owned(),
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(20)
        .create()
        .await?;

    app.post(format!("/dashboard/events/{}/cover-image", event.slug))
        .acting_as(&owner)
        .attach("cover_image", Attachment::from_data(sample_png(), "cover.png"))
        .await
        .assert_redirect();
    app.post(format!("/dashboard/events/{}/payment-qr", event.slug))
        .acting_as(&owner)
        .attach("payment_qr", Attachment::from_data(sample_jpeg(), "qr.jpg"))
        .await
        .assert_redirect();

    let original = Event::find_or_fail(event.id).await?;
    let orig_cover = original.cover_image_path.clone().expect("original cover");
    let orig_qr = original.payment_qr_path.clone().expect("original qr");

    app.post(format!("/dashboard/events/{}/duplicate", original.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let copy = Event::first_where(Event::title.eq("Sunday Futsal (Next Edition)"))
        .await?
        .expect("duplicated event");
    let copy_cover = copy.cover_image_path.clone().expect("copied cover");
    let copy_qr = copy.payment_qr_path.clone().expect("copied qr");

    assert_ne!(copy_cover, orig_cover);
    assert_ne!(copy_qr, orig_qr);
    disk.assert_exists(&copy_cover).await;
    disk.assert_exists(&copy_qr).await;

    // Removing the original event's cover must not break the duplicate's cover.
    app.delete(format!("/dashboard/events/{}/cover-image", original.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();

    disk.assert_missing(&orig_cover).await;
    app.get(format!("/media/{copy_cover}")).await.assert_ok();

    // Missing file on disk during duplication is handled gracefully.
    let broken = create!(Event::factory().owned_by(&owner) {
        title: "Missing File Event".to_owned(),
        cover_image_path: Some("covers/01MISSINGFILE00000000000000.png".to_owned()),
    })
    .await?;

    app.post(format!("/dashboard/events/{}/duplicate", broken.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let broken_copy = Event::first_where(Event::title.eq("Missing File Event (Next Edition)"))
        .await?
        .expect("duplicated even when source file missing");
    assert!(broken_copy.cover_image_path.is_none());

    Ok(())
}

#[laravel::test]
async fn event_policy_blocks_non_owners_from_managing_event_media(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let owner = User::factory().create().await?;
    let intruder = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;

    // Owner uploads a cover first.
    app.post(format!("/dashboard/events/{}/cover-image", event.slug))
        .acting_as(&owner)
        .attach("cover_image", Attachment::from_data(sample_png(), "cover.png"))
        .await
        .assert_redirect();
    let original_cover = Event::find_or_fail(event.id).await?.cover_image_path;
    assert!(original_cover.is_some());

    // Unauthenticated requests redirect to login.
    app.post(format!("/dashboard/events/{}/cover-image", event.slug))
        .attach("cover_image", Attachment::from_data(sample_png(), "guest.png"))
        .await
        .assert_redirect_to("/login");
    app.post("/dashboard/payment-settings/qr")
        .attach("payment_qr", Attachment::from_data(sample_png(), "guest-qr.png"))
        .await
        .assert_redirect_to("/login");

    // Non-owner receives 403 Forbidden on all event media endpoints.
    app.post(format!("/dashboard/events/{}/cover-image", event.slug))
        .acting_as(&intruder)
        .attach("cover_image", Attachment::from_data(sample_png(), "hijack.png"))
        .await
        .assert_forbidden();

    app.delete(format!("/dashboard/events/{}/cover-image", event.slug))
        .acting_as(&intruder)
        .await
        .assert_forbidden();

    app.post(format!("/dashboard/events/{}/payment-qr", event.slug))
        .acting_as(&intruder)
        .attach("payment_qr", Attachment::from_data(sample_png(), "hijack-qr.png"))
        .await
        .assert_forbidden();

    app.delete(format!("/dashboard/events/{}/payment-qr", event.slug))
        .acting_as(&intruder)
        .await
        .assert_forbidden();

    // Original cover remains intact.
    assert_eq!(Event::find_or_fail(event.id).await?.cover_image_path, original_cover);

    Ok(())
}
