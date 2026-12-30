use app::models::{Event, Order, OrderAddon, OrderStatus, Ticket, TicketTier, User};
use app::support::csv::format_minor_units;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[test]
fn format_minor_units_handles_zero_and_two_decimal_currencies_exactly() {
    assert_eq!(format_minor_units(1250, "MYR"), "12.50");
    assert_eq!(format_minor_units(5, "USD"), "0.05");
    assert_eq!(format_minor_units(-250, "SGD"), "-2.50");
    assert_eq!(format_minor_units(3500, "JPY"), "3500");
    assert_eq!(format_minor_units(15000, "KRW"), "15000");
    assert_eq!(format_minor_units(50000, "VND"), "50000");
}

#[laravel::test]
async fn event_analytics_and_csv_exports_compute_metrics_buckets_auth_and_neutralize_formulas(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        title: "=Summits Conf".to_owned(),
        city: "+Kuala Lumpur".to_owned(),
        currency: "MYR".to_owned(),
        timezone: "Asia/Kuala_Lumpur".to_owned(), // UTC+8
        payment_provider: "stripe".to_owned(),
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "General".to_owned(),
        price_sen: 5000_i64,
        capacity: 10_i32,
        remaining: 7_i32,
    })
    .await?;

    // Paid order with discount (1000) and add-on (2000): gross=10000, net=11000.
    let paid_order = create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        buyer_name: "=Alice".to_owned(),
        buyer_email: "alice@example.my".to_owned(),
        quantity: 2_i32,
        unit_price_sen: 5000_i64,
        discount_sen: 1000_i64,
        addons_total_sen: 2000_i64,
        total_sen: 11000_i64,
        promo_code: Some("SAVE10".to_owned()),
        status: OrderStatus::Paid,
        paid_at: Some("2027-02-01T10:00:00Z".parse::<Timestamp>().expect("ts")),
        payment_provider: Some("stripe".to_owned()),
        payment_ref: Some("pi_123".to_owned()),
    })
    .await?;
    create!(OrderAddon {
        order_id: paid_order.id,
        event_addon_id: None::<i64>,
        addon_name: "@Tee".to_owned(),
        unit_price_sen: 2000_i64,
        quantity: 1_i32,
        total_sen: 2000_i64,
    })
    .await?;

    // Expired order (counts in conversion denominator: 1 paid / (1 paid + 1 expired) = 50.0%).
    create!(Order::factory() {
        event: &event,
        ticket_tier: &tier,
        quantity: 1_i32,
        unit_price_sen: 5000_i64,
        total_sen: 5000_i64,
        status: OrderStatus::Expired,
    })
    .await?;

    // 2 paid tickets: 1 checked in at 10:07 UTC (= 18:07 MYT -> bucket 18:00), 1 not checked in (50.0% check-in rate).
    let check_in_ts: Timestamp = "2027-02-01T10:07:00Z".parse().expect("ts");
    create!(Ticket::factory() {
        order: &paid_order,
        event: &event,
        ticket_tier: &tier,
        checked_in_at: Some(check_in_ts),
    })
    .await?;
    create!(Ticket::factory() {
        order: &paid_order,
        event: &event,
        ticket_tier: &tier,
        checked_in_at: None::<Timestamp>,
    })
    .await?;

    // Dashboard prop assertions.
    let dash = app
        .get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .await;
    dash.assert_ok();
    let page = dash.assert_inertia();
    let analytics = page.prop("analytics").expect("analytics prop");
    assert_eq!(analytics["conversion"]["paid_orders"], json!(1));
    assert_eq!(analytics["conversion"]["expired_orders"], json!(1));
    assert_eq!(analytics["conversion"]["conversion_rate_pct"], json!(50.0));
    assert_eq!(analytics["conversion"]["check_in_rate_pct"], json!(50.0));
    assert_eq!(analytics["gross_ticket_sen"], json!(10000));
    assert_eq!(analytics["discount_sen"], json!(1000));
    assert_eq!(analytics["addons_sen"], json!(2000));
    assert_eq!(analytics["net_revenue_sen"], json!(11000));
    assert_eq!(analytics["arrival_curve"][0]["label"], json!("18:00"));
    assert_eq!(analytics["arrival_curve"][0]["count"], json!(1));
    assert_eq!(analytics["arrival_curve"][0]["cumulative_pct"], json!(50.0));

    // Auth guards on per-event exports.
    app.get(format!("/dashboard/events/{}/orders.csv", event.slug))
        .await
        .assert_redirect();
    app.get(format!("/dashboard/events/{}/orders.csv", event.slug))
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    app.get(format!("/dashboard/events/{}/check-ins.csv", event.slug))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    // orders.csv content + formula neutralization.
    let orders_csv = app
        .get(format!("/dashboard/events/{}/orders.csv", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .text();
    assert!(orders_csv.contains("reference,created_at,paid_at,status,buyer_name"));
    assert!(orders_csv.contains("'=Alice"));
    assert!(orders_csv.contains("10000,1000,2000,11000,110.00,MYR,stripe,pi_123,'@Tee × 1"));

    // check-ins.csv content.
    let checkins_csv = app
        .get(format!("/dashboard/events/{}/check-ins.csv", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .text();
    assert!(checkins_csv.contains("bucket_start_utc,local_time,timezone,arrivals,cumulative_arrivals,cumulative_pct"));
    assert!(checkins_csv.contains("2027-02-01T10:00:00Z,18:00,Asia/Kuala_Lumpur,1,1,50.0"));

    Ok(())
}

#[laravel::test]
async fn portfolio_events_csv_enforces_tenant_isolation_admin_visibility_and_jpy_formatting(
    app: Application,
) -> laravel::Result<()> {
    let admin = create!(User::factory() { is_admin: true }).await?;
    let owner_a = User::factory().create().await?;
    let owner_b = User::factory().create().await?;

    let ev_a = create!(Event::factory().owned_by(&owner_a) {
        title: "=Owner A Event".to_owned(),
        city: "+Tokyo".to_owned(),
        currency: "JPY".to_owned(),
    })
    .await?;
    let tier_a = create!(TicketTier::factory().for_(TicketTier::event, &ev_a) {
        price_sen: 3500_i64,
        capacity: 10_i32,
        remaining: 9_i32,
    })
    .await?;
    let order_a = create!(Order::factory() {
        event: &ev_a,
        ticket_tier: &tier_a,
        quantity: 1_i32,
        unit_price_sen: 3500_i64,
        total_sen: 3500_i64,
        status: OrderStatus::Paid,
    })
    .await?;
    create!(Ticket::factory() {
        order: &order_a,
        event: &ev_a,
        ticket_tier: &tier_a,
    })
    .await?;

    let ev_b = create!(Event::factory().owned_by(&owner_b) {
        title: "Owner B Private Event".to_owned(),
        currency: "MYR".to_owned(),
    })
    .await?;
    let tier_b = create!(TicketTier::factory().for_(TicketTier::event, &ev_b) {
        price_sen: 8000_i64,
        capacity: 10_i32,
        remaining: 9_i32,
    })
    .await?;
    create!(Order::factory() {
        event: &ev_b,
        ticket_tier: &tier_b,
        quantity: 1_i32,
        unit_price_sen: 8000_i64,
        total_sen: 8000_i64,
        status: OrderStatus::Paid,
    })
    .await?;

    // Organizer A only sees Owner A Event (JPY formatted without decimals).
    let csv_a = app
        .get("/dashboard/reports/events.csv")
        .acting_as(&owner_a)
        .await
        .assert_ok()
        .text();
    assert!(csv_a.contains("'=Owner A Event"));
    assert!(csv_a.contains("'+Tokyo"));
    assert!(csv_a.contains(",3500,3500\n"));
    assert!(!csv_a.contains("Owner B Private Event"));

    // Admin sees both events (MYR formatted with 2 decimals).
    let csv_admin = app
        .get("/dashboard/reports/events.csv")
        .acting_as(&admin)
        .await
        .assert_ok()
        .text();
    assert!(csv_admin.contains("'=Owner A Event"));
    assert!(csv_admin.contains("Owner B Private Event"));
    assert!(csv_admin.contains(",8000,80.00\n"));

    Ok(())
}
