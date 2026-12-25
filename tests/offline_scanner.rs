use app::http::handlers::{check_in_reversals, check_in_syncs, check_ins, scanner_manifests};
use app::models::{CheckInAudit, CheckInAuditAction, Event, Order, OrderStatus, Ticket, TicketTier, User};
use app::services::ticket_signer;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::url;

fn app_with_scanner_key() -> Application {
    app::testing::configure()
        .with_env("TICKET_SCANNER_API_KEY", "offline-scanner-test-key-1234567890")
        .create()
}

async fn create_paid_ticket(
    event: &Event,
    tier: &TicketTier,
    code: &str,
    name: &str,
    email: &str,
) -> laravel::Result<Ticket> {
    let order = create!(Order::factory() {
        event: event,
        ticket_tier: tier,
        buyer_name: name.to_owned(),
        buyer_email: email.to_owned(),
        status: OrderStatus::Paid,
        paid_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let qr_payload = ticket_signer::sign(code, event.id, tier.id);
    create!(Ticket::factory() {
        code: code.to_owned(),
        order: &order,
        event: event,
        ticket_tier: tier,
        attendee_name: name.to_owned(),
        attendee_email: email.to_owned(),
        qr_payload,
        checked_in_at: None::<laravel::time::Timestamp>,
    })
    .await
}

#[laravel::test(app = app_with_scanner_key)]
async fn scanner_manifest_requires_auth_hashes_payloads_and_flags_voided_tickets(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;

    let paid_ticket = create_paid_ticket(&event, &tier, "TKT-MAN001", "Aisha Rahman", "aisha@example.my").await?;

    let voided_order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        buyer_name: "Voided Guest".to_owned(),
        buyer_email: "voided@example.my".to_owned(),
        status: OrderStatus::Voided,
        voided_at: Some(laravel::now().timestamp()),
    })
    .await?;
    let voided_payload = ticket_signer::sign("TKT-MAN002", event.id, tier.id);
    create!(Ticket::factory() {
        code: "TKT-MAN002".to_owned(),
        order: &voided_order,
        event: &event,
        ticket_tier: &tier,
        attendee_name: "Voided Guest".to_owned(),
        attendee_email: "voided@example.my".to_owned(),
        qr_payload: voided_payload,
    })
    .await?;

    // Unsigned request is rejected.
    app.get(format!("/api/events/{}/scanner-manifest", event.slug))
        .await
        .assert_forbidden();

    // Signed volunteer URL returns hashed manifest with private no-store caching and never leaks raw TK1 payloads.
    let signed_manifest_url = url::temporary_signed_route(scanner_manifests::show, 24.hours(), &event)?;
    let response = app.get(signed_manifest_url).await;
    response.assert_ok();
    assert_eq!(response.header("cache-control"), Some("private, no-store"));

    let raw_body = response.text();
    assert!(!raw_body.contains(&paid_ticket.qr_payload));
    assert!(!raw_body.contains("TK1."));

    let json: serde_json::Value = serde_json::from_str(&raw_body).expect("manifest JSON");
    assert_eq!(json["event_id"], json!(event.id));
    assert_eq!(json["total_tickets"], json!(2));
    assert_eq!(json["truncated"], json!(false));
    assert_eq!(json["stats"]["issued"], json!(1));
    assert_eq!(json["stats"]["checkedIn"], json!(0));

    let tickets = json["tickets"].as_array().expect("tickets array");
    assert_eq!(tickets.len(), 2);
    assert_eq!(tickets[0]["code"], json!("TKT-MAN001"));
    assert_eq!(
        tickets[0]["payload_sha256"],
        json!(ticket_signer::payload_sha256(&paid_ticket.qr_payload))
    );
    assert_eq!(tickets[0]["is_voided"], json!(false));
    assert_eq!(tickets[1]["code"], json!("TKT-MAN002"));
    assert_eq!(tickets[1]["is_voided"], json!(true));

    // X-Scanner-Key header is also accepted.
    app.get(format!("/api/events/{}/scanner-manifest", event.slug))
        .header("x-scanner-key", "offline-scanner-test-key-1234567890")
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn batch_sync_handles_admitted_offline_timestamp_duplicates_voided_forged_and_wrong_event(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_second();
    let now_ts = laravel::now().timestamp();
    let valid_offline_ts = laravel::now().minus(10.minutes()).timestamp();
    let stale_offline_ts = laravel::now().minus(72.hours()).timestamp();

    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let other_event = Event::factory().owned_by(&owner).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;
    let other_tier = TicketTier::factory()
        .for_(TicketTier::event, &other_event)
        .with_capacity(10)
        .create()
        .await?;

    let t_admit = create_paid_ticket(&event, &tier, "TKT-SYN001", "Farid", "farid@example.my").await?;
    let t_clamped = create_paid_ticket(&event, &tier, "TKT-SYN002", "Mei", "mei@example.my").await?;
    let t_other = create_paid_ticket(&other_event, &other_tier, "TKT-OTH001", "Hana", "hana@example.my").await?;

    let voided_order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        status: OrderStatus::Voided,
        voided_at: Some(now_ts),
    })
    .await?;
    let t_voided_payload = ticket_signer::sign("TKT-SYN003", event.id, tier.id);
    create!(Ticket::factory() {
        code: "TKT-SYN003".to_owned(),
        order: &voided_order,
        event: &event,
        ticket_tier: &tier,
        qr_payload: t_voided_payload.clone(),
    })
    .await?;

    let forged_payload = format!(
        "TK1.TKT-SYN001.{}.{}.deadbeefdeadbeefdeadbeefdeadbeef",
        event.id, tier.id
    );

    // Unsigned batch sync is rejected.
    app.post(format!("/api/events/{}/check-ins/sync", event.slug))
        .json(json!({ "scans": [{ "client_id": "c0", "payload": t_admit.qr_payload }] }))
        .await
        .assert_forbidden();

    let signed_sync_url = url::temporary_signed_route(check_in_syncs::store, 24.hours(), &event)?;
    let response = app
        .post(signed_sync_url)
        .json(json!({
            "scans": [
                { "client_id": "c-admit", "payload": t_admit.qr_payload, "scanned_at": valid_offline_ts.to_string() },
                { "client_id": "c-dup", "payload": t_admit.qr_payload, "scanned_at": now_ts.to_string() },
                { "client_id": "c-clamped", "payload": t_clamped.qr_payload, "scanned_at": stale_offline_ts.to_string() },
                { "client_id": "c-voided", "payload": t_voided_payload },
                { "client_id": "c-forged", "payload": forged_payload },
                { "client_id": "c-wrong", "payload": t_other.qr_payload },
            ]
        }))
        .await;
    response.assert_ok();

    let body = response.json();
    assert_eq!(body["summary"]["admitted"], json!(2));
    assert_eq!(body["summary"]["already_checked_in"], json!(1));
    assert_eq!(body["summary"]["rejected"], json!(3));
    assert_eq!(body["stats"]["issued"], json!(2));
    assert_eq!(body["stats"]["checkedIn"], json!(2));

    let results = body["results"].as_array().expect("results array");
    assert_eq!(results[0]["outcome"], json!("admitted"));
    assert_eq!(results[1]["outcome"], json!("already_checked_in"));
    assert_eq!(results[2]["outcome"], json!("admitted"));
    assert_eq!(results[3]["outcome"], json!("order_voided"));
    assert_eq!(results[4]["outcome"], json!("invalid_signature"));
    assert_eq!(results[5]["outcome"], json!("wrong_event"));

    let reloaded_admit = Ticket::find_or_fail(t_admit.id).await?;
    assert_eq!(
        reloaded_admit.checked_in_at.map(|ts| ts.as_second()),
        Some(valid_offline_ts.as_second())
    );

    let audit = CheckInAudit::query()
        .filter(CheckInAudit::ticket_id.eq(t_admit.id))
        .first_or_fail()
        .await?;
    assert_eq!(audit.action, CheckInAuditAction::CheckedInOffline);
    assert_eq!(audit.occurred_at.as_second(), valid_offline_ts.as_second());
    assert_eq!(audit.actor_label, "Volunteer Scanner");

    // Out-of-range (>48h old) timestamp is clamped to current server time.
    let reloaded_clamped = Ticket::find_or_fail(t_clamped.id).await?;
    assert_eq!(
        reloaded_clamped.checked_in_at.map(|ts| ts.as_second()),
        Some(now_ts.as_second())
    );

    Ok(())
}

#[laravel::test]
async fn scanner_api_undo_check_in_clears_timestamp_records_audit_and_allows_rescan(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(5)
        .create()
        .await?;
    let ticket = create_paid_ticket(&event, &tier, "TKT-UND001", "Nadia", "nadia@example.my").await?;

    let signed_check_in = url::temporary_signed_route(check_ins::store, 24.hours(), &event)?;
    let signed_undo = url::temporary_signed_route(check_in_reversals::store, 24.hours(), &event)?;

    // Unsigned undo is rejected.
    app.post(format!("/api/events/{}/check-ins/undo", event.slug))
        .json(json!({ "code": ticket.code }))
        .await
        .assert_forbidden();

    // Check in ticket first.
    app.post(&signed_check_in)
        .json(json!({ "payload": ticket.qr_payload }))
        .await
        .assert_ok();
    assert!(Ticket::find_or_fail(ticket.id).await?.checked_in_at.is_some());

    // Undo check-in via signed volunteer URL.
    let undo_res = app
        .post(&signed_undo)
        .json(json!({ "code": ticket.code, "reason": "Scanned wrong ticket" }))
        .await;
    undo_res.assert_ok();
    assert_eq!(undo_res.json()["outcome"], json!("undone"));
    assert!(Ticket::find_or_fail(ticket.id).await?.checked_in_at.is_none());

    let undo_audit = CheckInAudit::query()
        .filter(CheckInAudit::ticket_id.eq(ticket.id) & CheckInAudit::action.eq(CheckInAuditAction::Undone))
        .first_or_fail()
        .await?;
    assert_eq!(undo_audit.actor_label, "Volunteer Scanner");
    assert_eq!(undo_audit.reason.as_deref(), Some("Scanned wrong ticket"));
    assert!(undo_audit.actor_user_id.is_none());

    // Second undo returns 409 not_checked_in.
    let dup_undo = app.post(&signed_undo).json(json!({ "code": ticket.code })).await;
    dup_undo.assert_status(StatusCode::CONFLICT);
    assert_eq!(dup_undo.json()["outcome"], json!("not_checked_in"));

    // Ticket can be scanned and admitted again.
    let rescan = app
        .post(&signed_check_in)
        .json(json!({ "payload": ticket.qr_payload }))
        .await;
    rescan.assert_ok();
    assert_eq!(rescan.json()["outcome"], json!("admitted"));

    // Voided ticket undo returns 422 order_voided.
    let voided_order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        status: OrderStatus::Voided,
        voided_at: Some(laravel::now().timestamp()),
    })
    .await?;
    let voided_ticket = create!(Ticket::factory() {
        code: "TKT-UND002".to_owned(),
        order: &voided_order,
        event: &event,
        ticket_tier: &tier,
        checked_in_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let voided_undo = app.post(&signed_undo).json(json!({ "code": voided_ticket.code })).await;
    voided_undo.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(voided_undo.json()["outcome"], json!("order_voided"));

    Ok(())
}

#[laravel::test]
async fn organizer_dashboard_undo_check_in_enforces_auth_and_shows_recent_audits(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let other_event = Event::factory().owned_by(&owner).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(5)
        .create()
        .await?;
    let other_tier = TicketTier::factory()
        .for_(TicketTier::event, &other_event)
        .with_capacity(5)
        .create()
        .await?;

    let mut ticket = create_paid_ticket(&event, &tier, "TKT-DASH01", "Zain", "zain@example.my").await?;
    let other_ticket = create_paid_ticket(&other_event, &other_tier, "TKT-DASH02", "Lee", "lee@example.my").await?;

    let signed_check_in = url::temporary_signed_route(check_ins::store, 24.hours(), &event)?;
    app.post(&signed_check_in)
        .json(json!({ "payload": ticket.qr_payload }))
        .await
        .assert_ok();

    let undo_path = format!("/dashboard/events/{}/tickets/{}/check-in", event.slug, ticket.id);

    // Unauthenticated redirects to login.
    app.delete(&undo_path).await.assert_redirect_to("/login");

    // Non-owner is forbidden.
    app.delete(&undo_path).acting_as(&stranger).await.assert_forbidden();

    // Cross-event ticket returns 404.
    app.delete(format!(
        "/dashboard/events/{}/tickets/{}/check-in",
        event.slug, other_ticket.id
    ))
    .acting_as(&owner)
    .await
    .assert_not_found();

    // Owner succeeds with reason.
    app.delete(&undo_path)
        .acting_as(&owner)
        .json(json!({ "reason": "Wrong attendee admitted" }))
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));

    ticket = Ticket::find_or_fail(ticket.id).await?;
    assert!(ticket.checked_in_at.is_none());

    let audit = CheckInAudit::query()
        .filter(CheckInAudit::ticket_id.eq(ticket.id) & CheckInAudit::action.eq(CheckInAuditAction::Undone))
        .first_or_fail()
        .await?;
    assert_eq!(audit.actor_user_id, Some(owner.id));
    assert_eq!(audit.actor_label, owner.name);
    assert_eq!(audit.reason.as_deref(), Some("Wrong attendee admitted"));

    // Dashboard page exposes recentUndoAudits.
    let dash = app
        .get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    let audits = dash
        .prop("recentUndoAudits")
        .and_then(|v| v.as_array())
        .expect("recentUndoAudits array");
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0]["ticket_code"], json!("TKT-DASH01"));
    assert_eq!(audits[0]["actor_label"], json!(owner.name));
    assert_eq!(audits[0]["reason"], json!("Wrong attendee admitted"));

    // Re-scan and undo with empty DELETE body to verify optional reason works without payload.
    app.post(&signed_check_in)
        .json(json!({ "payload": ticket.qr_payload }))
        .await
        .assert_ok();
    app.delete(&undo_path)
        .acting_as(&owner)
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));
    assert!(Ticket::find_or_fail(ticket.id).await?.checked_in_at.is_none());

    Ok(())
}

#[laravel::test]
async fn pwa_manifest_and_scanner_page_props_are_served(app: Application) -> laravel::Result<()> {
    let manifest_res = app.get("/manifest.webmanifest").await;
    manifest_res.assert_ok();
    assert_eq!(
        manifest_res.header("content-type"),
        Some("application/manifest+json; charset=utf-8")
    );
    let manifest = manifest_res.json();
    assert_eq!(manifest["display"], json!("standalone"));
    assert_eq!(manifest["start_url"], json!("/"));
    assert!(manifest["name"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(manifest["description"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(manifest["icons"].as_array().is_some_and(|arr| !arr.is_empty()));

    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let scanner = app
        .get(format!("/events/{}/scanner", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();

    assert!(scanner.prop("manifestUrl").and_then(|v| v.as_str()).is_some());
    assert!(scanner.prop("syncUrl").and_then(|v| v.as_str()).is_some());
    assert!(scanner.prop("undoUrl").and_then(|v| v.as_str()).is_some());

    Ok(())
}
