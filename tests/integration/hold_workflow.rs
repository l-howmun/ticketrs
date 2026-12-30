use app::actions::orders::{self, ReserveRequest};
use app::models::{Event, Order, OrderStatus, Ticket, TicketTier};
use app::workflows::{HoldOutcome, HoldReservation, PaymentSignal, payment_token};
use laravel::testing::prelude::*;
use laravel::workflow;

#[laravel::test]
async fn hold_workflow_expires_and_returns_inventory_after_timeout(app: Application) -> laravel::Result<()> {
    let event = Event::factory().create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;

    let order = {
        let _fake = workflow::fake();
        orders::reserve(ReserveRequest {
            event_id: event.id,
            ticket_tier_id: tier.id,
            buyer_name: "Timeout Buyer".to_owned(),
            buyer_email: "timeout@example.my".to_owned(),
            quantity: 3,
            client_ip: "203.0.113.10".to_owned(),
            promo_code: None,
            access_code: None,
            answers: Default::default(),
            addons: Default::default(),
        })
        .await
        .expect("reservation should succeed")
    };

    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 7);

    let token = payment_token(order.id);
    let run = app
        .workflow(HoldReservation {
            order_id: order.id,
            hold_seconds: 600,
        })
        .await;

    run.assert_waiting_for(&token);

    // Travel past the 10-minute hold window without receiving payment.
    app.travel(11.minutes());
    run.advance().await.assert_completed_with(HoldOutcome::Expired);

    let updated_order = Order::find_or_fail(order.id).await?;
    let updated_tier = TicketTier::find_or_fail(tier.id).await?;

    assert_eq!(updated_order.status, OrderStatus::Expired);
    assert_eq!(updated_tier.remaining, 10);

    Ok(())
}

#[laravel::test]
async fn hold_workflow_confirms_and_issues_tickets_on_payment_signal(app: Application) -> laravel::Result<()> {
    let event = Event::factory().create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;

    let order = {
        let _fake = workflow::fake();
        orders::reserve(ReserveRequest {
            event_id: event.id,
            ticket_tier_id: tier.id,
            buyer_name: "Paid Buyer".to_owned(),
            buyer_email: "paid@example.my".to_owned(),
            quantity: 2,
            client_ip: "203.0.113.10".to_owned(),
            promo_code: None,
            access_code: None,
            answers: Default::default(),
            addons: Default::default(),
        })
        .await
        .expect("reservation should succeed")
    };

    let token = payment_token(order.id);
    let run = app
        .workflow(HoldReservation {
            order_id: order.id,
            hold_seconds: 600,
        })
        .await;

    run.assert_waiting_for(&token);

    run.resume(
        token,
        PaymentSignal::Paid {
            provider: "duitnow_qr".to_owned(),
            provider_ref: "DN-123456".to_owned(),
        },
    )
    .await
    .assert_step_ran("confirm order and issue tickets")
    .assert_completed_with(HoldOutcome::Paid);

    let updated_order = Order::find_or_fail(order.id).await?;
    let issued_count = Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?;

    assert_eq!(updated_order.status, OrderStatus::Paid);
    assert_eq!(issued_count, 2);

    Ok(())
}
