use app::http::handlers::{check_ins, order_receipts, orders, passwords};
use app::mail::OrderConfirmation;
use app::models::{Event, Order, OrderStatus, Ticket, TicketTier, User};
use laravel::auth::ResetPasswordEmail;
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::rate_limit::TooManyAttempts;
use laravel::testing::prelude::*;
use laravel::{mail, storage, url, workflow};

fn sample_png() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00, 0x00, 0x01]);
    bytes
}

#[laravel::test]
async fn organizer_can_void_paid_order_restoring_capped_inventory_and_revoking_door_access(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = User::factory().create().await?;
    let intruder = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(5)
        .create()
        .await?;

    // Reserve and approve 2 tickets (remaining goes 5 -> 3).
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Hafiz",
            "buyer_email": "hafiz@example.my",
            "quantity": 2,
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

    let ticket = Ticket::first_where(Ticket::order_id.eq(order.id))
        .await?
        .expect("ticket minted");
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 3);

    // Guests redirect to login; non-owners get 403.
    app.post(format!("/dashboard/orders/{}/void", order.reference))
        .form([("void_reason", "Unauthorised attempt")])
        .await
        .assert_redirect_to("/login");

    app.post(format!("/dashboard/orders/{}/void", order.reference))
        .acting_as(&intruder)
        .form([("void_reason", "Intruder attempt")])
        .await
        .assert_forbidden();

    // Simulate tier remaining already at 4 to prove void caps remaining at capacity (5).
    let mut tier_to_cap = TicketTier::find_or_fail(tier.id).await?;
    update!(tier_to_cap { remaining: 4_i32 }).await?;

    // Owner voids the paid order with a trimmed reason.
    app.post(format!("/dashboard/orders/{}/void", order.reference))
        .acting_as(&owner)
        .form([("void_reason", "  Refund requested by buyer  ")])
        .await
        .assert_redirect();

    let voided = Order::find_or_fail(order.id).await?;
    assert_eq!(voided.status, OrderStatus::Voided);
    assert!(voided.voided_at.is_some());
    assert_eq!(voided.void_reason.as_deref(), Some("Refund requested by buyer"));
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 5);

    // Re-approving a voided order must NOT re-mark it as paid.
    app.post(format!("/dashboard/orders/{}/approve", order.reference))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Voided);

    // Door scanner blocks BOTH the signed TK1.* QR token and manual TKT-* Name Lookup code.
    let signed_check_in = url::temporary_signed_route(check_ins::store, 24.hours(), &event)?;

    let qr_scan = app
        .post(&signed_check_in)
        .json(json!({ "payload": ticket.qr_payload }))
        .await;
    qr_scan.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
    let qr_json: serde_json::Value = serde_json::from_slice(qr_scan.bytes()).expect("valid json");
    assert_eq!(qr_json["outcome"], "order_voided");
    assert!(
        qr_json["reason"]
            .as_str()
            .is_some_and(|r| r.to_lowercase().contains("voided"))
    );

    let code_scan = app.post(&signed_check_in).json(json!({ "payload": ticket.code })).await;
    code_scan.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
    let code_json: serde_json::Value = serde_json::from_slice(code_scan.bytes()).expect("valid json");
    assert_eq!(code_json["outcome"], "order_voided");
    assert!(
        code_json["reason"]
            .as_str()
            .is_some_and(|r| r.to_lowercase().contains("voided"))
    );

    assert!(Ticket::find_or_fail(ticket.id).await?.checked_in_at.is_none());

    // Scanner page marks the voided attendee clearly.
    let scanner_page = app
        .get(format!("/events/{}/scanner", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    scanner_page.component("Events/Scanner");
    let attendees = scanner_page
        .prop("attendees")
        .and_then(|v| v.as_array())
        .expect("attendees array");
    assert!(attendees.iter().any(|a| a["is_voided"] == json!(true)));

    // Pending orders cannot be voided via the void action.
    let pending = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        status: OrderStatus::Pending,
    })
    .await?;
    app.post(format!("/dashboard/orders/{}/void", pending.reference))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(Order::find_or_fail(pending.id).await?.status, OrderStatus::Pending);

    // Late webhook for a voided order returns needs_refund without flipping status.
    let webhook_outcome = app::actions::orders::process_payment_webhook(
        "toyyibpay",
        "late-voided-key-1",
        &order.reference,
        "paid",
        "TP-LATE-1",
        "{}",
    )
    .await?;
    assert_eq!(webhook_outcome, app::actions::orders::WebhookOutcome::NeedsRefund);
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Voided);

    Ok(())
}

#[laravel::test]
async fn organizer_can_issue_comp_tickets_with_qr_email_and_capacity_guard(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let owner = User::factory().create().await?;
    let intruder = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        title: "Sponsor Gala".to_owned(),
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(3)
        .create()
        .await?;

    // Guests redirect to login; non-owners get 403.
    app.post(format!("/dashboard/events/{}/comp-orders", event.slug))
        .form([
            ("ticket_tier_id", tier.id.to_string()),
            ("attendee_name", "VIP Guest".to_owned()),
            ("attendee_email", "vip@example.my".to_owned()),
            ("quantity", "1".to_owned()),
        ])
        .await
        .assert_redirect_to("/login");

    app.post(format!("/dashboard/events/{}/comp-orders", event.slug))
        .acting_as(&intruder)
        .form([
            ("ticket_tier_id", tier.id.to_string()),
            ("attendee_name", "VIP Guest".to_owned()),
            ("attendee_email", "vip@example.my".to_owned()),
            ("quantity", "1".to_owned()),
        ])
        .await
        .assert_forbidden();

    // Requesting more tickets than remaining fails validation.
    app.post(format!("/dashboard/events/{}/comp-orders", event.slug))
        .acting_as(&owner)
        .from(&format!("/dashboard/events/{}", event.slug))
        .form([
            ("ticket_tier_id", tier.id.to_string()),
            ("attendee_name", "Overbooked Guest".to_owned()),
            ("attendee_email", "over@example.my".to_owned()),
            ("quantity", "4".to_owned()),
        ])
        .await
        .assert_redirect_back_with_errors(&["quantity"]);
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 3);
    mail.assert_nothing_sent();

    // Valid comp order mints signed QR passes, records comp metadata, decrements remaining, and sends email + .ics.
    app.post(format!("/dashboard/events/{}/comp-orders", event.slug))
        .acting_as(&owner)
        .form([
            ("ticket_tier_id", tier.id.to_string()),
            ("attendee_name", "Datuk Speaker".to_owned()),
            ("attendee_email", "Speaker@Example.MY".to_owned()),
            ("quantity", "2".to_owned()),
        ])
        .await
        .assert_redirect();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("comp order created");
    assert_eq!(order.status, OrderStatus::Paid);
    assert!(order.is_comp);
    assert_eq!(order.unit_price_sen, 0);
    assert_eq!(order.total_sen, 0);
    assert_eq!(order.payment_provider.as_deref(), Some("comp"));
    assert_eq!(order.buyer_email, "speaker@example.my");
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 1);

    let tickets = Ticket::query().filter(Ticket::order_id.eq(order.id)).get().await?;
    assert_eq!(tickets.len(), 2);
    assert!(tickets.iter().all(|t| t.qr_payload.starts_with("TK1.")));

    mail.assert_sent_times::<OrderConfirmation>(1);
    mail.assert_sent_where::<OrderConfirmation>(|sent| {
        sent.has_to("speaker@example.my")
            && sent.attachments().len() == 1
            && sent.attachments()[0].mime_type() == "text/calendar"
    });

    // Comp ticket passes door scanner check-in cleanly.
    let signed_check_in = url::temporary_signed_route(check_ins::store, 24.hours(), &event)?;
    let admitted = app
        .post(&signed_check_in)
        .json(json!({ "payload": tickets[0].qr_payload }))
        .await;
    admitted.assert_ok();
    let admitted_json: serde_json::Value = serde_json::from_slice(admitted.bytes()).expect("valid json");
    assert_eq!(admitted_json["outcome"], "admitted");

    Ok(())
}

#[laravel::test]
async fn manual_qr_receipt_upload_is_private_validated_and_accessible_only_to_buyer_or_organizer(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let _workflows = workflow::fake();

    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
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
            "buyer_name": "Zara",
            "buyer_email": "zara@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("pending manual_qr order");
    let signed_upload_url = url::signed_route(order_receipts::store, &order)?;
    let signed_order_url = url::signed_route(orders::show, &order)?;

    // Unsigned POST to receipt upload is blocked.
    app.post(format!("/orders/{}/receipt", order.reference))
        .form([("receipt_note", "unsigned")])
        .await
        .assert_forbidden();

    // Empty submission (neither note nor image) fails validation.
    app.post(&signed_upload_url)
        .from(&signed_order_url)
        .form([("receipt_note", "   ")])
        .await
        .assert_redirect_back_with_errors(&["receipt_note"]);

    // SVG polyglot disguised as PNG is rejected.
    let svg_payload = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>".to_vec();
    app.post(&signed_upload_url)
        .from(&signed_order_url)
        .attach("receipt_image", Attachment::from_data(svg_payload, "receipt.png"))
        .await
        .assert_redirect_back_with_errors(&["receipt_image"]);
    assert!(Order::find_or_fail(order.id).await?.receipt_image_path.is_none());

    // Valid PNG receipt + reference note succeeds and stores privately under receipts/.
    let png = sample_png();
    app.post(&signed_upload_url)
        .from(&signed_order_url)
        .attach("receipt_image", Attachment::from_data(png.clone(), "maybank.png"))
        .form([("receipt_note", "  MBB-20261219-9988  ")])
        .await
        .assert_redirect();

    let updated = Order::find_or_fail(order.id).await?;
    assert_eq!(updated.receipt_note.as_deref(), Some("MBB-20261219-9988"));
    let receipt_path = updated.receipt_image_path.clone().expect("receipt image stored");
    assert!(receipt_path.starts_with("receipts/") && receipt_path.ends_with(".png"));
    disk.assert_exists(&receipt_path).await;

    // Public /media/receipts/... MUST return 404.
    app.get(format!("/media/{receipt_path}")).await.assert_not_found();

    // Unauthenticated unsigned access and non-owner access to receipt-image return 403.
    let private_path = format!("/orders/{}/receipt-image", updated.reference);
    app.get(&private_path).await.assert_forbidden();
    app.get(&private_path).acting_as(&stranger).await.assert_forbidden();

    // Signed buyer URL succeeds with strict private/nosniff headers.
    let signed_image_url = url::signed_route(order_receipts::show, &updated)?;
    let buyer_res = app.get(&signed_image_url).await;
    buyer_res
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store");
    assert_eq!(buyer_res.bytes().as_ref(), png.as_slice());

    // Owning organizer can view without a signed URL.
    let owner_res = app.get(&private_path).acting_as(&owner).await;
    owner_res
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store");

    // Dashboard exposes receipt_note and receipt_image_url to organizer.
    let dashboard_page = app
        .get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    let order_rows = dashboard_page
        .prop("orders")
        .and_then(|v| v.as_array())
        .expect("orders prop");
    let row = order_rows
        .iter()
        .find(|o| o["reference"] == json!(updated.reference))
        .expect("order row present");
    assert_eq!(row["receipt_note"], json!("MBB-20261219-9988"));
    assert_eq!(row["receipt_image_url"], json!(private_path));

    // Once order is paid, receipt upload is rejected with 404.
    app.post(format!("/dashboard/orders/{}/approve", updated.reference))
        .acting_as(&owner)
        .await
        .assert_redirect();
    app.post(&signed_upload_url)
        .form([("receipt_note", "late note")])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn organizers_can_request_and_complete_password_reset_safely(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.get("/forgot-password")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/ForgotPassword");

    // Unknown email yields identical status flash and sends nothing (anti-enumeration).
    let unknown_page = app
        .post("/forgot-password")
        .form([("email", "ghost@example.my")])
        .follow_redirects()
        .await
        .assert_inertia();
    unknown_page.component("Auth/ForgotPassword");
    assert_eq!(
        unknown_page.prop("status"),
        Some(&json!(passwords::FORGOT_PASSWORD_STATUS))
    );
    assert!(mail.queued::<ResetPasswordEmail>().is_empty());

    // Known email yields the exact same status flash and queues an encrypted reset email.
    let known_page = app
        .post("/forgot-password")
        .form([("email", user.email.to_uppercase())])
        .follow_redirects()
        .await
        .assert_inertia();
    known_page.component("Auth/ForgotPassword");
    assert_eq!(
        known_page.prop("status"),
        Some(&json!(passwords::FORGOT_PASSWORD_STATUS))
    );

    let emails = mail.queued::<ResetPasswordEmail>();
    assert_eq!(emails.len(), 1);
    let token = emails[0].mailable().token.clone();

    // Reset page validates token without consuming it.
    let valid_reset_page = app
        .get(format!("/reset-password/{token}?email={}", user.email))
        .await
        .assert_ok()
        .assert_inertia();
    valid_reset_page.component("Auth/ResetPassword");
    assert_eq!(valid_reset_page.prop("tokenValid"), Some(&json!(true)));

    // Invalid token marks page invalid and fails submission on email field.
    let invalid_reset_page = app
        .get(format!("/reset-password/bad-token?email={}", user.email))
        .await
        .assert_ok()
        .assert_inertia();
    invalid_reset_page.component("Auth/ResetPassword");
    assert_eq!(invalid_reset_page.prop("tokenValid"), Some(&json!(false)));

    app.post("/reset-password")
        .from(&format!("/reset-password/bad-token?email={}", user.email))
        .form([
            ("token", "bad-token"),
            ("email", user.email.as_str()),
            ("password", "Str0ng!NewPass#2026"),
            ("password_confirmation", "Str0ng!NewPass#2026"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    // Valid token resets password and redirects to /login.
    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "Str0ng!NewPass#2026"),
            ("password_confirmation", "Str0ng!NewPass#2026"),
        ])
        .await
        .assert_redirect_to("/login");

    // Reusing the consumed token fails.
    app.post("/reset-password")
        .from(&format!("/reset-password/{token}?email={}", user.email))
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "An0ther!Pass#2026"),
            ("password_confirmation", "An0ther!Pass#2026"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    // Old password fails; new password succeeds.
    app.post("/login")
        .from("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "Str0ng!NewPass#2026")])
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}

#[laravel::test]
async fn forgot_password_is_rate_limited(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    for _ in 0..5 {
        app.post("/forgot-password")
            .form([("email", "nobody@example.my")])
            .await
            .assert_redirect_to(route!(passwords::show_forgot_password)?);
    }

    app.post("/forgot-password")
        .form([("email", "nobody@example.my")])
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS)
        .assert_header("x-ratelimit-remaining", "0")
        .assert_error::<TooManyAttempts>();

    assert!(mail.queued::<ResetPasswordEmail>().is_empty());

    Ok(())
}

#[laravel::test]
async fn expired_password_reset_token_is_rejected(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect_to(route!(passwords::show_forgot_password)?);

    let emails = mail.queued::<ResetPasswordEmail>();
    assert_eq!(emails.len(), 1);
    let token = emails[0].mailable().token.clone();

    app.travel(61.minutes());

    app.post("/reset-password")
        .from(&format!("/reset-password/{token}?email={}", user.email))
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "Str0ng!NewPass#2026"),
            ("password_confirmation", "Str0ng!NewPass#2026"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    Ok(())
}
