use app::actions::check_ins::{self, CheckInResult};
use app::actions::tickets::MAX_SELF_SERVICE_TRANSFERS;
use app::http::handlers::{
    order_ticket_transfers, order_tickets, orders, ticket_calendars, ticket_passes, ticket_transfers,
};
use app::mail::{TicketRecovery, TicketTransferredMail};
use app::models::{Event, EventBroadcast, Order, OrderStatus, Ticket, TicketTier, TicketTransfer, User};
use app::services::ticket_signer;
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::url;

async fn create_paid_order_with_tickets(
    event: &Event,
    tier: &TicketTier,
    buyer_name: &str,
    buyer_email: &str,
    codes: &[&str],
) -> laravel::Result<(Order, Vec<Ticket>)> {
    let order = create!(Order::factory() {
        event: event,
        ticket_tier: tier,
        buyer_name: buyer_name.to_owned(),
        buyer_email: buyer_email.to_owned(),
        quantity: codes.len() as i32,
        status: OrderStatus::Paid,
        paid_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let mut tickets = Vec::with_capacity(codes.len());
    for code in codes {
        let qr_payload = ticket_signer::sign(code, event.id, tier.id);
        let ticket = create!(Ticket::factory() {
            code: (*code).to_owned(),
            order: &order,
            event: event,
            ticket_tier: tier,
            attendee_name: buyer_name.to_owned(),
            attendee_email: buyer_email.to_owned(),
            qr_payload,
            checked_in_at: None::<laravel::time::Timestamp>,
            transfer_count: 0_i32,
            transferred_at: None::<laravel::time::Timestamp>,
        })
        .await?;
        tickets.push(ticket);
    }

    Ok((order, tickets))
}

#[laravel::test]
async fn order_ticket_attendee_edit_guards_signature_cross_order_checked_in_and_voided(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;

    let (order_a, tickets_a) =
        create_paid_order_with_tickets(&event, &tier, "Alice", "alice@example.my", &["TKT-ED0001"]).await?;
    let (_order_b, tickets_b) =
        create_paid_order_with_tickets(&event, &tier, "Bob", "bob@example.my", &["TKT-ED0002"]).await?;

    let mut ticket_a = tickets_a[0].clone();
    let ticket_b = &tickets_b[0];
    let original_qr = ticket_a.qr_payload.clone();

    // Unsigned request is rejected.
    app.put(format!("/orders/{}/tickets/{}", order_a.reference, ticket_a.code))
        .json(json!({ "attendee_name": "Evil", "attendee_email": "evil@example.my" }))
        .await
        .assert_forbidden();

    // Cross-order signed URL returns 404.
    let cross_url = url::signed_route(order_tickets::update, (&order_a, &ticket_b.code))?;
    app.put(cross_url)
        .json(json!({ "attendee_name": "Cross", "attendee_email": "cross@example.my" }))
        .await
        .assert_not_found();

    // Valid signed edit updates attendee name & email without rotating QR.
    let edit_url = url::signed_route(order_tickets::update, (&order_a, &ticket_a.code))?;
    app.put(&edit_url)
        .json(json!({ "attendee_name": "Alice Tan", "attendee_email": "ALICE.TAN@Example.MY" }))
        .await
        .assert_redirect();

    ticket_a = Ticket::find_or_fail(ticket_a.id).await?;
    assert_eq!(ticket_a.attendee_name, "Alice Tan");
    assert_eq!(ticket_a.attendee_email, "alice.tan@example.my");
    assert_eq!(ticket_a.qr_payload, original_qr);

    // Checked-in ticket cannot be edited.
    update!(ticket_a {
        checked_in_at: Some(laravel::now().timestamp())
    })
    .await?;
    app.put(&edit_url)
        .json(json!({ "attendee_name": "Late Change", "attendee_email": "late@example.my" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["attendee_name"]);

    // Voided order ticket cannot be edited.
    let (voided_order, voided_tickets) =
        create_paid_order_with_tickets(&event, &tier, "Voided", "voided@example.my", &["TKT-ED0003"]).await?;
    let mut voided_order = voided_order;
    update!(voided_order {
        status: OrderStatus::Voided
    })
    .await?;
    let voided_edit_url = url::signed_route(order_tickets::update, (&voided_order, &voided_tickets[0].code))?;
    app.put(voided_edit_url)
        .json(json!({ "attendee_name": "Nope", "attendee_email": "nope@example.my" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["attendee_name"]);

    Ok(())
}

#[laravel::test]
async fn self_service_transfer_rotates_qr_masks_order_chains_and_enforces_cap(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;

    let (order, tickets) = create_paid_order_with_tickets(
        &event,
        &tier,
        "Alice",
        "alice@example.my",
        &["TKT-TR0001", "TKT-TR0002"],
    )
    .await?;

    let old_code = tickets[0].code.clone();
    let old_qr = tickets[0].qr_payload.clone();
    let old_order_edit_url = url::signed_route(order_tickets::update, (&order, &old_code))?;
    let old_order_transfer_url = url::signed_route(order_ticket_transfers::store, (&order, &old_code))?;

    // Unsigned transfer is rejected.
    app.post(format!("/orders/{}/tickets/{}/transfers", order.reference, old_code))
        .json(json!({ "to_name": "Bob", "to_email": "bob@example.my" }))
        .await
        .assert_forbidden();

    // Buyer transfers ticket #1 to Bob.
    app.post(&old_order_transfer_url)
        .json(json!({ "to_name": "Bob Lim", "to_email": "BOB@Example.MY" }))
        .await
        .assert_redirect();

    let bob_ticket = Ticket::find_or_fail(tickets[0].id).await?;
    assert_ne!(bob_ticket.code, old_code);
    assert_ne!(bob_ticket.qr_payload, old_qr);
    assert_eq!(bob_ticket.attendee_name, "Bob Lim");
    assert_eq!(bob_ticket.attendee_email, "bob@example.my");
    assert_eq!(bob_ticket.transfer_count, 1);
    assert!(bob_ticket.transferred_at.is_some());

    let transfer = TicketTransfer::query()
        .filter(TicketTransfer::ticket_id.eq(bob_ticket.id))
        .first_or_fail()
        .await?;
    assert_eq!(transfer.previous_code, old_code);
    assert_eq!(transfer.new_code, bob_ticket.code);
    assert_eq!(transfer.from_email, "alice@example.my");
    assert_eq!(transfer.to_email, "bob@example.my");
    assert_eq!(transfer.actor_label, "Buyer (alice@example.my)");

    // Recipient receives transfer email with .ics attachment and signed single-pass link.
    mail.assert_sent_times::<TicketTransferredMail>(1);
    mail.assert_sent_to::<TicketTransferredMail>("bob@example.my");
    mail.assert_sent_where::<TicketTransferredMail>(|sent| {
        let html = sent.html().unwrap_or("");
        html.contains(&bob_ticket.code) && html.contains("/passes/") && !sent.attachments().is_empty()
    });

    // Old QR is rejected at the door; new QR is admitted cleanly (then check-in cleared to continue transfer chain).
    let old_scan = check_ins::scan_ticket(&event, &old_qr).await?;
    assert!(matches!(old_scan, CheckInResult::NotFound { .. }));

    // Old signed order ticket URLs return 404 after rotation.
    app.put(&old_order_edit_url)
        .json(json!({ "attendee_name": "Nope", "attendee_email": "nope@example.my" }))
        .await
        .assert_not_found();

    // Buyer's signed order page masks the transferred-away pass, leaving ticket #2 active.
    let signed_order_url = url::signed_route(orders::show, &order)?;
    let buyer_order_page = app.get(&signed_order_url).await.assert_ok().assert_inertia();
    let buyer_tickets = buyer_order_page
        .prop("tickets")
        .and_then(|v| v.as_array())
        .expect("tickets prop");
    assert_eq!(buyer_tickets[0]["is_transferred_away"], json!(true));
    assert_eq!(buyer_tickets[0]["qr_payload"], json!(""));
    assert!(buyer_tickets[0]["pass_url"].is_null());
    assert!(buyer_tickets[0]["update_url"].is_null());
    assert!(buyer_tickets[0]["transfer_url"].is_null());
    assert_eq!(buyer_tickets[1]["is_transferred_away"], json!(false));
    assert_eq!(buyer_tickets[1]["qr_payload"], json!(tickets[1].qr_payload));

    // Organizer viewing the same order sees full QR payload.
    let org_order_page = app
        .get(&signed_order_url)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    let org_tickets = org_order_page
        .prop("tickets")
        .and_then(|v| v.as_array())
        .expect("org tickets prop");
    assert_eq!(org_tickets[0]["qr_payload"], json!(bob_ticket.qr_payload));

    // Bob opens his signed single-pass URL, downloads .ics, edits name, and transfers onward to Carol.
    let bob_pass_url = url::signed_route(ticket_passes::show, &bob_ticket.code)?;
    let bob_page = app.get(&bob_pass_url).await.assert_ok().assert_inertia();
    bob_page.component("Tickets/Show");
    assert!(bob_page.prop("updateUrl").and_then(|v| v.as_str()).is_some());
    assert!(bob_page.prop("transferUrl").and_then(|v| v.as_str()).is_some());

    let bob_ics_url = url::signed_route(ticket_calendars::show, &bob_ticket.code)?;
    let ics_res = app.get(bob_ics_url).await;
    ics_res.assert_ok();
    assert_eq!(ics_res.header("content-type"), Some("text/calendar; charset=utf-8"));
    let ics_text = ics_res.text();
    assert!(ics_text.contains(&bob_ticket.code));
    assert!(ics_text.contains("Bob Lim"));

    let bob_edit_url = url::signed_route(ticket_passes::update, &bob_ticket.code)?;
    app.put(bob_edit_url)
        .json(json!({ "attendee_name": "Robert Lim", "attendee_email": "bob@example.my" }))
        .await
        .assert_redirect();
    assert_eq!(Ticket::find_or_fail(bob_ticket.id).await?.attendee_name, "Robert Lim");

    let bob_transfer_url = url::signed_route(ticket_transfers::store, &bob_ticket.code)?;
    app.post(bob_transfer_url)
        .json(json!({ "to_name": "Carol", "to_email": "carol@example.my" }))
        .await
        .assert_redirect_to(format!("/events/{}", event.slug));

    let carol_ticket = Ticket::find_or_fail(tickets[0].id).await?;
    assert_eq!(carol_ticket.attendee_email, "carol@example.my");
    assert_eq!(carol_ticket.transfer_count, 2);

    // Bob's old signed pass URL is now invalid (404).
    app.get(&bob_pass_url).await.assert_not_found();

    // Self-rotation (transfer to same email) redirects back to the new signed pass URL.
    let self_rotate_url = url::signed_route(ticket_transfers::store, &carol_ticket.code)?;
    let rotate_res = app
        .post(self_rotate_url)
        .json(json!({ "to_name": "Carol Lee", "to_email": "carol@example.my" }))
        .await;
    rotate_res.assert_redirect();
    let rotated = Ticket::find_or_fail(tickets[0].id).await?;
    assert_eq!(rotated.transfer_count, 3);
    assert!(
        rotate_res
            .header("location")
            .is_some_and(|loc| loc.contains(&rotated.code))
    );

    // Push ticket up to MAX_SELF_SERVICE_TRANSFERS (5) and verify 6th self-service attempt is rejected.
    let mut current_code = rotated.code;
    for idx in 4..=MAX_SELF_SERVICE_TRANSFERS {
        let url = url::signed_route(ticket_transfers::store, &current_code)?;
        app.post(url)
            .json(json!({ "to_name": format!("Holder {idx}"), "to_email": format!("holder{idx}@example.my") }))
            .await
            .assert_redirect();
        current_code = Ticket::find_or_fail(tickets[0].id).await?.code;
    }
    let at_cap = Ticket::find_or_fail(tickets[0].id).await?;
    assert_eq!(at_cap.transfer_count, MAX_SELF_SERVICE_TRANSFERS);

    // Advance past the 5/minute transfer rate limit to verify the business-logic cap itself.
    app.travel(2.minutes());
    let blocked_url = url::signed_route(ticket_transfers::store, &at_cap.code)?;
    app.post(blocked_url)
        .json(json!({ "to_name": "Too Many", "to_email": "toomany@example.my" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["to_email"]);

    // Organizer dashboard transfer bypasses the self-service cap.
    app.post(format!(
        "/dashboard/events/{}/tickets/{}/transfers",
        event.slug, at_cap.id
    ))
    .acting_as(&owner)
    .json(json!({ "to_name": "VIP Guest", "to_email": "vip@example.my" }))
    .await
    .assert_redirect();
    let after_org = Ticket::find_or_fail(tickets[0].id).await?;
    assert_eq!(after_org.transfer_count, MAX_SELF_SERVICE_TRANSFERS + 1);
    assert_eq!(after_org.attendee_email, "vip@example.my");

    // Final QR admits cleanly at the door.
    let final_scan = check_ins::scan_ticket(&event, &after_org.qr_payload).await?;
    assert!(matches!(final_scan, CheckInResult::Admitted { .. }));

    Ok(())
}

#[laravel::test]
async fn ticket_recovery_and_broadcasts_follow_transferred_holders(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(5)
        .create()
        .await?;

    let (order, tickets) =
        create_paid_order_with_tickets(&event, &tier, "Buyer", "buyer@example.my", &["TKT-REC001"]).await?;

    let transfer_url = url::signed_route(order_ticket_transfers::store, (&order, &tickets[0].code))?;
    app.post(transfer_url)
        .json(json!({ "to_name": "Holder", "to_email": "holder@example.my" }))
        .await
        .assert_redirect();

    let transferred = Ticket::find_or_fail(tickets[0].id).await?;

    // Broadcast recipient list now targets holder@example.my instead of buyer@example.my.
    let recipients = EventBroadcast::recipient_emails(event.id).await?;
    assert_eq!(recipients, vec!["holder@example.my".to_owned()]);

    // Recovery for transferred holder sends /passes/{code}, NOT buyer's /orders/{ref}.
    app.post("/tickets/recover")
        .json(json!({ "email": "holder@example.my" }))
        .await
        .assert_redirect();

    mail.assert_sent_times::<TicketRecovery>(1);
    mail.assert_sent_where::<TicketRecovery>(|sent| {
        let html = sent.html().unwrap_or("");
        sent.has_to("holder@example.my")
            && html.contains(&format!("/passes/{}", transferred.code))
            && !html.contains(&format!("/orders/{}", order.reference))
    });

    Ok(())
}

#[laravel::test]
async fn organizer_dashboard_edit_and_transfer_enforce_auth_and_populate_audit_prop(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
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

    let (_order, tickets) =
        create_paid_order_with_tickets(&event, &tier, "Initial", "initial@example.my", &["TKT-ORG001"]).await?;
    let (_other_order, other_tickets) =
        create_paid_order_with_tickets(&other_event, &other_tier, "Other", "other@example.my", &["TKT-ORG002"]).await?;

    let ticket = &tickets[0];
    let other_ticket = &other_tickets[0];
    let edit_path = format!("/dashboard/events/{}/tickets/{}", event.slug, ticket.id);
    let transfer_path = format!("/dashboard/events/{}/tickets/{}/transfers", event.slug, ticket.id);

    // Unauthenticated redirects to login.
    app.put(&edit_path)
        .form([("attendee_name", "X"), ("attendee_email", "x@example.my")])
        .await
        .assert_redirect_to("/login");
    app.post(&transfer_path)
        .form([("to_name", "X"), ("to_email", "x@example.my")])
        .await
        .assert_redirect_to("/login");

    // Non-owner is forbidden.
    app.put(&edit_path)
        .acting_as(&stranger)
        .json(json!({ "attendee_name": "X", "attendee_email": "x@example.my" }))
        .await
        .assert_forbidden();
    app.post(&transfer_path)
        .acting_as(&stranger)
        .json(json!({ "to_name": "X", "to_email": "x@example.my" }))
        .await
        .assert_forbidden();

    // Cross-event ticket returns 404.
    app.put(format!("/dashboard/events/{}/tickets/{}", event.slug, other_ticket.id))
        .acting_as(&owner)
        .json(json!({ "attendee_name": "X", "attendee_email": "x@example.my" }))
        .await
        .assert_not_found();
    app.post(format!(
        "/dashboard/events/{}/tickets/{}/transfers",
        event.slug, other_ticket.id
    ))
    .acting_as(&owner)
    .json(json!({ "to_name": "X", "to_email": "x@example.my" }))
    .await
    .assert_not_found();

    // Owner edits attendee details.
    app.put(&edit_path)
        .acting_as(&owner)
        .json(json!({ "attendee_name": "Edited Name", "attendee_email": "edited@example.my" }))
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));
    let edited = Ticket::find_or_fail(ticket.id).await?;
    assert_eq!(edited.attendee_name, "Edited Name");
    assert_eq!(edited.attendee_email, "edited@example.my");

    // Owner transfers ticket and dashboard surfaces recentTicketTransfers audit row.
    app.post(&transfer_path)
        .acting_as(&owner)
        .json(json!({ "to_name": "New Holder", "to_email": "new@example.my" }))
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));

    let moved = Ticket::find_or_fail(ticket.id).await?;
    let audit = TicketTransfer::query()
        .filter(TicketTransfer::ticket_id.eq(ticket.id))
        .first_or_fail()
        .await?;
    assert_eq!(audit.actor_user_id, Some(owner.id));
    assert_eq!(audit.actor_label, owner.name);
    assert_eq!(audit.new_code, moved.code);

    mail.assert_sent_to::<TicketTransferredMail>("new@example.my");

    let dash = app
        .get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    let transfers = dash
        .prop("recentTicketTransfers")
        .and_then(|v| v.as_array())
        .expect("recentTicketTransfers array");
    assert_eq!(transfers.len(), 1);
    assert_eq!(transfers[0]["new_code"], json!(moved.code));
    assert_eq!(transfers[0]["actor_label"], json!(owner.name));
    assert_eq!(transfers[0]["to_email"], json!("new@example.my"));

    Ok(())
}
