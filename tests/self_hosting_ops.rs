use app::config::ticketing::Ticketing;
use app::http::handlers::check_ins;
use app::models::{Event, EventQuestion, Order, OrderAnswer, OrderStatus, QuestionFieldType, Ticket, TicketTier, User};
use laravel::auth::social::{self, Provider};
use laravel::config::Env;
use laravel::hash;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{url, workflow};

#[laravel::test]
async fn voided_tickets_are_excluded_from_default_csv_and_attendance_counts(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        published: true,
        payment_provider: "manual_qr".to_owned(),
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;

    let paid_order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        buyer_name: "Active Buyer".to_owned(),
        buyer_email: "active@example.my".to_owned(),
        status: OrderStatus::Paid,
        paid_at: Some(laravel::now().timestamp()),
    })
    .await?;
    create!(Ticket::factory() {
        order: &paid_order,
        event: &event,
        ticket_tier: &tier,
        attendee_name: "Active Buyer".to_owned(),
        attendee_email: "active@example.my".to_owned(),
    })
    .await?;

    let voided_order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        buyer_name: "Voided Buyer".to_owned(),
        buyer_email: "voided@example.my".to_owned(),
        status: OrderStatus::Voided,
        voided_at: Some(laravel::now().timestamp()),
    })
    .await?;
    create!(Ticket::factory() {
        order: &voided_order,
        event: &event,
        ticket_tier: &tier,
        attendee_name: "Voided Buyer".to_owned(),
        attendee_email: "voided@example.my".to_owned(),
    })
    .await?;

    // Default CSV includes only paid tickets and adds order_status column.
    let csv = app
        .get(format!("/dashboard/events/{}/attendees.csv", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .text();
    assert!(csv.contains("order_status"));
    assert!(csv.contains("Active Buyer"));
    assert!(csv.contains(",paid,"));
    assert!(!csv.contains("Voided Buyer"));

    // Opt-in include_voided=true returns voided rows clearly labeled.
    let full_csv = app
        .get(format!(
            "/dashboard/events/{}/attendees.csv?include_voided=true",
            event.slug
        ))
        .acting_as(&owner)
        .await
        .assert_ok()
        .text();
    assert!(full_csv.contains("Active Buyer"));
    assert!(full_csv.contains("Voided Buyer"));
    assert!(full_csv.contains(",voided,"));

    // Paid-only ticket counts on homepage, dashboard, and scanner stats.
    let home = app.get("/").await.assert_ok().assert_inertia();
    assert_eq!(home.prop("stats").and_then(|s| s["ticketsIssued"].as_u64()), Some(1));

    let dash = app
        .get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(dash.prop("stats").and_then(|s| s["ticketsIssued"].as_u64()), Some(1));

    let scanner = app
        .get(format!("/events/{}/scanner", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(scanner.prop("stats").and_then(|s| s["issued"].as_u64()), Some(1));

    Ok(())
}

#[laravel::test]
async fn dashboard_groups_multi_currency_revenue_and_paginates_orders(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    let myr_event = create!(Event::factory().owned_by(&owner) {
        title: "KL Meetup".to_owned(),
        currency: "MYR".to_owned(),
    })
    .await?;
    let myr_tier = TicketTier::factory()
        .for_(TicketTier::event, &myr_event)
        .create()
        .await?;
    create!(Order::factory() {
        event: &myr_event,
        ticket_tier: &myr_tier,
        total_sen: 5000_i64,
        status: OrderStatus::Paid,
        paid_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let usd_event = create!(Event::factory().owned_by(&owner) {
        title: "NYC Meetup".to_owned(),
        currency: "USD".to_owned(),
    })
    .await?;
    let usd_tier = TicketTier::factory()
        .for_(TicketTier::event, &usd_event)
        .create()
        .await?;
    create!(Order::factory() {
        event: &usd_event,
        ticket_tier: &usd_tier,
        total_sen: 2500_i64,
        status: OrderStatus::Paid,
        paid_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let dash = app
        .get("/dashboard")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    let by_currency = dash
        .prop("summary")
        .and_then(|s| s["revenueByCurrency"].as_array())
        .expect("revenueByCurrency");
    assert_eq!(by_currency.len(), 2);
    assert_eq!(by_currency[0]["currency"], json!("MYR"));
    assert_eq!(by_currency[0]["amount_sen"], json!(5000));
    assert_eq!(by_currency[1]["currency"], json!("USD"));
    assert_eq!(by_currency[1]["amount_sen"], json!(2500));

    // Create 30 orders on myr_event to exercise pagination (25/page) and search.
    for idx in 0..30 {
        let buyer_name = if idx == 0 {
            "Needle Searchable".to_owned()
        } else {
            format!("Guest {idx}")
        };
        create!(Order::factory() {
            event: &myr_event,
            ticket_tier: &myr_tier,
            buyer_name,
            buyer_email: format!("guest{idx}@example.my"),
            status: OrderStatus::Paid,
            paid_at: Some(laravel::now().timestamp()),
        })
        .await?;
    }

    let page1 = app
        .get(format!("/dashboard/events/{}", myr_event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(page1.prop("orders").and_then(|v| v.as_array()).map(Vec::len), Some(25));
    assert_eq!(
        page1.prop("ordersPagination").and_then(|p| p["total"].as_u64()),
        Some(31)
    );
    assert_eq!(
        page1.prop("ordersPagination").and_then(|p| p["last_page"].as_u64()),
        Some(2)
    );

    let filtered = app
        .get(format!("/dashboard/events/{}?orders_q=Needle", myr_event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    let matched_orders = filtered
        .prop("orders")
        .and_then(|v| v.as_array())
        .expect("filtered orders");
    assert_eq!(matched_orders.len(), 1);
    assert_eq!(matched_orders[0]["buyer_name"], json!("Needle Searchable"));

    Ok(())
}

#[laravel::test]
async fn scanner_lookup_finds_attendees_beyond_200_ticket_initial_slice(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(300)
        .create()
        .await?;
    let order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        status: OrderStatus::Paid,
        paid_at: Some(laravel::now().timestamp()),
    })
    .await?;

    // First inserted ticket is the oldest id and falls outside the initial 200 DESC slice.
    create!(Ticket::factory() {
        order: &order,
        event: &event,
        ticket_tier: &tier,
        attendee_name: "Early Attendee Needle".to_owned(),
        attendee_email: "needle@example.my".to_owned(),
    })
    .await?;

    for idx in 0..205 {
        create!(Ticket::factory() {
            order: &order,
            event: &event,
            ticket_tier: &tier,
            attendee_name: format!("Crowd Guest {idx}"),
            attendee_email: format!("crowd{idx}@example.my"),
        })
        .await?;
    }

    // Unsigned lookup is rejected.
    app.post(format!("/api/events/{}/attendees/lookup", event.slug))
        .json(json!({ "query": "Needle" }))
        .await
        .assert_forbidden();

    let scanner = app
        .get(format!("/events/{}/scanner", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(scanner.prop("hasMoreAttendees"), Some(&json!(true)));
    assert_eq!(scanner.prop("totalAttendees"), Some(&json!(206)));
    let lookup_url = scanner
        .prop("lookupUrl")
        .and_then(|v| v.as_str())
        .expect("lookupUrl")
        .to_owned();

    let res = app.post(&lookup_url).json(json!({ "query": "Needle" })).await;
    res.assert_ok();
    let payload: serde_json::Value = serde_json::from_slice(res.bytes()).expect("valid json");
    assert_eq!(payload["total"], json!(1));
    assert_eq!(payload["attendees"][0]["attendee_name"], json!("Early Attendee Needle"));

    // Verify signed volunteer lookup works via temporary signed route too.
    let vol_lookup = url::temporary_signed_route(check_ins::lookup, 24.hours(), &event)?;
    app.post(&vol_lookup)
        .json(json!({ "query": "needle@example.my" }))
        .await
        .assert_ok()
        .assert_json(payload);

    Ok(())
}

#[laravel::test]
async fn homepage_separates_upcoming_and_past_events(app: Application) -> laravel::Result<()> {
    let now = laravel::now();
    let past = create!(Event::factory() {
        title: "Finished Meetup".to_owned(),
        starts_at: now.minus(10.days()).timestamp(),
        ends_at: Some(now.minus(10.days()).plus(2.hours()).timestamp()),
        published: true,
    })
    .await?;
    let upcoming = create!(Event::factory() {
        title: "Next Meetup".to_owned(),
        starts_at: now.plus(5.days()).timestamp(),
        ends_at: Some(now.plus(5.days()).plus(2.hours()).timestamp()),
        published: true,
    })
    .await?;

    let home = app.get("/").await.assert_ok().assert_inertia();
    let upcoming_rows = home.prop("events").and_then(|v| v.as_array()).expect("events");
    let past_rows = home.prop("pastEvents").and_then(|v| v.as_array()).expect("pastEvents");

    assert_eq!(upcoming_rows.len(), 1);
    assert_eq!(upcoming_rows[0]["slug"], json!(upcoming.slug));
    assert_eq!(past_rows.len(), 1);
    assert_eq!(past_rows[0]["slug"], json!(past.slug));

    Ok(())
}

#[laravel::test]
async fn organizer_can_update_profile_and_password_from_account_page(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        provider: Some(Provider::GOOGLE),
        provider_id: Some("attacker-oauth-id".to_owned()),
    })
    .await?;
    let other = User::factory().create().await?;

    app.get("/dashboard/account")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard/Account");

    // Changing email without current_password fails validation.
    app.put("/dashboard/account/profile")
        .acting_as(&user)
        .from("/dashboard/account")
        .form([("name", "Updated Name"), ("email", "changed@example.my")])
        .await
        .assert_redirect_back_with_errors(&["current_password"]);

    // Duplicate email rejected even with correct current_password.
    app.put("/dashboard/account/profile")
        .acting_as(&user)
        .from("/dashboard/account")
        .form([
            ("name", "Updated Name"),
            ("email", other.email.as_str()),
            ("current_password", "password"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    // Updating email clears email_verified_at and unlinks any stale OAuth provider link.
    app.put("/dashboard/account/profile")
        .acting_as(&user)
        .form([
            ("name", "New Organizer Name"),
            ("email", "NEW@Example.MY"),
            ("current_password", "password"),
        ])
        .await
        .assert_redirect_to("/dashboard/account");

    let updated = User::find_or_fail(user.id).await?;
    assert_eq!(updated.name, "New Organizer Name");
    assert_eq!(updated.email, "new@example.my");
    assert!(updated.email_verified_at.is_none());
    assert!(updated.provider.is_none());
    assert!(updated.provider_id.is_none());

    // Wrong current password rejected.
    app.put("/dashboard/account/password")
        .acting_as(&updated)
        .from("/dashboard/account")
        .form([
            ("current_password", "wrong-password"),
            ("password", "Str0ng!NewPass"),
            ("password_confirmation", "Str0ng!NewPass"),
        ])
        .await
        .assert_redirect_back_with_errors(&["current_password"]);

    // Correct current password updates hash.
    app.put("/dashboard/account/password")
        .acting_as(&updated)
        .form([
            ("current_password", "password"),
            ("password", "Str0ng!NewPass"),
            ("password_confirmation", "Str0ng!NewPass"),
        ])
        .await
        .assert_redirect_to("/dashboard/account");

    let reloaded = User::find_or_fail(user.id).await?;
    let stored_hash = reloaded.password.expect("password hash");
    assert!(hash::check("Str0ng!NewPass", &stored_hash).await);

    Ok(())
}

#[laravel::test]
async fn social_login_overwrites_stale_provider_on_unverified_account_and_csv_skips_phantom_columns(
    app: Application,
) -> laravel::Result<()> {
    // 1. Unverified user with stale provider/provider_id gets overwritten when real owner logs in via OAuth.
    let stale_user = create!(User::factory().unverified() {
        email: "victim@example.my".to_owned(),
        provider: Some(Provider::GITHUB),
        provider_id: Some("stale-attacker-id".to_owned()),
    })
    .await?;

    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("real-victim-google-id")
            .name("Real Victim")
            .verified_email("victim@example.my"),
    );

    app.get("/auth/google/callback").await.assert_redirect_to("/dashboard");
    let claimed = User::find_or_fail(stale_user.id).await?;
    assert_eq!(claimed.provider, Some(Provider::GOOGLE));
    assert_eq!(claimed.provider_id.as_deref(), Some("real-victim-google-id"));
    assert!(claimed.password.is_none());
    assert!(claimed.email_verified_at.is_some());

    // 2. Default attendees.csv does not emit phantom columns from deleted questions only on abandoned/voided orders.
    let owner = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(10)
        .create()
        .await?;

    let paid_order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        buyer_name: "Paid Guest".to_owned(),
        buyer_email: "paid@example.my".to_owned(),
        status: OrderStatus::Paid,
        paid_at: Some(laravel::now().timestamp()),
    })
    .await?;
    create!(Ticket::factory() {
        order: &paid_order,
        event: &event,
        ticket_tier: &tier,
        attendee_name: "Paid Guest".to_owned(),
        attendee_email: "paid@example.my".to_owned(),
    })
    .await?;

    let voided_order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        buyer_name: "Voided Guest".to_owned(),
        buyer_email: "voided@example.my".to_owned(),
        status: OrderStatus::Voided,
    })
    .await?;
    create!(Ticket::factory() {
        order: &voided_order,
        event: &event,
        ticket_tier: &tier,
        attendee_name: "Voided Guest".to_owned(),
        attendee_email: "voided@example.my".to_owned(),
    })
    .await?;

    let q = create!(EventQuestion {
        event_id: event.id,
        label: "Phantom Deleted Q".to_owned(),
        field_type: QuestionFieldType::Text,
        options_json: None::<String>,
        is_required: false,
        sort_order: 0_i32,
    })
    .await?;
    create!(OrderAnswer {
        order_id: voided_order.id,
        event_question_id: Some(q.id),
        question_label: "Phantom Deleted Q".to_owned(),
        answer_value: "Only On Voided".to_owned(),
    })
    .await?;
    app.delete(format!("/dashboard/events/{}/questions/{}", event.slug, q.id))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let default_csv = app
        .get(format!("/dashboard/events/{}/attendees.csv", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .text();
    assert!(!default_csv.contains("Phantom Deleted Q"));

    let full_csv = app
        .get(format!(
            "/dashboard/events/{}/attendees.csv?include_voided=true",
            event.slug
        ))
        .acting_as(&owner)
        .await
        .assert_ok()
        .text();
    assert!(full_csv.contains("Phantom Deleted Q"));

    Ok(())
}

#[laravel::test]
async fn zero_decimal_jpy_fixed_promo_code_applies_exact_yen_amount(app: Application) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        title: "Tokyo Rust Meetup".to_owned(),
        currency: "JPY".to_owned(),
        timezone: "Asia/Tokyo".to_owned(),
        published: true,
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        price_sen: 2000_i64,
        capacity: 10_i32,
        remaining: 10_i32,
    })
    .await?;

    app.post(format!("/dashboard/events/{}/promo-codes", event.slug))
        .acting_as(&owner)
        .json(json!({
            "code": "YEN500",
            "discount_type": "fixed",
            "discount_value": 500,
        }))
        .await
        .assert_redirect();

    app.post(format!("/api/events/{}/reserve", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Kenji",
            "buyer_email": "kenji@example.jp",
            "quantity": 1,
            "promo_code": "YEN500",
        }))
        .await
        .assert_created();

    let order = Order::first_where(Order::buyer_email.eq("kenji@example.jp"))
        .await?
        .expect("order created");
    assert_eq!(order.discount_sen, 500);
    assert_eq!(order.total_sen, 1500);

    Ok(())
}

#[laravel::test]
async fn cli_commands_create_user_and_reset_password(app: Application) -> laravel::Result<()> {
    app.command_args([
        "users:create",
        "Second Organizer",
        "second@club.org",
        "--password",
        "Str0ng!Pass123",
        "--admin",
    ])
    .await
    .assert_successful();

    let created = User::first_where(User::email.eq("second@club.org"))
        .await?
        .expect("user created");
    assert!(created.is_admin);
    assert!(created.email_verified_at.is_some());
    assert!(hash::check("Str0ng!Pass123", created.password.as_ref().expect("hash")).await);

    // Duplicate email exits cleanly with failure code.
    app.command_args([
        "users:create",
        "Duplicate",
        "second@club.org",
        "--password",
        "Str0ng!Pass123",
    ])
    .await
    .assert_failed();

    app.command_args([
        "users:reset-password",
        "second@club.org",
        "--password",
        "An0ther!Pass456",
    ])
    .await
    .assert_successful();

    let reset = User::find_or_fail(created.id).await?;
    assert!(hash::check("An0ther!Pass456", reset.password.as_ref().expect("hash")).await);

    Ok(())
}

#[laravel::test]
fn brand_color_config_validates_hex_and_rejects_css_injection() {
    let valid = app::configure()
        .replace_env(Env::from_iter([("TICKET_BRAND_COLOR", "#6366F1")]))
        .create();
    assert_eq!(
        valid
            .config()
            .section::<Ticketing>()
            .normalized_brand_color()
            .as_deref(),
        Some("#6366f1")
    );

    let invalid = app::configure()
        .replace_env(Env::from_iter([(
            "TICKET_BRAND_COLOR",
            "red;background:url(https://evil.test)",
        )]))
        .create();
    assert!(
        invalid
            .config()
            .section::<Ticketing>()
            .normalized_brand_color()
            .is_none()
    );
}
