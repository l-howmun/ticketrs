use app::models::{Event, Order, OrderStatus, Ticket, TicketTier, User};
use app::services::billplz;
use app::services::toyyibpay;
use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::{mail, url, workflow};

const TOYYIBPAY_SECRET: &str = "toyyib-test-secret-000000000000";
const TOYYIBPAY_CATEGORY: &str = "cat-0001";
const BILLPLZ_API_KEY: &str = "billplz-test-api-000000000000";
const BILLPLZ_COLLECTION: &str = "col-0001";
const BILLPLZ_XSIG: &str = "billplz-xsig-test-000000000000";

fn form_encode(fields: &[(&str, &str)]) -> String {
    fields
        .iter()
        .map(|(k, v)| {
            let mut out = String::new();
            for byte in v.bytes() {
                if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
                    out.push(byte as char);
                } else if byte == b' ' {
                    out.push('+');
                } else {
                    out.push_str(&format!("%{byte:02X}"));
                }
            }
            format!("{k}={out}")
        })
        .collect::<Vec<_>>()
        .join("&")
}

#[test]
fn toyyibpay_amount_parser_and_billplz_signature_verifier_work_exactly() {
    assert_eq!(toyyibpay::parse_rm_to_sen("50.00"), Some(5000));
    assert_eq!(toyyibpay::parse_rm_to_sen("50"), Some(5000));
    assert_eq!(toyyibpay::parse_rm_to_sen("50.5"), Some(5050));
    assert_eq!(toyyibpay::parse_rm_to_sen("0.05"), Some(5));
    assert_eq!(toyyibpay::parse_rm_to_sen("-1.00"), None);
    assert_eq!(toyyibpay::parse_rm_to_sen("12.345"), None);
    assert_eq!(toyyibpay::parse_rm_to_sen("abc"), None);

    let pairs = vec![
        ("paid".to_owned(), "true".to_owned()),
        ("id".to_owned(), "bill123".to_owned()),
        ("amount".to_owned(), "3500".to_owned()),
        ("reference_1".to_owned(), "TK-ORDER1".to_owned()),
    ];
    let sig = billplz::sign_x_signature(BILLPLZ_XSIG, &pairs).expect("signature generated");
    assert!(billplz::verify_x_signature(BILLPLZ_XSIG, &pairs, &sig));
    assert!(!billplz::verify_x_signature("wrong-key", &pairs, &sig));
    assert!(!billplz::verify_x_signature(BILLPLZ_XSIG, &pairs, "0000"));
}

#[laravel::test]
async fn organizer_can_save_and_clear_local_gateway_credentials_without_leaking_secrets(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    app.put("/dashboard/payment-settings")
        .acting_as(&owner)
        .json(json!({
            "default_payment_provider": "toyyibpay",
            "payment_instructions": "Pay via FPX",
            "toyyibpay_secret_key": TOYYIBPAY_SECRET,
            "toyyibpay_category_code": TOYYIBPAY_CATEGORY,
            "toyyibpay_sandbox": true,
            "billplz_api_key": BILLPLZ_API_KEY,
            "billplz_collection_id": BILLPLZ_COLLECTION,
            "billplz_x_signature_key": BILLPLZ_XSIG,
            "billplz_sandbox": true,
        }))
        .await
        .assert_redirect();

    let reloaded = User::find_or_fail(owner.id).await?;
    assert_eq!(
        reloaded.toyyibpay_secret_key.as_deref().map(String::as_str),
        Some(TOYYIBPAY_SECRET)
    );
    assert_eq!(
        reloaded.billplz_api_key.as_deref().map(String::as_str),
        Some(BILLPLZ_API_KEY)
    );
    assert_eq!(
        reloaded.billplz_x_signature_key.as_deref().map(String::as_str),
        Some(BILLPLZ_XSIG)
    );

    let dash = app.get("/dashboard").acting_as(&reloaded).await;
    dash.assert_ok();
    let html = dash.text();
    assert!(!html.contains(TOYYIBPAY_SECRET));
    assert!(!html.contains(BILLPLZ_API_KEY));
    assert!(!html.contains(BILLPLZ_XSIG));

    let page = dash.assert_inertia();
    let settings = page.prop("paymentSettings").expect("paymentSettings prop");
    assert_eq!(settings["hasToyyibpaySecretKey"], json!(true));
    assert_eq!(settings["toyyibpayCategoryCode"], json!(TOYYIBPAY_CATEGORY));
    assert_eq!(settings["toyyibpaySandbox"], json!(true));
    assert_eq!(settings["hasBillplzApiKey"], json!(true));
    assert_eq!(settings["billplzCollectionId"], json!(BILLPLZ_COLLECTION));
    assert_eq!(settings["hasBillplzXSignatureKey"], json!(true));
    assert_eq!(settings["billplzSandbox"], json!(true));

    // Clearing removes secrets cleanly.
    app.put("/dashboard/payment-settings")
        .acting_as(&reloaded)
        .json(json!({
            "default_payment_provider": "manual_qr",
            "clear_toyyibpay_secret_key": true,
            "clear_billplz_api_key": true,
            "clear_billplz_x_signature_key": true,
        }))
        .await
        .assert_redirect();

    let cleared = User::find_or_fail(owner.id).await?;
    assert!(cleared.toyyibpay_secret_key.is_none());
    assert!(cleared.billplz_api_key.is_none());
    assert!(cleared.billplz_x_signature_key.is_none());

    Ok(())
}

#[laravel::test]
async fn toyyibpay_checkout_reuses_bill_verifies_server_to_server_and_settles_once(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = create!(User::factory() {
        toyyibpay_secret_key: Some(TOYYIBPAY_SECRET.to_owned()),
        toyyibpay_category_code: Some(TOYYIBPAY_CATEGORY.to_owned()),
        toyyibpay_sandbox: true,
    })
    .await?;
    let event = create!(Event::factory().owned_by(&owner) {
        title: "Penang FPX Meetup".to_owned(),
        currency: "MYR".to_owned(),
        payment_provider: "toyyibpay".to_owned(),
        published: true,
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;
    let order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        unit_price_sen: 3500_i64,
        total_sen: 3500_i64,
        quantity: 1_i32,
        status: OrderStatus::Pending,
    })
    .await?;

    let checkout_url = url::signed_route(app::http::handlers::toyyibpay_checkouts::store, &order)?;

    // First checkout creates a bill on dev.toyyibpay.com and persists gateway_bill_id.
    {
        let http = client::fake().with(
            "dev.toyyibpay.com/index.php/api/createBill",
            json!([{ "BillCode": "bill-abc123" }]),
        );
        let res = app.post(&checkout_url).header("x-inertia", "true").await;
        res.assert_status(409);
        assert_eq!(
            res.header("x-inertia-location"),
            Some("https://dev.toyyibpay.com/bill-abc123")
        );
        http.assert_sent_count(1);
    }

    assert_eq!(
        Order::find_or_fail(order.id).await?.gateway_bill_id.as_deref(),
        Some("bill-abc123")
    );

    // Second click reuses existing bill without calling createBill again.
    {
        let http = client::fake();
        let res = app.post(&checkout_url).header("x-inertia", "true").await;
        res.assert_status(409);
        assert_eq!(
            res.header("x-inertia-location"),
            Some("https://dev.toyyibpay.com/bill-abc123")
        );
        http.assert_sent_count(0);
    }

    // Bill-code mismatch is rejected 401.
    let bad_body = form_encode(&[
        ("status", "1"),
        ("order_id", &order.reference),
        ("billcode", "bill-evil"),
        ("refno", "INV-999"),
    ]);
    app.post("/api/webhooks/toyyibpay/checkout")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(bad_body)
        .await
        .assert_unauthorized();

    // Unverified/wrong-amount transaction from getBillTransactions is rejected 401.
    let callback_body = form_encode(&[
        ("status", "1"),
        ("order_id", &order.reference),
        ("billcode", "bill-abc123"),
        ("refno", "INV-001"),
    ]);
    {
        let _http = client::fake().with(
            "dev.toyyibpay.com/index.php/api/getBillTransactions",
            json!([{
                "billpaymentStatus": "1",
                "billpaymentInvoiceNo": "INV-001",
                "billpaymentAmount": "10.00",
                "billExternalReferenceNo": order.reference,
            }]),
        );
        app.post("/api/webhooks/toyyibpay/checkout")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(callback_body.clone())
            .await
            .assert_unauthorized();
    }
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);

    // Exact verified transaction settles order and replay returns duplicate.
    {
        let _http = client::fake().with(
            "dev.toyyibpay.com/index.php/api/getBillTransactions",
            json!([{
                "billpaymentStatus": "1",
                "billpaymentInvoiceNo": "INV-001",
                "billpaymentAmount": "35.00",
                "billExternalReferenceNo": order.reference,
            }]),
        );
        let first = app
            .post("/api/webhooks/toyyibpay/checkout")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(callback_body.clone())
            .await;
        first.assert_ok();
        assert_eq!(first.json()["outcome"], json!("processed"));

        let replay = app
            .post("/api/webhooks/toyyibpay/checkout")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(callback_body)
            .await;
        replay.assert_ok();
        assert_eq!(replay.json()["outcome"], json!("duplicate"));
    }

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Paid);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn billplz_checkout_and_signed_callback_enforce_signature_amount_currency_and_idempotency(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    let owner = create!(User::factory() {
        billplz_api_key: Some(BILLPLZ_API_KEY.to_owned()),
        billplz_collection_id: Some(BILLPLZ_COLLECTION.to_owned()),
        billplz_x_signature_key: Some(BILLPLZ_XSIG.to_owned()),
        billplz_sandbox: true,
    })
    .await?;
    let mut event = create!(Event::factory().owned_by(&owner) {
        title: "KL Billplz Summit".to_owned(),
        currency: "MYR".to_owned(),
        payment_provider: "billplz".to_owned(),
        published: true,
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;
    let order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        unit_price_sen: 4500_i64,
        total_sen: 4500_i64,
        quantity: 1_i32,
        status: OrderStatus::Pending,
    })
    .await?;

    let checkout_url = url::signed_route(app::http::handlers::billplz_checkouts::store, &order)?;

    // Non-MYR event refuses redirect and flashes message.
    update!(event {
        currency: "USD".to_owned()
    })
    .await?;
    app.post(&checkout_url)
        .header("x-inertia", "true")
        .await
        .assert_redirect();
    update!(event {
        currency: "MYR".to_owned()
    })
    .await?;

    // Valid MYR checkout creates Billplz bill and redirects.
    {
        let http = client::fake().with(
            "www.billplz-sandbox.com/api/v3/bills",
            json!({
                "id": "bpz-001",
                "url": "https://www.billplz-sandbox.com/bills/bpz-001"
            }),
        );
        let res = app.post(&checkout_url).header("x-inertia", "true").await;
        res.assert_status(409);
        assert_eq!(
            res.header("x-inertia-location"),
            Some("https://www.billplz-sandbox.com/bills/bpz-001")
        );
        http.assert_sent_count(1);
    }

    assert_eq!(
        Order::find_or_fail(order.id).await?.gateway_bill_id.as_deref(),
        Some("bpz-001")
    );

    // Missing or invalid signature fails closed (401).
    let unsigned = form_encode(&[
        ("id", "bpz-001"),
        ("paid", "true"),
        ("paid_amount", "4500"),
        ("reference_1", &order.reference),
    ]);
    app.post("/api/webhooks/billplz/checkout")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(unsigned)
        .await
        .assert_unauthorized();

    // Signed wrong amount returns 422.
    let bad_pairs = vec![
        ("id".to_owned(), "bpz-001".to_owned()),
        ("paid".to_owned(), "true".to_owned()),
        ("paid_amount".to_owned(), "100".to_owned()),
        ("reference_1".to_owned(), order.reference.clone()),
        ("transaction_id".to_owned(), "tx-bad".to_owned()),
    ];
    let bad_sig = billplz::sign_x_signature(BILLPLZ_XSIG, &bad_pairs).expect("sig");
    let bad_body = form_encode(&[
        ("id", "bpz-001"),
        ("paid", "true"),
        ("paid_amount", "100"),
        ("reference_1", &order.reference),
        ("transaction_id", "tx-bad"),
        ("x_signature", &bad_sig),
    ]);
    app.post("/api/webhooks/billplz/checkout")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(bad_body)
        .await
        .assert_unprocessable();

    // Valid signed callback settles once; replay returns duplicate.
    let ok_pairs = vec![
        ("id".to_owned(), "bpz-001".to_owned()),
        ("paid".to_owned(), "true".to_owned()),
        ("paid_amount".to_owned(), "4500".to_owned()),
        ("reference_1".to_owned(), order.reference.clone()),
        ("transaction_id".to_owned(), "tx-ok-1".to_owned()),
    ];
    let ok_sig = billplz::sign_x_signature(BILLPLZ_XSIG, &ok_pairs).expect("sig");
    let ok_body = form_encode(&[
        ("id", "bpz-001"),
        ("paid", "true"),
        ("paid_amount", "4500"),
        ("reference_1", &order.reference),
        ("transaction_id", "tx-ok-1"),
        ("x_signature", &ok_sig),
    ]);

    let settled = app
        .post("/api/webhooks/billplz/checkout")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(ok_body.clone())
        .await;
    settled.assert_ok();
    assert_eq!(settled.json()["outcome"], json!("processed"));

    let replay = app
        .post("/api/webhooks/billplz/checkout")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(ok_body)
        .await;
    replay.assert_ok();
    assert_eq!(replay.json()["outcome"], json!("duplicate"));

    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Paid);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 1);

    Ok(())
}
