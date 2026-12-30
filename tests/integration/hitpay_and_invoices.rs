use app::http::handlers::{hitpay_checkouts, order_invoices};
use app::mail::OrderConfirmation;
use app::models::{Event, Order, OrderAddon, OrderStatus, Ticket, TicketTier, User};
use app::services::hitpay;
use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::{mail, url, workflow};

#[laravel::test]
async fn organizer_can_save_and_clear_encrypted_hitpay_credentials_without_leaking_secrets(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let secret_key = "hp_live_super_secret_api_key_999";
    let secret_salt = "hp_webhook_salt_super_secret_888";

    app.put("/dashboard/payment-settings")
        .acting_as(&owner)
        .json(json!({
            "default_payment_provider": "hitpay",
            "hitpay_api_key": secret_key,
            "hitpay_webhook_salt": secret_salt,
            "hitpay_sandbox": true,
        }))
        .await
        .assert_redirect();

    let reloaded = User::find_or_fail(owner.id).await?;
    assert_eq!(reloaded.default_payment_provider, "hitpay");
    assert_eq!(reloaded.hitpay_api_key.as_deref().map(String::as_str), Some(secret_key));
    assert_eq!(
        reloaded.hitpay_webhook_salt.as_deref().map(String::as_str),
        Some(secret_salt)
    );
    assert!(reloaded.hitpay_sandbox);

    // Ensure raw secrets never leak in serialized user or Inertia dashboard props.
    let serialized = serde_json::to_string(&reloaded)?;
    assert!(!serialized.contains(secret_key));
    assert!(!serialized.contains(secret_salt));

    let dash = app.get("/dashboard").acting_as(&reloaded).await;
    dash.assert_ok();
    let page = dash.assert_inertia();
    let settings = page.prop("paymentSettings").expect("paymentSettings prop");
    assert_eq!(settings["hasHitpayApiKey"], json!(true));
    assert_eq!(settings["hasHitpayWebhookSalt"], json!(true));
    assert_eq!(settings["hitpaySandbox"], json!(true));
    assert!(!settings.to_string().contains(secret_key));
    assert!(!settings.to_string().contains(secret_salt));

    // Clear saved credentials.
    app.put("/dashboard/payment-settings")
        .acting_as(&reloaded)
        .json(json!({
            "default_payment_provider": "hitpay",
            "clear_hitpay_api_key": true,
            "clear_hitpay_webhook_salt": true,
            "hitpay_sandbox": false,
        }))
        .await
        .assert_redirect();

    let cleared = User::find_or_fail(owner.id).await?;
    assert!(cleared.hitpay_api_key.is_none());
    assert!(cleared.hitpay_webhook_salt.is_none());
    assert!(!cleared.hitpay_sandbox);

    Ok(())
}

#[laravel::test]
async fn hitpay_checkout_creates_payment_request_for_decimal_and_zero_decimal_currencies(
    app: Application,
) -> laravel::Result<()> {
    let owner = create!(User::factory() {
        default_payment_provider: "hitpay".to_owned(),
        hitpay_api_key: Some("hp_sandbox_api_key".to_owned()),
        hitpay_webhook_salt: Some("hp_sandbox_salt".to_owned()),
        hitpay_sandbox: true,
    })
    .await?;

    // 1. Multi-currency SGD order (2-decimal).
    let event_sgd = create!(Event::factory().owned_by(&owner) {
        title: "SG Rust Summit".to_owned(),
        currency: "SGD".to_owned(),
        is_free: false,
        payment_provider: "hitpay".to_owned(),
        published: true,
    })
    .await?;
    let tier_sgd = create!(TicketTier::factory().for_(TicketTier::event, &event_sgd) {
        name: "Standard".to_owned(),
        price_sen: 4950_i64,
        capacity: 20,
        remaining: 19,
    })
    .await?;
    let order_sgd = create!(Order::factory() {
        event: &event_sgd,
        ticket_tier: &tier_sgd,
        unit_price_sen: 4950_i64,
        total_sen: 9900_i64,
        quantity: 2_i32,
        status: OrderStatus::Pending,
    })
    .await?;

    let checkout_url = url::signed_route(hitpay_checkouts::store, &order_sgd)?;
    {
        let http = client::fake().with(
            "api.sandbox.hit-pay.com/v1/payment-requests",
            json!({
                "id": "pr_sgd_001",
                "url": "https://securecheckout.sandbox.hit-pay.com/payment-request/pr_sgd_001",
            }),
        );

        let res = app.post(&checkout_url).header("x-inertia", "true").await;
        res.assert_status(409);
        assert_eq!(
            res.header("x-inertia-location"),
            Some("https://securecheckout.sandbox.hit-pay.com/payment-request/pr_sgd_001")
        );

        http.assert_sent(|req| {
            let body = String::from_utf8_lossy(req.body());
            req.url().contains("api.sandbox.hit-pay.com/v1/payment-requests")
                && req.has_header("x-business-api-key", "hp_sandbox_api_key")
                && req.has_header("x-requested-with", "XMLHttpRequest")
                && body.contains("amount=99.00")
                && body.contains("currency=SGD")
                && body.contains("allow_repeated_payments=false")
                && !body.contains("webhook=")
        });
    }

    assert_eq!(
        Order::find_or_fail(order_sgd.id).await?.gateway_bill_id.as_deref(),
        Some("pr_sgd_001")
    );

    // 2. Zero-decimal JPY order.
    let event_jpy = create!(Event::factory().owned_by(&owner) {
        title: "Tokyo Rust Night".to_owned(),
        currency: "JPY".to_owned(),
        is_free: false,
        payment_provider: "hitpay".to_owned(),
        published: true,
    })
    .await?;
    let tier_jpy = create!(TicketTier::factory().for_(TicketTier::event, &event_jpy) {
        price_sen: 3500_i64,
        capacity: 10,
        remaining: 9,
    })
    .await?;
    let order_jpy = create!(Order::factory() {
        event: &event_jpy,
        ticket_tier: &tier_jpy,
        unit_price_sen: 3500_i64,
        total_sen: 3500_i64,
        quantity: 1_i32,
        status: OrderStatus::Pending,
    })
    .await?;

    let jpy_checkout_url = url::signed_route(hitpay_checkouts::store, &order_jpy)?;
    {
        let http = client::fake().with(
            "api.sandbox.hit-pay.com/v1/payment-requests",
            json!({
                "id": "pr_jpy_002",
                "url": "https://securecheckout.sandbox.hit-pay.com/payment-request/pr_jpy_002",
            }),
        );
        let res = app.post(&jpy_checkout_url).header("x-inertia", "true").await;
        res.assert_status(409);
        http.assert_sent(|req| {
            let body = String::from_utf8_lossy(req.body());
            body.contains("amount=3500") && body.contains("currency=JPY")
        });
    }

    Ok(())
}

#[laravel::test]
async fn hitpay_webhook_verifies_hmac_validates_amount_currency_replays_and_handles_late_refunds(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let mails = mail::fake();
    let salt = "hp_wh_salt_verified_test_12345";

    let owner = create!(User::factory() {
        default_payment_provider: "hitpay".to_owned(),
        hitpay_api_key: Some("hp_api_key_test".to_owned()),
        hitpay_webhook_salt: Some(salt.to_owned()),
        hitpay_sandbox: true,
    })
    .await?;

    let event = create!(Event::factory().owned_by(&owner) {
        title: "KL Fintech Conf".to_owned(),
        currency: "MYR".to_owned(),
        is_free: false,
        payment_provider: "hitpay".to_owned(),
        published: true,
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        price_sen: 5000_i64,
        capacity: 10,
        remaining: 8,
    })
    .await?;
    let order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        unit_price_sen: 5000_i64,
        total_sen: 10000_i64,
        quantity: 2_i32,
        status: OrderStatus::Pending,
        gateway_bill_id: Some("pr_abc_123".to_owned()),
    })
    .await?;

    let valid_payload = serde_json::to_vec(&json!({
        "id": "pr_abc_123",
        "reference_number": order.reference,
        "status": "completed",
        "amount": "100.00",
        "currency": "MYR",
        "payments": [{ "id": "pay_001", "status": "succeeded" }],
    }))?;
    let valid_sig = hitpay::sign_webhook_payload(salt, &valid_payload).expect("signed");

    // Missing or invalid signature -> 401.
    app.post("/api/webhooks/hitpay/checkout")
        .header("content-type", "application/json")
        .body(valid_payload.clone())
        .await
        .assert_unauthorized();

    app.post("/api/webhooks/hitpay/checkout")
        .header("content-type", "application/json")
        .header("hitpay-signature", "deadbeef")
        .body(valid_payload.clone())
        .await
        .assert_unauthorized();

    // Non-completed status is ignored with 200.
    let pending_payload = serde_json::to_vec(&json!({
        "id": "pr_abc_123",
        "reference_number": order.reference,
        "status": "pending",
        "amount": "100.00",
        "currency": "MYR",
    }))?;
    let pending_sig = hitpay::sign_webhook_payload(salt, &pending_payload).expect("signed");
    let ignored_res = app
        .post("/api/webhooks/hitpay/checkout")
        .header("content-type", "application/json")
        .header("hitpay-signature", pending_sig)
        .body(pending_payload)
        .await;
    ignored_res.assert_ok();
    assert_eq!(ignored_res.json()["outcome"], json!("ignored"));

    // Currency mismatch -> 422.
    let wrong_currency = serde_json::to_vec(&json!({
        "id": "pr_abc_123",
        "reference_number": order.reference,
        "status": "completed",
        "amount": "100.00",
        "currency": "SGD",
    }))?;
    let wrong_curr_sig = hitpay::sign_webhook_payload(salt, &wrong_currency).expect("signed");
    app.post("/api/webhooks/hitpay/checkout")
        .header("content-type", "application/json")
        .header("hitpay-signature", wrong_curr_sig)
        .body(wrong_currency)
        .await
        .assert_unprocessable();

    // Amount mismatch -> 422.
    let wrong_amount = serde_json::to_vec(&json!({
        "id": "pr_abc_123",
        "reference_number": order.reference,
        "status": "completed",
        "amount": "99.00",
        "currency": "MYR",
    }))?;
    let wrong_amt_sig = hitpay::sign_webhook_payload(salt, &wrong_amount).expect("signed");
    app.post("/api/webhooks/hitpay/checkout")
        .header("content-type", "application/json")
        .header("hitpay-signature", wrong_amt_sig)
        .body(wrong_amount)
        .await
        .assert_unprocessable();

    // Provider mismatch -> 422.
    let other_event = create!(Event::factory().owned_by(&owner) {
        payment_provider: "billplz".to_owned(),
        currency: "MYR".to_owned(),
    })
    .await?;
    let other_tier = create!(TicketTier::factory().for_(TicketTier::event, &other_event) {
        price_sen: 5000_i64,
    })
    .await?;
    let other_order = create!(Order::factory() {
        event: &other_event,
        ticket_tier: &other_tier,
        total_sen: 5000_i64,
        status: OrderStatus::Pending,
    })
    .await?;
    let mismatch_payload = serde_json::to_vec(&json!({
        "id": "pr_other",
        "reference_number": other_order.reference,
        "status": "completed",
        "amount": "50.00",
        "currency": "MYR",
    }))?;
    let mismatch_sig = hitpay::sign_webhook_payload(salt, &mismatch_payload).expect("signed");
    app.post("/api/webhooks/hitpay/checkout")
        .header("content-type", "application/json")
        .header("hitpay-signature", mismatch_sig)
        .body(mismatch_payload)
        .await
        .assert_unprocessable();

    // Valid completed webhook settles order, mints 2 tickets, sends OrderConfirmation with invoice_url.
    let ok_res = app
        .post("/api/webhooks/hitpay/checkout")
        .header("content-type", "application/json")
        .header("hitpay-signature", &valid_sig)
        .header("hitpay-event-type", "completed")
        .body(valid_payload.clone())
        .await;
    ok_res.assert_ok();
    assert_eq!(ok_res.json()["outcome"], json!("processed"));

    let settled = Order::find_or_fail(order.id).await?;
    assert_eq!(settled.status, OrderStatus::Paid);
    assert_eq!(settled.payment_provider.as_deref(), Some("hitpay"));
    assert_eq!(settled.payment_ref.as_deref(), Some("pay_001"));
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 2);
    mails.assert_sent_times::<OrderConfirmation>(1);
    mails.assert_sent_where::<OrderConfirmation>(|sent| sent.mailable().invoice_url.contains("/invoice.pdf"));

    // Duplicate replay is idempotent.
    let replay = app
        .post("/api/webhooks/hitpay/checkout")
        .header("content-type", "application/json")
        .header("hitpay-signature", &valid_sig)
        .header("hitpay-event-type", "completed")
        .body(valid_payload)
        .await;
    replay.assert_ok();
    assert_eq!(replay.json()["outcome"], json!("duplicate"));
    mails.assert_sent_times::<OrderConfirmation>(1);

    // Late payment after hold expired and tier sold out flags needs_refund.
    let mut tier_zero = tier;
    update!(tier_zero { remaining: 0_i32 }).await?;
    let late_order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier_zero,
        unit_price_sen: 5000_i64,
        total_sen: 5000_i64,
        quantity: 1_i32,
        status: OrderStatus::Expired,
        hold_expires_at: laravel::now().minus(1.hours()).timestamp(),
        gateway_bill_id: Some("pr_late_999".to_owned()),
    })
    .await?;
    let late_payload = serde_json::to_vec(&json!({
        "id": "pr_late_999",
        "reference_number": late_order.reference,
        "status": "completed",
        "amount": "50.00",
        "currency": "MYR",
        "payments": [{ "id": "pay_late_999", "status": "succeeded" }],
    }))?;
    let late_sig = hitpay::sign_webhook_payload(salt, &late_payload).expect("signed");
    let late_res = app
        .post("/api/webhooks/hitpay/checkout")
        .header("content-type", "application/json")
        .header("hitpay-signature", late_sig)
        .body(late_payload)
        .await;
    late_res.assert_ok();
    assert_eq!(late_res.json()["outcome"], json!("needs_refund"));
    let late_reloaded = Order::find_or_fail(late_order.id).await?;
    assert!(late_reloaded.needs_refund_at.is_some());
    assert_eq!(late_reloaded.needs_refund_ref.as_deref(), Some("pay_late_999"));

    Ok(())
}

#[laravel::test]
async fn pdf_invoice_enforces_access_and_embeds_issuer_tax_details_and_totals(app: Application) -> laravel::Result<()> {
    let owner = create!(User::factory() {
        name: "Penang Rust Guild".to_owned(),
        billing_entity_name: Some("Penang Rust Sdn. Bhd.".to_owned()),
        billing_tax_id: Some("SST-W10-2026-0042".to_owned()),
        billing_address: Some("Suite 8, Beach Street, George Town".to_owned()),
        invoice_prefix: Some("PRG".to_owned()),
    })
    .await?;
    let stranger = User::factory().create().await?;

    let event = create!(Event::factory().owned_by(&owner) {
        title: "Penang Systems Conf".to_owned(),
        currency: "MYR".to_owned(),
        published: true,
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "VIP Pass".to_owned(),
        price_sen: 12000_i64,
    })
    .await?;

    let unpaid_order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        status: OrderStatus::Pending,
    })
    .await?;

    let paid_order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        buyer_name: "Aina Rahman".to_owned(),
        buyer_email: "aina@company.my".to_owned(),
        quantity: 2_i32,
        unit_price_sen: 12000_i64,
        addons_total_sen: 3000_i64,
        discount_sen: 2000_i64,
        promo_code: Some("EARLY20".to_owned()),
        total_sen: 25000_i64,
        status: OrderStatus::Paid,
        paid_at: Some(laravel::now().timestamp()),
        payment_provider: Some("hitpay".to_owned()),
        payment_ref: Some("pay_inv_001".to_owned()),
    })
    .await?;
    create!(OrderAddon {
        order_id: paid_order.id,
        event_addon_id: None::<i64>,
        addon_name: "Conference T-Shirt".to_owned(),
        unit_price_sen: 3000_i64,
        quantity: 1_i32,
        total_sen: 3000_i64,
    })
    .await?;

    // Unsigned guest -> 403, wrong organizer -> 403, unpaid order -> 404.
    app.get(format!("/orders/{}/invoice.pdf", paid_order.reference))
        .await
        .assert_status(403);
    app.get(format!("/orders/{}/invoice.pdf", paid_order.reference))
        .acting_as(&stranger)
        .await
        .assert_status(403);
    app.get(format!("/orders/{}/invoice.pdf", unpaid_order.reference))
        .acting_as(&owner)
        .await
        .assert_not_found();

    // Signed buyer link returns valid PDF 1.4 with billing entity, tax ID, prefix, and totals.
    let signed_url = url::signed_route(order_invoices::show, &paid_order)?;
    let buyer_res = app.get(&signed_url).await;
    buyer_res.assert_ok();
    assert_eq!(buyer_res.header("content-type"), Some("application/pdf"));
    assert_eq!(buyer_res.header("x-content-type-options"), Some("nosniff"));
    let disp = buyer_res.header("content-disposition").unwrap_or_default();
    assert!(disp.contains(&format!("PRG-{}.pdf", paid_order.reference)));

    let bytes = buyer_res.bytes();
    assert!(bytes.starts_with(b"%PDF-1.4\n"));
    assert!(bytes.ends_with(b"%%EOF\n"));
    let body_text = String::from_utf8_lossy(bytes);
    assert!(body_text.contains("TAX INVOICE / RECEIPT"));
    assert!(body_text.contains("Penang Rust Sdn. Bhd."));
    assert!(body_text.contains("SST-W10-2026-0042"));
    assert!(body_text.contains(&format!("PRG-{}", paid_order.reference)));
    assert!(body_text.contains("MYR 250.00"));
    assert!(body_text.contains("Conference T-Shirt"));
    assert!(body_text.contains("EARLY20"));

    // Owning organizer can download unsigned.
    app.get(format!("/orders/{}/invoice.pdf", paid_order.reference))
        .acting_as(&owner)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn account_billing_profile_validates_and_persists_invoice_prefix(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    for bad_prefix in ["A", "TOO-LONG-PREFIX-123", "BAD_CHAR", "-LEAD", "TRAIL-"] {
        app.put("/dashboard/account/profile")
            .acting_as(&owner)
            .json(json!({
                "name": owner.name,
                "email": owner.email,
                "invoice_prefix": bad_prefix,
            }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["invoice_prefix"]);
    }

    app.put("/dashboard/account/profile")
        .acting_as(&owner)
        .json(json!({
            "name": owner.name,
            "email": owner.email,
            "billing_entity_name": "Acme Events Ltd",
            "billing_tax_id": "UEN-202612345K",
            "billing_address": "10 Anson Road, Singapore",
            "invoice_prefix": "acm-26",
        }))
        .await
        .assert_redirect();

    let updated = User::find_or_fail(owner.id).await?;
    assert_eq!(updated.billing_entity_name.as_deref(), Some("Acme Events Ltd"));
    assert_eq!(updated.billing_tax_id.as_deref(), Some("UEN-202612345K"));
    assert_eq!(updated.billing_address.as_deref(), Some("10 Anson Road, Singapore"));
    assert_eq!(updated.invoice_prefix.as_deref(), Some("ACM-26"));

    Ok(())
}

#[laravel::test]
async fn pdf_invoice_localizes_labels_and_formats_timestamp_in_event_timezone(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        title: "Simposium Sistem KL".to_owned(),
        currency: "MYR".to_owned(),
        timezone: "Asia/Kuala_Lumpur".to_owned(),
        published: true,
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "Pas Umum".to_owned(),
        price_sen: 8000_i64,
    })
    .await?;
    let paid_order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        buyer_name: "Siti Aminah".to_owned(),
        buyer_email: "siti@example.my".to_owned(),
        quantity: 1_i32,
        unit_price_sen: 8000_i64,
        total_sen: 8000_i64,
        status: OrderStatus::Paid,
        paid_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let signed_url = url::signed_route(order_invoices::show, &paid_order)?;
    let res = app.get(&signed_url).header("accept-language", "ms-MY,ms;q=0.9").await;
    res.assert_ok();
    assert_eq!(res.header("content-type"), Some("application/pdf"));

    let body = String::from_utf8_lossy(res.bytes());
    assert!(body.contains("RESIT RASMI"));
    assert!(body.contains("DIBAYAR"));
    assert!(body.contains("JUMLAH DIBAYAR"));
    assert!(body.contains("Asia/Kuala_Lumpur"));

    Ok(())
}
