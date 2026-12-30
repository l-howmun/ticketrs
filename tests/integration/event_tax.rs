use app::actions::orders::compute_tax_sen;
use app::http::handlers::bulk_batch_invoices;
use app::models::{BulkBatch, Event, EventAddon, Order, OrderStatus, PromoCode, PromoDiscountType, TicketTier, User};
use app::services::invoice_pdf;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{url, workflow};

#[laravel::test]
async fn compute_tax_sen_handles_exclusive_inclusive_zero_and_rounding(_app: Application) -> laravel::Result<()> {
    assert_eq!(compute_tax_sen(0, 800, false), (0, 0));
    assert_eq!(compute_tax_sen(-500, 800, false), (0, 0));
    assert_eq!(compute_tax_sen(10000, 0, false), (0, 10000));
    assert_eq!(compute_tax_sen(10000, 800, false), (800, 10800));
    // Half-up rounding: 1000 * 625 / 10000 = 62.5 -> 63
    assert_eq!(compute_tax_sen(1000, 625, false), (63, 1063));
    // Inclusive 8% on RM 108.00 (10800 sen) -> tax 800 sen, total unchanged
    assert_eq!(compute_tax_sen(10800, 800, true), (800, 10800));
    // Inclusive 6% on RM 100.00 (10000 sen) -> round(60000 / 106) = 566
    assert_eq!(compute_tax_sen(10000, 600, true), (566, 10000));
    Ok(())
}

#[laravel::test]
async fn event_tax_exclusive_inclusive_promo_stripe_and_free_comp(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let http_fake = client::fake()
        .with(
            "api.stripe.com/v1/checkout/sessions",
            json!({
                "id": "cs_test_tax_123",
                "url": "https://checkout.stripe.com/c/pay/cs_test_tax_123",
            }),
        )
        .prevent_stray_requests();

    let owner = create!(User::factory() {
        stripe_secret_key: Some("sk_test_tax_fake_001".to_owned()),
        stripe_webhook_secret: Some("whsec_test_tax_fake_001".to_owned()),
    })
    .await?;

    // Validation rejects rate above 50% (5000 bps).
    app.post("/events")
        .acting_as(&owner)
        .json(json!({
            "title": "Bad Tax Event",
            "description": "Invalid tax rate test",
            "venue": "Hall A",
            "city": "KL",
            "organizer_name": "Org",
            "starts_at": "2027-02-01T10:00",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": false,
            "payment_provider": "stripe",
            "tax_label": "SST",
            "tax_rate_bps": 6000,
            "tax_inclusive": false,
            "published": true,
            "tiers": [{ "name": "GA", "price_sen": 10000, "capacity": 50 }],
        }))
        .await
        .assert_invalid(&["tax_rate_bps"]);

    // Exclusive 8% SST event created via HTTP.
    let create_res = app
        .post("/events")
        .acting_as(&owner)
        .json(json!({
            "title": "SST Summit 2027",
            "description": "Tax exclusive summit",
            "venue": "KLCC",
            "city": "Kuala Lumpur",
            "organizer_name": "MyOrg",
            "starts_at": "2027-03-01T10:00",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": false,
            "payment_provider": "stripe",
            "tax_label": "SST",
            "tax_rate_bps": 800,
            "tax_inclusive": false,
            "published": true,
            "tiers": [{ "name": "Standard", "price_sen": 10000, "capacity": 50 }],
        }))
        .await;
    create_res.assert_redirect();

    let event = Event::query()
        .filter(Event::title.eq("SST Summit 2027"))
        .first()
        .await?
        .expect("event should exist");
    assert_eq!(event.tax_label.as_deref(), Some("SST"));
    assert_eq!(event.tax_rate_bps, 800);
    assert!(!event.tax_inclusive);

    let tier = TicketTier::first_where(TicketTier::event_id.eq(event.id))
        .await?
        .expect("tier exists");
    let addon = create!(EventAddon::factory() {
        event_id: event.id,
        name: "Lunch Box".to_owned(),
        price_sen: 2000_i64,
        capacity: Some(10_i32),
        remaining: Some(10_i32),
        max_per_order: 2_i32,
        is_active: true,
    })
    .await?;
    let _promo = create!(PromoCode::factory() {
        event_id: event.id,
        code: "SAVE20".to_owned(),
        discount_type: PromoDiscountType::Percentage,
        discount_value: 20_i64,
        is_active: true,
    })
    .await?;

    // Promo preview returns tax_sen on discounted subtotal: 10000 - 2000 = 8000, 8% = 640, total = 8640.
    let preview = app
        .post(format!("/events/{}/promo-codes/preview", event.slug))
        .json(json!({
            "code": "SAVE20",
            "ticket_tier_id": tier.id,
            "quantity": 1,
        }))
        .await;
    preview.assert_ok();
    let preview_json = preview.json();
    assert_eq!(preview_json["subtotal_sen"], json!(10000));
    assert_eq!(preview_json["discount_sen"], json!(2000));
    assert_eq!(preview_json["tax_sen"], json!(640));
    assert_eq!(preview_json["final_total_sen"], json!(8640));

    // Reserve with promo + addon: (10000 - 2000) + 2000 = 10000 pre-tax -> 8% SST = 800 -> total 10800.
    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Tax Buyer",
            "buyer_email": "taxbuyer@example.my",
            "quantity": 1,
            "promo_code": "SAVE20",
            "addons": { addon.id.to_string(): 1 },
        }))
        .await
        .assert_created();

    let order = Order::first_where(Order::buyer_email.eq("taxbuyer@example.my"))
        .await?
        .expect("order exists");
    assert_eq!(order.tax_sen, 800);
    assert_eq!(order.total_sen, 10800);

    // Stripe Checkout charges exact order.total_sen (10800), not unit price.
    let checkout_url = url::signed_route(app::http::handlers::stripe_checkouts::store, &order)?;
    app.post(&checkout_url).await.assert_redirect();
    http_fake.assert_sent(|req| {
        let data = req.data();
        req.url() == "https://api.stripe.com/v1/checkout/sessions"
            && data["line_items[0][price_data][unit_amount]"] == "10800"
            && data["line_items[0][price_data][product_data][name]"]
                .as_str()
                .is_some_and(|name| name.contains("SST"))
    });

    // Comp order records zero tax even on taxed event.
    app.post(format!("/dashboard/events/{}/comp-orders", event.slug))
        .acting_as(&owner)
        .form([
            ("ticket_tier_id", tier.id.to_string()),
            ("attendee_name", "VIP Guest".to_owned()),
            ("attendee_email", "vip@example.my".to_owned()),
            ("quantity", "1".to_owned()),
        ])
        .await
        .assert_redirect();
    let comp_order = Order::first_where(Order::buyer_email.eq("vip@example.my"))
        .await?
        .expect("comp order exists");
    assert_eq!(comp_order.tax_sen, 0);
    assert_eq!(comp_order.total_sen, 0);

    // Conditional orders.csv includes tax_sen column for taxed event.
    let taxed_csv = app
        .get(format!("/dashboard/events/{}/orders.csv", event.slug))
        .acting_as(&owner)
        .await;
    taxed_csv.assert_ok();
    let first_line = taxed_csv.text().lines().next().unwrap_or_default().to_owned();
    assert!(first_line.contains(",tax_sen,total_sen,"));

    // Inclusive tax event keeps total_sen == subtotal_sen while recording extracted tax_sen.
    let inc_event = create!(Event::factory().owned_by(&owner) {
        tax_label: Some("VAT".to_owned()),
        tax_rate_bps: 800_i32,
        tax_inclusive: true,
    })
    .await?;
    let inc_tier = create!(TicketTier::factory().for_(TicketTier::event, &inc_event) {
        price_sen: 10800_i64,
        capacity: 10_i32,
        remaining: 10_i32,
    })
    .await?;
    app.post(format!("/api/events/{}/reserve", inc_event.slug))
        .json(json!({
            "ticket_tier_id": inc_tier.id,
            "buyer_name": "Inc Buyer",
            "buyer_email": "inc@example.my",
            "quantity": 1,
        }))
        .await
        .assert_created();
    let inc_order = Order::first_where(Order::buyer_email.eq("inc@example.my"))
        .await?
        .expect("inclusive order exists");
    assert_eq!(inc_order.tax_sen, 800);
    assert_eq!(inc_order.total_sen, 10800);

    // Free event creation clears any submitted tax config.
    let free_res = app
        .post("/events")
        .acting_as(&owner)
        .json(json!({
            "title": "Free Untaxed Meetup",
            "description": "Free event",
            "venue": "Cafe",
            "city": "Penang",
            "organizer_name": "MyOrg",
            "starts_at": "2027-04-01T10:00",
            "timezone": "Asia/Kuala_Lumpur",
            "currency": "MYR",
            "is_free": true,
            "payment_provider": "free",
            "tax_label": "SST",
            "tax_rate_bps": 800,
            "tax_inclusive": true,
            "published": true,
            "tiers": [{ "name": "Free", "price_sen": 0, "capacity": 50 }],
        }))
        .await;
    free_res.assert_redirect();
    let free_event = Event::query()
        .filter(Event::title.eq("Free Untaxed Meetup"))
        .first()
        .await?
        .expect("free event exists");
    assert_eq!(free_event.tax_label, None);
    assert_eq!(free_event.tax_rate_bps, 0);
    assert!(!free_event.tax_inclusive);

    let untaxed_csv = app
        .get(format!("/dashboard/events/{}/orders.csv", free_event.slug))
        .acting_as(&owner)
        .await;
    untaxed_csv.assert_ok();
    let untaxed_header = untaxed_csv.text().lines().next().unwrap_or_default().to_owned();
    assert!(!untaxed_header.contains("tax_sen"));

    Ok(())
}

#[laravel::test]
async fn bulk_batch_tax_pdf_duplication_and_series_clone_preserve_tax(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        tax_label: Some("SST".to_owned()),
        tax_rate_bps: 800_i32,
        tax_inclusive: false,
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        price_sen: 10000_i64,
        capacity: 50_i32,
        remaining: 50_i32,
    })
    .await?;

    // Bulk batch for 5 x RM100 = RM500 + 8% SST (RM40) = RM540.
    app.post(format!("/dashboard/events/{}/bulk-batches", event.slug))
        .acting_as(&owner)
        .form([
            ("ticket_tier_id", tier.id.to_string()),
            ("company_name", "Tax Corp".to_owned()),
            ("contact_name", "Ali".to_owned()),
            ("contact_email", "ali@taxcorp.my".to_owned()),
            ("quantity", "5".to_owned()),
        ])
        .await
        .assert_redirect();

    let batch = BulkBatch::first_where(BulkBatch::event_id.eq(event.id))
        .await?
        .expect("bulk batch exists");
    assert_eq!(batch.tax_sen, 4000);
    assert_eq!(batch.total_sen, 54000);

    let backing_order = Order::find_or_fail(batch.order_id).await?;
    assert_eq!(backing_order.tax_sen, 4000);
    assert_eq!(backing_order.total_sen, 54000);
    assert_eq!(backing_order.status, OrderStatus::Pending);

    let pdf_url = url::signed_route(bulk_batch_invoices::pdf, &batch)?;
    let pdf_res = app.get(&pdf_url).await;
    pdf_res.assert_ok();
    assert!(pdf_res.bytes().starts_with(b"%PDF-1.4"));

    // Order PDF also renders cleanly with tax_sen > 0.
    let order_pdf = invoice_pdf::render_order_invoice(&backing_order, &event, &tier, &[], Some(&owner), None);
    assert!(order_pdf.starts_with(b"%PDF-1.4"));

    // Duplicating the event clones tax settings.
    app.post(format!("/dashboard/events/{}/duplicate", event.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();
    let copy = Event::query()
        .filter(Event::id.ne(event.id) & Event::user_id.eq(Some(owner.id)))
        .first()
        .await?
        .expect("duplicated event exists");
    assert_eq!(copy.tax_label.as_deref(), Some("SST"));
    assert_eq!(copy.tax_rate_bps, 800);
    assert!(!copy.tax_inclusive);

    // Generating a series clones tax settings.
    app.post(format!("/dashboard/events/{}/series", event.slug))
        .acting_as(&owner)
        .form([("cadence", "weekly"), ("count", "1"), ("publish", "true")])
        .await
        .assert_redirect();
    let series_event = Event::query()
        .filter(Event::series_id.is_not_null() & Event::id.ne(event.id))
        .first()
        .await?
        .expect("series occurrence exists");
    assert_eq!(series_event.tax_label.as_deref(), Some("SST"));
    assert_eq!(series_event.tax_rate_bps, 800);
    assert!(!series_event.tax_inclusive);

    Ok(())
}
