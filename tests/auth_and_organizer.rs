use app::http::handlers::check_ins;
use app::models::{Event, Order, OrderStatus, Ticket, TicketTier, User};
use laravel::auth::social::{self, Provider};
use laravel::testing::prelude::*;
use laravel::{url, workflow};

#[laravel::test]
async fn guests_are_redirected_to_login_from_organizer_routes(app: Application) -> laravel::Result<()> {
    app.get("/dashboard").await.assert_redirect_to("/login");
    app.get("/events/create").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn people_can_sign_up_and_log_in_with_google_social_login(app: Application) -> laravel::Result<()> {
    let social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-my-123")
            .name("Aiman Organizer")
            .verified_email("aiman.org@example.my"),
    );

    app.get("/auth/google/redirect").await.assert_redirect();
    social.assert_redirected(Provider::GOOGLE);

    let response = app.get("/auth/google/callback").await;
    response.assert_redirect_to("/dashboard");

    app.get("/dashboard")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard/Index");

    app.assert_database_has(
        "users",
        json!({
            "email": "aiman.org@example.my",
            "provider_id": "google-my-123",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn cancelled_social_login_redirects_cleanly_to_login(app: Application) {
    let _social = social::fake().denied(Provider::GITHUB);

    app.get("/auth/github/callback").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn event_policy_blocks_other_organizers_from_managing_or_scanning(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let intruder = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;

    app.get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard/EventShow");

    app.get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&intruder)
        .await
        .assert_forbidden();

    app.get(format!("/events/{}/scanner", event.slug))
        .acting_as(&intruder)
        .await
        .assert_forbidden();

    app.post(format!("/dashboard/events/{}/duplicate", event.slug))
        .acting_as(&intruder)
        .await
        .assert_forbidden();

    // A volunteer with a temporary signed link can open the scanner without signing in.
    let signed_scanner = url::temporary_signed_route(check_ins::index, 24.hours(), &event)?;
    app.get(&signed_scanner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Events/Scanner");

    Ok(())
}

#[laravel::test]
async fn organizer_can_approve_manual_qr_orders_duplicate_events_and_export_csv(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(15)
        .create()
        .await?;

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Nurul Ain",
            "buyer_email": "nurul@example.my",
            "quantity": 2,
        }))
        .await
        .assert_created();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("pending order exists");

    // Organizer approves the manual DuitNow QR transfer in 1 click.
    app.post(format!("/dashboard/orders/{}/approve", order.reference))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let approved = Order::find_or_fail(order.id).await?;
    assert_eq!(approved.status, OrderStatus::Paid);
    assert_eq!(Ticket::query().filter(Ticket::order_id.eq(order.id)).count().await?, 2);

    // Organizer exports attendees as CSV.
    let csv = app
        .get(format!("/dashboard/events/{}/attendees.csv", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .text();
    assert!(csv.contains("Nurul Ain"));
    assert!(csv.contains("nurul@example.my"));

    // Organizer saves encrypted gateway secret in payment settings.
    app.put("/dashboard/payment-settings")
        .acting_as(&owner)
        .form([
            ("default_payment_provider", "toyyibpay"),
            ("payment_instructions", "Pay via ToyyibPay FPX"),
            ("payment_gateway_secret", "super-secret-toyyib-key-0123456789abcdef"),
        ])
        .await
        .assert_redirect();

    let reloaded = User::find_or_fail(owner.id).await?;
    assert_eq!(reloaded.default_payment_provider, "toyyibpay");
    assert_eq!(
        reloaded.payment_gateway_secret.as_deref().map(String::as_str),
        Some("super-secret-toyyib-key-0123456789abcdef")
    );

    // Organizer duplicates event for next week.
    app.post(format!("/dashboard/events/{}/duplicate", event.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();

    assert_eq!(
        Event::query().filter(Event::user_id.eq(Some(owner.id))).count().await?,
        2
    );

    Ok(())
}
