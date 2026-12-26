use app::http::handlers::{check_in_reversals, check_in_syncs, check_ins, scanner_manifests};
use app::models::{
    CheckInAudit, CheckInAuditAction, Event, EventSession, Order, OrderStatus, Ticket, TicketSessionCheckIn,
    TicketTier, User,
};
use app::services::ticket_signer;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::url;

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

#[laravel::test]
async fn organizer_session_crud_validation_and_authorization(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        timezone: "Asia/Kuala_Lumpur".to_owned(),
    })
    .await?;
    let other_event = Event::factory().owned_by(&owner).create().await?;

    let vip_tier = create!(TicketTier::factory().for_(TicketTier::event, &event).with_capacity(10) {
        name: "VIP".to_owned(),
    })
    .await?;
    let other_tier = create!(TicketTier::factory().for_(TicketTier::event, &other_event).with_capacity(10) {
        name: "Other".to_owned(),
    })
    .await?;

    // Stranger cannot create a session.
    app.post(format!("/dashboard/events/{}/sessions", event.slug))
        .acting_as(&stranger)
        .json(json!({ "name": "Unauthorized Track" }))
        .await
        .assert_forbidden();

    // Validation rejects end time before or equal to start time.
    app.post(format!("/dashboard/events/{}/sessions", event.slug))
        .acting_as(&owner)
        .json(json!({
            "name": "Bad Time Session",
            "starts_at": "2026-12-30T14:00",
            "ends_at": "2026-12-30T13:00",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["ends_at"]);

    // Validation rejects allowed_tier_id belonging to another event.
    app.post(format!("/dashboard/events/{}/sessions", event.slug))
        .acting_as(&owner)
        .json(json!({
            "name": "Bad Tier Session",
            "allowed_tier_id": other_tier.id,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["allowed_tier_id"]);

    // Owner creates valid tier-restricted session.
    app.post(format!("/dashboard/events/{}/sessions", event.slug))
        .acting_as(&owner)
        .json(json!({
            "name": "VIP Lounge",
            "location": "Level 3",
            "description": "Complimentary lounge access",
            "starts_at": "2026-12-30T10:00",
            "ends_at": "2026-12-30T12:00",
            "allowed_tier_id": vip_tier.id,
        }))
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));

    let session = EventSession::query()
        .filter(EventSession::event_id.eq(event.id))
        .first_or_fail()
        .await?;
    assert_eq!(session.name, "VIP Lounge");
    assert_eq!(session.location.as_deref(), Some("Level 3"));
    assert_eq!(session.allowed_tier_id, Some(vip_tier.id));
    assert!(session.starts_at.is_some());
    assert!(session.ends_at.is_some());

    // Cross-event update/delete returns 404.
    app.put(format!(
        "/dashboard/events/{}/sessions/{}",
        other_event.slug, session.id
    ))
    .acting_as(&owner)
    .json(json!({ "name": "Hijack" }))
    .await
    .assert_not_found();
    app.delete(format!(
        "/dashboard/events/{}/sessions/{}",
        other_event.slug, session.id
    ))
    .acting_as(&owner)
    .await
    .assert_not_found();

    // Non-owner cannot update or delete.
    app.put(format!("/dashboard/events/{}/sessions/{}", event.slug, session.id))
        .acting_as(&stranger)
        .json(json!({ "name": "Hijack" }))
        .await
        .assert_forbidden();
    app.delete(format!("/dashboard/events/{}/sessions/{}", event.slug, session.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    // Owner updates session name and lifts tier restriction.
    app.put(format!("/dashboard/events/{}/sessions/{}", event.slug, session.id))
        .acting_as(&owner)
        .json(json!({
            "name": "Lunch Voucher",
            "location": "Dining Hall",
            "allowed_tier_id": null,
        }))
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));

    let updated = EventSession::find_or_fail(session.id).await?;
    assert_eq!(updated.name, "Lunch Voucher");
    assert_eq!(updated.location.as_deref(), Some("Dining Hall"));
    assert_eq!(updated.allowed_tier_id, None);

    // Owner deletes session.
    app.delete(format!("/dashboard/events/{}/sessions/{}", event.slug, session.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));
    assert!(EventSession::find(session.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn session_scan_locks_are_independent_and_enforce_tier_rules(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let other_event = Event::factory().owned_by(&owner).create().await?;

    let vip_tier = create!(TicketTier::factory().for_(TicketTier::event, &event).with_capacity(10) {
        name: "VIP".to_owned(),
    })
    .await?;
    let ga_tier = create!(TicketTier::factory().for_(TicketTier::event, &event).with_capacity(10) {
        name: "General".to_owned(),
    })
    .await?;

    let vip_session = create!(EventSession::factory()
        .for_(EventSession::event, &event)
        .for_tier(&vip_tier) {
        name: "VIP Workshop".to_owned(),
    })
    .await?;
    let other_session = create!(EventSession::factory().for_(EventSession::event, &other_event) {
        name: "Foreign Session".to_owned(),
    })
    .await?;

    let vip_ticket = create_paid_ticket(&event, &vip_tier, "TKT-SESVIP", "Amir", "amir@example.my").await?;
    let ga_ticket = create_paid_ticket(&event, &ga_tier, "TKT-SESGEN", "Bala", "bala@example.my").await?;

    let voided_order = create!(Order::factory() {
        event: &event,
        ticket_tier: &vip_tier,
        status: OrderStatus::Voided,
        voided_at: Some(laravel::now().timestamp()),
    })
    .await?;
    let voided_payload = ticket_signer::sign("TKT-SESV01", event.id, vip_tier.id);
    create!(Ticket::factory() {
        code: "TKT-SESV01".to_owned(),
        order: &voided_order,
        event: &event,
        ticket_tier: &vip_tier,
        qr_payload: voided_payload.clone(),
    })
    .await?;

    let signed_check_in = url::temporary_signed_route(check_ins::store, 24.hours(), &event)?;

    // Scanning into a session does not block Main Entrance.
    let session_admit = app
        .post(&signed_check_in)
        .json(json!({
            "payload": vip_ticket.qr_payload,
            "event_session_id": vip_session.id,
        }))
        .await;
    session_admit.assert_ok();
    assert_eq!(session_admit.json()["outcome"], json!("admitted"));
    assert_eq!(session_admit.json()["session_id"], json!(vip_session.id));
    assert_eq!(session_admit.json()["session_name"], json!("VIP Workshop"));
    assert!(Ticket::find_or_fail(vip_ticket.id).await?.checked_in_at.is_none());

    // Duplicate scan into same session returns 409 already_checked_in.
    let dup = app
        .post(&signed_check_in)
        .json(json!({
            "payload": vip_ticket.qr_payload,
            "event_session_id": vip_session.id,
        }))
        .await;
    dup.assert_status(StatusCode::CONFLICT);
    assert_eq!(dup.json()["outcome"], json!("already_checked_in"));
    assert_eq!(dup.json()["session_name"], json!("VIP Workshop"));

    // Main Entrance check-in still succeeds independently.
    let main_admit = app
        .post(&signed_check_in)
        .json(json!({ "payload": vip_ticket.qr_payload }))
        .await;
    main_admit.assert_ok();
    assert_eq!(main_admit.json()["outcome"], json!("admitted"));
    assert!(Ticket::find_or_fail(vip_ticket.id).await?.checked_in_at.is_some());

    // Wrong tier rejected without creating a check-in row.
    let wrong_tier = app
        .post(&signed_check_in)
        .json(json!({
            "payload": ga_ticket.qr_payload,
            "event_session_id": vip_session.id,
        }))
        .await;
    wrong_tier.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
    let wrong_body = wrong_tier.json();
    assert_eq!(wrong_body["outcome"], json!("wrong_tier"));
    assert_eq!(wrong_body["required_tier_name"], json!("VIP"));
    assert_eq!(wrong_body["session_name"], json!("VIP Workshop"));
    assert_eq!(
        TicketSessionCheckIn::query()
            .filter(
                TicketSessionCheckIn::event_session_id.eq(vip_session.id)
                    & TicketSessionCheckIn::ticket_id.eq(ga_ticket.id)
            )
            .count()
            .await?,
        0
    );

    // Voided order rejected for session check-in.
    let voided_res = app
        .post(&signed_check_in)
        .json(json!({
            "payload": voided_payload,
            "event_session_id": vip_session.id,
        }))
        .await;
    voided_res.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(voided_res.json()["outcome"], json!("order_voided"));

    // Cross-event / unknown session returns 404.
    let cross_res = app
        .post(&signed_check_in)
        .json(json!({
            "payload": vip_ticket.qr_payload,
            "event_session_id": other_session.id,
        }))
        .await;
    cross_res.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn manifest_batch_sync_and_audited_undo_support_sessions(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let now_ts = laravel::now().timestamp();
    let offline_ts = laravel::now().minus(5.minutes()).timestamp();

    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let vip_tier = create!(TicketTier::factory().for_(TicketTier::event, &event).with_capacity(10) {
        name: "VIP".to_owned(),
    })
    .await?;
    let ga_tier = create!(TicketTier::factory().for_(TicketTier::event, &event).with_capacity(10) {
        name: "General".to_owned(),
    })
    .await?;

    let vip_session = create!(EventSession::factory()
        .for_(EventSession::event, &event)
        .for_tier(&vip_tier) {
        name: "VIP Dinner".to_owned(),
    })
    .await?;

    let vip_ticket = create_paid_ticket(&event, &vip_tier, "TKT-SSYN01", "Citra", "citra@example.my").await?;
    let ga_ticket = create_paid_ticket(&event, &ga_tier, "TKT-SSYN02", "Danial", "danial@example.my").await?;

    let signed_sync = url::temporary_signed_route(check_in_syncs::store, 24.hours(), &event)?;
    let sync_res = app
        .post(&signed_sync)
        .json(json!({
            "scans": [
                { "client_id": "main-vip", "payload": vip_ticket.qr_payload, "scanned_at": now_ts.to_string() },
                { "client_id": "ses-vip", "payload": vip_ticket.qr_payload, "scanned_at": offline_ts.to_string(), "event_session_id": vip_session.id },
                { "client_id": "ses-dup", "payload": vip_ticket.qr_payload, "event_session_id": vip_session.id },
                { "client_id": "ses-wrong", "payload": ga_ticket.qr_payload, "event_session_id": vip_session.id },
            ]
        }))
        .await;
    sync_res.assert_ok();
    let sync_json = sync_res.json();
    assert_eq!(sync_json["summary"]["admitted"], json!(2));
    assert_eq!(sync_json["summary"]["already_checked_in"], json!(1));
    assert_eq!(sync_json["summary"]["rejected"], json!(1));
    assert_eq!(sync_json["results"][1]["outcome"], json!("admitted"));
    assert_eq!(sync_json["results"][2]["outcome"], json!("already_checked_in"));
    assert_eq!(sync_json["results"][3]["outcome"], json!("wrong_tier"));
    assert_eq!(sync_json["sessions"][0]["checked_in_count"], json!(1));
    assert_eq!(sync_json["sessions"][0]["eligible_count"], json!(1));

    // Offline manifest exposes sessions, tier_id, and session_check_ins without leaking TK1 tokens.
    let signed_manifest = url::temporary_signed_route(scanner_manifests::show, 24.hours(), &event)?;
    let manifest_res = app.get(&signed_manifest).await;
    manifest_res.assert_ok();
    let raw_manifest = manifest_res.text();
    assert!(!raw_manifest.contains("TK1."));
    let manifest: serde_json::Value = serde_json::from_str(&raw_manifest).expect("manifest JSON");
    assert_eq!(manifest["sessions"][0]["name"], json!("VIP Dinner"));
    assert_eq!(manifest["sessions"][0]["allowed_tier_id"], json!(vip_tier.id));
    assert_eq!(manifest["sessions"][0]["checked_in_count"], json!(1));
    assert_eq!(manifest["tickets"][0]["tier_id"], json!(vip_tier.id));
    assert!(
        manifest["tickets"][0]["session_check_ins"][vip_session.id.to_string()].is_string(),
        "expected session check-in timestamp in manifest"
    );

    let session_audit = CheckInAudit::query()
        .filter(
            CheckInAudit::ticket_id.eq(vip_ticket.id)
                & CheckInAudit::event_session_id.eq(Some(vip_session.id))
                & CheckInAudit::action.eq(CheckInAuditAction::CheckedInOffline),
        )
        .first_or_fail()
        .await?;
    assert_eq!(session_audit.session_name.as_deref(), Some("VIP Dinner"));
    assert_eq!(session_audit.occurred_at.as_second(), offline_ts.as_second());

    // Undo session check-in via signed scanner API — main entrance check-in remains intact.
    let signed_undo = url::temporary_signed_route(check_in_reversals::store, 24.hours(), &event)?;
    let undo_api = app
        .post(&signed_undo)
        .json(json!({
            "code": vip_ticket.code,
            "reason": "Entered wrong room",
            "event_session_id": vip_session.id,
        }))
        .await;
    undo_api.assert_ok();
    assert_eq!(undo_api.json()["outcome"], json!("undone"));
    assert_eq!(undo_api.json()["session_name"], json!("VIP Dinner"));
    assert!(Ticket::find_or_fail(vip_ticket.id).await?.checked_in_at.is_some());
    assert_eq!(
        TicketSessionCheckIn::query()
            .filter(
                TicketSessionCheckIn::event_session_id.eq(vip_session.id)
                    & TicketSessionCheckIn::ticket_id.eq(vip_ticket.id)
            )
            .count()
            .await?,
        0
    );

    // Re-scan session, then undo from organizer dashboard endpoint.
    let signed_check_in = url::temporary_signed_route(check_ins::store, 24.hours(), &event)?;
    app.post(&signed_check_in)
        .json(json!({
            "payload": vip_ticket.qr_payload,
            "event_session_id": vip_session.id,
        }))
        .await
        .assert_ok();

    app.delete(format!(
        "/dashboard/events/{}/tickets/{}/check-in",
        event.slug, vip_ticket.id
    ))
    .acting_as(&owner)
    .json(json!({
        "reason": "Dashboard reversal",
        "event_session_id": vip_session.id,
    }))
    .await
    .assert_redirect_to(format!("/dashboard/events/{}", event.slug));

    assert!(Ticket::find_or_fail(vip_ticket.id).await?.checked_in_at.is_some());
    let dash_undo_audit = CheckInAudit::query()
        .filter(
            CheckInAudit::ticket_id.eq(vip_ticket.id)
                & CheckInAudit::event_session_id.eq(Some(vip_session.id))
                & CheckInAudit::action.eq(CheckInAuditAction::Undone)
                & CheckInAudit::actor_user_id.eq(Some(owner.id)),
        )
        .first_or_fail()
        .await?;
    assert_eq!(dash_undo_audit.session_name.as_deref(), Some("VIP Dinner"));
    assert_eq!(dash_undo_audit.reason.as_deref(), Some("Dashboard reversal"));

    Ok(())
}

#[laravel::test]
async fn duplication_series_and_csv_export_preserve_sessions(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let base_event = create!(Event::factory().owned_by(&owner) {
        published: true,
        timezone: "UTC".to_owned(),
    })
    .await?;
    let no_session_event = Event::factory().owned_by(&owner).create().await?;

    let vip_tier = create!(TicketTier::factory().for_(TicketTier::event, &base_event).with_capacity(20) {
        name: "VIP".to_owned(),
    })
    .await?;
    let ga_tier = create!(TicketTier::factory().for_(TicketTier::event, &base_event).with_capacity(20) {
        name: "General".to_owned(),
    })
    .await?;
    let session_start = laravel::time::Timestamp::from_second(base_event.starts_at.as_second() + 3600)?;
    let session_end = laravel::time::Timestamp::from_second(base_event.starts_at.as_second() + 7200)?;

    let session = create!(EventSession::factory()
        .for_(EventSession::event, &base_event)
        .for_tier(&vip_tier) {
        name: "Keynote Track".to_owned(),
        location: Some("Main Hall".to_owned()),
        starts_at: Some(session_start),
        ends_at: Some(session_end),
    })
    .await?;

    let vip_ticket = create_paid_ticket(&base_event, &vip_tier, "TKT-SCSV01", "Ehsan", "ehsan@example.my").await?;
    let _ga_ticket = create_paid_ticket(&base_event, &ga_tier, "TKT-SCSV02", "Farah", "farah@example.my").await?;

    // Check VIP ticket into Keynote Track.
    let signed_check_in = url::temporary_signed_route(check_ins::store, 24.hours(), &base_event)?;
    app.post(&signed_check_in)
        .json(json!({
            "payload": vip_ticket.qr_payload,
            "event_session_id": session.id,
        }))
        .await
        .assert_ok();

    // Event with zero sessions preserves exact baseline CSV header.
    let plain_csv = app
        .get(format!("/dashboard/events/{}/attendees.csv", no_session_event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .text();
    assert_eq!(
        plain_csv.lines().next(),
        Some("code,attendee_name,attendee_email,tier,order_status,checked_in_at")
    );

    // Event with session appends conditional session:<name> column with check-in timestamp.
    let session_csv = app
        .get(format!("/dashboard/events/{}/attendees.csv", base_event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .text();
    let mut lines = session_csv.lines();
    assert_eq!(
        lines.next(),
        Some("code,attendee_name,attendee_email,tier,order_status,checked_in_at,session:Keynote Track")
    );
    let vip_row = lines.next().expect("vip csv row");
    assert!(vip_row.starts_with("TKT-SCSV01,"));
    assert!(!vip_row.ends_with(','));
    let ga_row = lines.next().expect("ga csv row");
    assert!(ga_row.starts_with("TKT-SCSV02,"));
    assert!(ga_row.ends_with(','));

    // Duplicate event clones session shifted +7 days with remapped allowed_tier_id.
    app.post(format!("/dashboard/events/{}/duplicate", base_event.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let duplicated = Event::query()
        .filter(Event::user_id.eq(Some(owner.id)) & Event::id.ne(base_event.id) & Event::id.ne(no_session_event.id))
        .order_by(Event::id.desc())
        .first_or_fail()
        .await?;
    let dup_vip_tier = TicketTier::query()
        .filter(TicketTier::event_id.eq(duplicated.id) & TicketTier::name.eq("VIP"))
        .first_or_fail()
        .await?;
    let dup_session = EventSession::query()
        .filter(EventSession::event_id.eq(duplicated.id))
        .first_or_fail()
        .await?;
    assert_eq!(dup_session.name, "Keynote Track");
    assert_eq!(dup_session.allowed_tier_id, Some(dup_vip_tier.id));
    assert_eq!(
        dup_session.starts_at.map(|ts| ts.as_second()),
        Some(session_start.as_second() + 7 * 86_400)
    );
    assert_eq!(
        dup_session.ends_at.map(|ts| ts.as_second()),
        Some(session_end.as_second() + 7 * 86_400)
    );

    // Generate recurring series occurrence clones session shifted weekly with remapped allowed_tier_id.
    app.post(format!("/dashboard/events/{}/series", base_event.slug))
        .acting_as(&owner)
        .json(json!({
            "cadence": "weekly",
            "count": 1,
            "publish": false,
        }))
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", base_event.slug));

    let series_occ = Event::query()
        .filter(Event::user_id.eq(Some(owner.id)) & Event::series_position.eq(Some(2)))
        .first_or_fail()
        .await?;
    let series_vip_tier = TicketTier::query()
        .filter(TicketTier::event_id.eq(series_occ.id) & TicketTier::name.eq("VIP"))
        .first_or_fail()
        .await?;
    let series_session = EventSession::query()
        .filter(EventSession::event_id.eq(series_occ.id))
        .first_or_fail()
        .await?;
    assert_eq!(series_session.name, "Keynote Track");
    assert_eq!(series_session.allowed_tier_id, Some(series_vip_tier.id));
    assert_eq!(
        series_session.starts_at.map(|ts| ts.as_second()),
        Some(session_start.as_second() + 7 * 86_400)
    );

    Ok(())
}
