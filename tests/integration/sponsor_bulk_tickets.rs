use app::actions::orders;
use app::http::handlers::bulk_batch_invoices;
use app::mail::BulkTicketClaimedMail;
use app::models::{BulkBatch, BulkBatchStatus, Event, Order, OrderStatus, Ticket, TicketTier, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::{mail, url};

#[laravel::test]
async fn bulk_batch_reserves_shared_capacity_and_rejects_over_allocation(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        max_capacity: Some(12_i32),
        currency: "MYR".to_owned(),
        published: true,
    })
    .await?;
    let tier_a = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "Sponsor".to_owned(),
        price_sen: 10000_i64,
        capacity: 20,
        remaining: 20,
    })
    .await?;

    // Exceeds event.max_capacity (12) even though tier has 20.
    app.post(format!("/dashboard/events/{}/bulk-batches", event.slug))
        .acting_as(&owner)
        .json(json!({
            "ticket_tier_id": tier_a.id,
            "company_name": "Too Big Corp",
            "contact_name": "Boss",
            "contact_email": "boss@toobig.my",
            "quantity": 15,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["quantity"]);

    assert_eq!(TicketTier::find_or_fail(tier_a.id).await?.remaining, 20);

    // Valid allocation of 8 seats succeeds and uses unit price override.
    app.post(format!("/dashboard/events/{}/bulk-batches", event.slug))
        .acting_as(&owner)
        .json(json!({
            "ticket_tier_id": tier_a.id,
            "company_name": "Acme Sponsor Sdn Bhd",
            "contact_name": "Siti",
            "contact_email": "finance@acme.my",
            "billing_tax_id": "SST-001",
            "billing_address": "KL Sentral",
            "purchase_order_ref": "PO-99",
            "quantity": 8,
            "unit_price_sen": 7500,
        }))
        .await
        .assert_redirect();

    let batch = BulkBatch::first_where(BulkBatch::event_id.eq(event.id))
        .await?
        .expect("bulk batch created");
    assert_eq!(batch.status, BulkBatchStatus::Invoiced);
    assert_eq!(batch.quantity, 8);
    assert_eq!(batch.unit_price_sen, 7500);
    assert_eq!(batch.total_sen, 60000);
    assert_eq!(TicketTier::find_or_fail(tier_a.id).await?.remaining, 12);

    let linked_order = Order::find_or_fail(batch.order_id).await?;
    assert!(linked_order.is_bulk_invoice);
    assert_eq!(linked_order.status, OrderStatus::Pending);

    // Second batch of 5 exceeds remaining max_capacity (12 - 8 = 4).
    app.post(format!("/dashboard/events/{}/bulk-batches", event.slug))
        .acting_as(&owner)
        .json(json!({
            "ticket_tier_id": tier_a.id,
            "company_name": "Second Corp",
            "contact_name": "Lee",
            "contact_email": "lee@second.my",
            "quantity": 5,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["quantity"]);

    Ok(())
}

#[laravel::test]
async fn bulk_invoice_does_not_auto_expire_and_is_guarded_from_regular_order_verbs(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        published: true,
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        capacity: 50,
        remaining: 50,
    })
    .await?;

    app.post(format!("/dashboard/events/{}/bulk-batches", event.slug))
        .acting_as(&owner)
        .json(json!({
            "ticket_tier_id": tier.id,
            "company_name": "Patient Corp",
            "contact_name": "Ali",
            "contact_email": "ali@patient.my",
            "quantity": 10,
            "due_at": laravel::now().plus(2.days()).to_string(),
        }))
        .await
        .assert_redirect();

    let batch = BulkBatch::first_where(BulkBatch::event_id.eq(event.id))
        .await?
        .expect("batch");
    let order = Order::find_or_fail(batch.order_id).await?;

    // Advance 20 days past hold_expires_at and run expiry sweeper.
    app.travel(20.days());
    let released = orders::release_all_expired().await?;
    assert_eq!(released, 0);
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 40);

    // Regular manual order approval refuses to settle bulk invoice.
    app.post(format!("/dashboard/orders/{}/approve", order.reference))
        .acting_as(&owner)
        .await
        .assert_redirect();
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);
    assert_eq!(
        BulkBatch::find_or_fail(batch.id).await?.status,
        BulkBatchStatus::Invoiced
    );

    // Buyer cancellation route rejects bulk invoice orders.
    let cancel_url = url::signed_route(app::http::handlers::order_cancellations::store, &order)?;
    app.post(&cancel_url).await.assert_not_found();
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Pending);

    // Pending bulk invoice is excluded from dashboard manual approval queue.
    let dash = app
        .get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .await;
    dash.assert_ok();
    let page = dash.assert_inertia();
    let pending = page
        .prop("pendingOrders")
        .and_then(|v| v.as_array())
        .expect("pendingOrders");
    assert!(pending.is_empty());
    let batches = page
        .prop("bulkBatches")
        .and_then(|v| v.as_array())
        .expect("bulkBatches");
    assert_eq!(batches.len(), 1);

    Ok(())
}

#[laravel::test]
async fn claim_link_requires_paid_enforces_pause_duplicate_and_quota_and_sends_pass(
    app: Application,
) -> laravel::Result<()> {
    let mails = mail::fake();
    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        published: true,
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        capacity: 10,
        remaining: 10,
    })
    .await?;

    app.post(format!("/dashboard/events/{}/bulk-batches", event.slug))
        .acting_as(&owner)
        .json(json!({
            "ticket_tier_id": tier.id,
            "company_name": "Sponsor Labs",
            "contact_name": "Hana",
            "contact_email": "hana@sponsor.io",
            "quantity": 2,
        }))
        .await
        .assert_redirect();

    let batch = BulkBatch::first_where(BulkBatch::event_id.eq(event.id))
        .await?
        .expect("batch");

    // Unpaid batch rejects claim submissions.
    app.post(format!("/claim/{}", batch.claim_token))
        .json(json!({
            "attendee_name": "First Guest",
            "attendee_email": "first@sponsor.io",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["attendee_email"]);

    // Marking paid activates claims without minting placeholder tickets.
    app.post(format!(
        "/dashboard/events/{}/bulk-batches/{}/mark-paid",
        event.slug, batch.code
    ))
    .acting_as(&owner)
    .json(json!({ "payment_ref": "WIRE-2026-88" }))
    .await
    .assert_redirect();

    assert_eq!(Ticket::query().filter(Ticket::event_id.eq(event.id)).count().await?, 0);
    assert_eq!(Order::find_or_fail(batch.order_id).await?.status, OrderStatus::Paid);

    // Pause claims -> rejected.
    app.put(format!("/dashboard/events/{}/bulk-batches/{}", event.slug, batch.code))
        .acting_as(&owner)
        .json(json!({ "claims_enabled": false }))
        .await
        .assert_redirect();
    app.post(format!("/claim/{}", batch.claim_token))
        .json(json!({
            "attendee_name": "First Guest",
            "attendee_email": "first@sponsor.io",
        }))
        .await
        .assert_unprocessable();

    // Resume claims -> first claim succeeds and redirects to signed pass page.
    app.put(format!("/dashboard/events/{}/bulk-batches/{}", event.slug, batch.code))
        .acting_as(&owner)
        .json(json!({ "claims_enabled": true }))
        .await
        .assert_redirect();

    app.get(format!("/claim/{}", batch.claim_token))
        .await
        .assert_ok()
        .assert_inertia()
        .component("BulkBatches/Claim");

    let claim1 = app
        .post(format!("/claim/{}", batch.claim_token))
        .json(json!({
            "attendee_name": "First Guest",
            "attendee_email": "FIRST@sponsor.io",
        }))
        .await;
    claim1.assert_redirect();
    let pass_loc = claim1.header("location").expect("pass redirect");
    app.get(pass_loc).await.assert_ok();
    mails.assert_sent_times::<BulkTicketClaimedMail>(1);

    // Duplicate email rejected.
    app.post(format!("/claim/{}", batch.claim_token))
        .json(json!({
            "attendee_name": "First Duplicate",
            "attendee_email": "first@sponsor.io",
        }))
        .await
        .assert_unprocessable();

    // Second seat succeeds; third exceeds quota.
    app.post(format!("/claim/{}", batch.claim_token))
        .json(json!({
            "attendee_name": "Second Guest",
            "attendee_email": "second@sponsor.io",
        }))
        .await
        .assert_redirect();
    mails.assert_sent_times::<BulkTicketClaimedMail>(2);

    app.post(format!("/claim/{}", batch.claim_token))
        .json(json!({
            "attendee_name": "Third Guest",
            "attendee_email": "third@sponsor.io",
        }))
        .await
        .assert_unprocessable();

    assert_eq!(BulkBatch::find_or_fail(batch.id).await?.claimed_count, 2);

    Ok(())
}

#[laravel::test]
async fn csv_import_supports_pasted_and_multipart_file_and_rolls_back_atomically(
    app: Application,
) -> laravel::Result<()> {
    let mails = mail::fake();
    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        published: true,
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        capacity: 20,
        remaining: 20,
    })
    .await?;

    app.post(format!("/dashboard/events/{}/bulk-batches", event.slug))
        .acting_as(&owner)
        .json(json!({
            "ticket_tier_id": tier.id,
            "company_name": "CSV Group",
            "contact_name": "Nadia",
            "contact_email": "nadia@csv.my",
            "quantity": 3,
        }))
        .await
        .assert_redirect();
    let batch = BulkBatch::first_where(BulkBatch::event_id.eq(event.id))
        .await?
        .expect("batch");

    // Unpaid import rejected.
    app.post(format!(
        "/dashboard/events/{}/bulk-batches/{}/import",
        event.slug, batch.code
    ))
    .acting_as(&owner)
    .json(json!({ "csv_text": "name,email\nAina,aina@csv.my" }))
    .await
    .assert_unprocessable();

    app.post(format!(
        "/dashboard/events/{}/bulk-batches/{}/mark-paid",
        event.slug, batch.code
    ))
    .acting_as(&owner)
    .json(json!({}))
    .await
    .assert_redirect();

    // Invalid row rolls back atomically (0 tickets minted).
    app.post(format!(
        "/dashboard/events/{}/bulk-batches/{}/import",
        event.slug, batch.code
    ))
    .acting_as(&owner)
    .json(json!({ "csv_text": "name,email\nGood,good@csv.my\nBad,not-email" }))
    .await
    .assert_unprocessable();
    assert_eq!(
        Ticket::query()
            .filter(Ticket::bulk_batch_id.eq(Some(batch.id)))
            .count()
            .await?,
        0
    );

    // Pasted CSV imports 1 attendee.
    app.post(format!(
        "/dashboard/events/{}/bulk-batches/{}/import",
        event.slug, batch.code
    ))
    .acting_as(&owner)
    .json(json!({ "csv_text": "name,email\nAina,aina@csv.my" }))
    .await
    .assert_redirect();
    assert_eq!(BulkBatch::find_or_fail(batch.id).await?.claimed_count, 1);

    // Multipart upload with 3 rows exceeds remaining 2 -> atomic rollback.
    let too_many_csv = b"name,email\nB1,b1@csv.my\nB2,b2@csv.my\nB3,b3@csv.my".to_vec();
    app.post(format!(
        "/dashboard/events/{}/bulk-batches/{}/import",
        event.slug, batch.code
    ))
    .acting_as(&owner)
    .header("accept", "application/json")
    .attach("csv_file", Attachment::from_data(too_many_csv, "attendees.csv"))
    .await
    .assert_unprocessable()
    .assert_invalid(&["csv_text"]);
    assert_eq!(BulkBatch::find_or_fail(batch.id).await?.claimed_count, 1);

    // Multipart upload with 2 valid rows completes batch.
    let valid_csv = b"name,email\nBudi,budi@csv.my\nChong,chong@csv.my".to_vec();
    app.post(format!(
        "/dashboard/events/{}/bulk-batches/{}/import",
        event.slug, batch.code
    ))
    .acting_as(&owner)
    .attach("csv_file", Attachment::from_data(valid_csv, "attendees.csv"))
    .await
    .assert_redirect();
    assert_eq!(BulkBatch::find_or_fail(batch.id).await?.claimed_count, 3);
    mails.assert_sent_times::<BulkTicketClaimedMail>(3);

    Ok(())
}

#[laravel::test]
async fn invoice_auth_cross_tenant_guards_and_void_cancel_restore_seats(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        published: true,
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        capacity: 20,
        remaining: 20,
    })
    .await?;

    // Cross-tenant creation blocked with 403.
    app.post(format!("/dashboard/events/{}/bulk-batches", event.slug))
        .acting_as(&stranger)
        .json(json!({
            "ticket_tier_id": tier.id,
            "company_name": "Evil",
            "contact_name": "Eve",
            "contact_email": "eve@evil.com",
            "quantity": 2,
        }))
        .await
        .assert_status(403);

    // Batch 1: unpaid cancel restores seats.
    app.post(format!("/dashboard/events/{}/bulk-batches", event.slug))
        .acting_as(&owner)
        .json(json!({
            "ticket_tier_id": tier.id,
            "company_name": "Unpaid Co",
            "contact_name": "U",
            "contact_email": "u@unpaid.co",
            "quantity": 5,
        }))
        .await
        .assert_redirect();
    let batch_1 = BulkBatch::first_where(BulkBatch::event_id.eq(event.id))
        .await?
        .expect("batch_1");
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 15);

    // Invoice page dual auth: unsigned guest 403, stranger 403, signed & owner 200.
    app.get(format!("/bulk-invoices/{}", batch_1.code))
        .await
        .assert_status(403);
    app.get(format!("/bulk-invoices/{}", batch_1.code))
        .acting_as(&stranger)
        .await
        .assert_status(403);
    app.get(format!("/bulk-invoices/{}", batch_1.code))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("BulkBatches/Invoice");
    let signed_invoice = url::signed_route(bulk_batch_invoices::show, &batch_1)?;
    app.get(&signed_invoice)
        .await
        .assert_ok()
        .assert_inertia()
        .has("invoicePdfUrl");

    // Bulk invoice PDF download enforces the same dual auth and returns PDF 1.4.
    app.get(format!("/bulk-invoices/{}/invoice.pdf", batch_1.code))
        .await
        .assert_status(403);
    app.get(format!("/bulk-invoices/{}/invoice.pdf", batch_1.code))
        .acting_as(&stranger)
        .await
        .assert_status(403);
    let pdf_owner_res = app
        .get(format!("/bulk-invoices/{}/invoice.pdf", batch_1.code))
        .acting_as(&owner)
        .await;
    pdf_owner_res.assert_ok();
    assert_eq!(pdf_owner_res.header("content-type"), Some("application/pdf"));
    assert_eq!(pdf_owner_res.header("x-content-type-options"), Some("nosniff"));
    let pdf_disp = pdf_owner_res.header("content-disposition").unwrap_or_default();
    assert!(pdf_disp.contains(&format!("{}.pdf", batch_1.code)));
    let pdf_bytes = pdf_owner_res.bytes();
    assert!(pdf_bytes.starts_with(b"%PDF-1.4\n"));
    assert!(pdf_bytes.ends_with(b"%%EOF\n"));
    let pdf_text = String::from_utf8_lossy(pdf_bytes);
    assert!(pdf_text.contains("COMPANY INVOICE"));
    assert!(pdf_text.contains("Unpaid Co"));
    assert!(pdf_text.contains(&batch_1.code));
    assert!(pdf_text.contains("TOTAL DUE"));

    let signed_pdf = url::signed_route(bulk_batch_invoices::pdf, &batch_1)?;
    app.get(&signed_pdf).await.assert_ok();

    // Cross-tenant update/mark-paid/import/void -> 403.
    app.put(format!(
        "/dashboard/events/{}/bulk-batches/{}",
        event.slug, batch_1.code
    ))
    .acting_as(&stranger)
    .json(json!({ "claims_enabled": false }))
    .await
    .assert_status(403);
    app.post(format!(
        "/dashboard/events/{}/bulk-batches/{}/mark-paid",
        event.slug, batch_1.code
    ))
    .acting_as(&stranger)
    .json(json!({}))
    .await
    .assert_status(403);
    app.post(format!(
        "/dashboard/events/{}/bulk-batches/{}/import",
        event.slug, batch_1.code
    ))
    .acting_as(&stranger)
    .json(json!({ "csv_text": "name,email\nX,x@x.co" }))
    .await
    .assert_status(403);
    app.post(format!(
        "/dashboard/events/{}/bulk-batches/{}/void",
        event.slug, batch_1.code
    ))
    .acting_as(&stranger)
    .json(json!({}))
    .await
    .assert_status(403);

    // Cancel unpaid batch 1 restores 5 seats.
    app.post(format!(
        "/dashboard/events/{}/bulk-batches/{}/void",
        event.slug, batch_1.code
    ))
    .acting_as(&owner)
    .json(json!({ "reason": "Withdrew" }))
    .await
    .assert_redirect();
    assert_eq!(
        BulkBatch::find_or_fail(batch_1.id).await?.status,
        BulkBatchStatus::Cancelled
    );
    assert_eq!(
        Order::find_or_fail(batch_1.order_id).await?.status,
        OrderStatus::Cancelled
    );
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 20);

    // Batch 2: paid batch with 1 claimed ticket -> void restores full batch.quantity and blocks check-in.
    app.post(format!("/dashboard/events/{}/bulk-batches", event.slug))
        .acting_as(&owner)
        .json(json!({
            "ticket_tier_id": tier.id,
            "company_name": "Paid Co",
            "contact_name": "P",
            "contact_email": "p@paid.co",
            "quantity": 6,
        }))
        .await
        .assert_redirect();
    let batch_2 = BulkBatch::query()
        .filter(BulkBatch::event_id.eq(event.id) & BulkBatch::company_name.eq("Paid Co"))
        .first()
        .await?
        .expect("batch_2");
    app.post(format!(
        "/dashboard/events/{}/bulk-batches/{}/mark-paid",
        event.slug, batch_2.code
    ))
    .acting_as(&owner)
    .json(json!({}))
    .await
    .assert_redirect();
    app.post(format!("/claim/{}", batch_2.claim_token))
        .json(json!({
            "attendee_name": "Claimed Holder",
            "attendee_email": "holder@paid.co",
        }))
        .await
        .assert_redirect();
    let ticket = Ticket::first_where(Ticket::bulk_batch_id.eq(Some(batch_2.id)))
        .await?
        .expect("claimed ticket");
    let mut tier_reloaded = TicketTier::find_or_fail(tier.id).await?;
    assert_eq!(tier_reloaded.remaining, 14);

    app.post(format!(
        "/dashboard/events/{}/bulk-batches/{}/void",
        event.slug, batch_2.code
    ))
    .acting_as(&owner)
    .json(json!({ "reason": "Chargeback" }))
    .await
    .assert_redirect();
    assert_eq!(
        BulkBatch::find_or_fail(batch_2.id).await?.status,
        BulkBatchStatus::Voided
    );
    assert_eq!(Order::find_or_fail(batch_2.order_id).await?.status, OrderStatus::Voided);
    tier_reloaded = TicketTier::find_or_fail(tier.id).await?;
    assert_eq!(tier_reloaded.remaining, 20);

    // Check-in of claimed ticket from voided batch is rejected as order_voided.
    let scanner_url = url::temporary_signed_route(app::http::handlers::check_ins::store, 24.hours(), &event)?;
    let scan_res = app
        .post(&scanner_url)
        .json(json!({ "payload": ticket.qr_payload }))
        .await;
    scan_res.assert_status(422);
    assert_eq!(scan_res.json()["outcome"], json!("order_voided"));

    Ok(())
}
