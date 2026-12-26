use app::actions::event_series::shift_timestamp_by_cadence;
use app::models::{Event, EventQuestion, EventSeries, QuestionFieldType, SeriesCadence, TicketTier, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn moderated_app() -> Application {
    app::testing::configure()
        .with_env("TICKET_REQUIRE_ORGANIZER_APPROVAL", "true")
        .create()
}

#[test]
fn shift_timestamp_by_cadence_handles_weekly_biweekly_monthly_and_dst() {
    let kl_jan31: Timestamp = "2027-01-31T12:00:00Z".parse().expect("valid timestamp"); // 20:00 MYT
    assert_eq!(
        shift_timestamp_by_cadence(kl_jan31, "Asia/Kuala_Lumpur", SeriesCadence::Weekly, 1)
            .expect("weekly shift")
            .to_string(),
        "2027-02-07T12:00:00Z"
    );
    assert_eq!(
        shift_timestamp_by_cadence(kl_jan31, "Asia/Kuala_Lumpur", SeriesCadence::Biweekly, 1)
            .expect("biweekly shift")
            .to_string(),
        "2027-02-14T12:00:00Z"
    );
    // Shifting from anchor clamps Feb 28 in non-leap 2027, then returns to Mar 31.
    assert_eq!(
        shift_timestamp_by_cadence(kl_jan31, "Asia/Kuala_Lumpur", SeriesCadence::Monthly, 1)
            .expect("monthly +1")
            .to_string(),
        "2027-02-28T12:00:00Z"
    );
    assert_eq!(
        shift_timestamp_by_cadence(kl_jan31, "Asia/Kuala_Lumpur", SeriesCadence::Monthly, 2)
            .expect("monthly +2")
            .to_string(),
        "2027-03-31T12:00:00Z"
    );

    // Leap year 2028 clamps to Feb 29, then returns to Mar 31.
    let leap_jan31: Timestamp = "2028-01-31T12:00:00Z".parse().expect("valid timestamp");
    assert_eq!(
        shift_timestamp_by_cadence(leap_jan31, "Asia/Kuala_Lumpur", SeriesCadence::Monthly, 1)
            .expect("leap monthly +1")
            .to_string(),
        "2028-02-29T12:00:00Z"
    );
    assert_eq!(
        shift_timestamp_by_cadence(leap_jan31, "Asia/Kuala_Lumpur", SeriesCadence::Monthly, 2)
            .expect("leap monthly +2")
            .to_string(),
        "2028-03-31T12:00:00Z"
    );

    // DST transition in America/New_York (spring forward on 2027-03-14) preserves local wall-clock hour (19:00).
    let ny_before_dst: Timestamp = "2027-03-10T00:00:00Z".parse().expect("valid timestamp"); // 2027-03-09 19:00 EST (-05:00)
    let ny_after_dst = shift_timestamp_by_cadence(ny_before_dst, "America/New_York", SeriesCadence::Weekly, 1)
        .expect("ny weekly shift");
    assert_eq!(ny_after_dst.to_string(), "2027-03-16T23:00:00Z"); // 2027-03-16 19:00 EDT (-04:00)
}

#[laravel::test]
async fn generating_and_appending_weekly_series_clones_tiers_windows_questions_and_numbers_sequentially(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let starts_at = Timestamp::from_second(laravel::now().plus(14.days()).timestamp().as_second())?;
    let ends_at = starts_at.plus(2.hours());
    let sales_start_at = starts_at.minus(7.days());
    let sales_end_at = starts_at.minus(1.hour());

    let source = create!(Event::factory().owned_by(&owner) {
        title: "KL Rust Night".to_owned(),
        starts_at,
        ends_at: Some(ends_at),
        timezone: "Asia/Kuala_Lumpur".to_owned(),
        max_capacity: Some(80_i32),
        send_reminders: false,
        published: true,
    })
    .await?;

    create!(TicketTier::factory().for_(TicketTier::event, &source) {
        name: "General".to_owned(),
        price_sen: 2500_i64,
        capacity: 50_i32,
        remaining: 12_i32, // sold 38 on source; clones must reset to 50
        sales_start_at: Some(sales_start_at),
        sales_end_at: Some(sales_end_at),
        is_hidden: true,
        access_code: Some("VIPSERIES".to_owned()),
    })
    .await?;

    create!(EventQuestion {
        event_id: source.id,
        label: "T-shirt size".to_owned(),
        field_type: QuestionFieldType::Text,
        options_json: None::<String>,
        is_required: true,
        sort_order: 0_i32,
    })
    .await?;

    // First batch creates series + links source as #1 + generates #2..#4.
    app.post(format!("/dashboard/events/{}/series", source.slug))
        .acting_as(&owner)
        .json(json!({
            "cadence": "weekly",
            "count": 3,
            "publish": true,
        }))
        .await
        .assert_redirect();

    let updated_source = Event::find_or_fail(source.id).await?;
    let series_id = updated_source.series_id.expect("source linked to series");
    assert_eq!(updated_source.series_position, Some(1));
    assert_eq!(EventSeries::query().count().await?, 1);

    let batch_one = Event::query()
        .filter(Event::series_id.eq(Some(series_id)))
        .order_by(Event::series_position.asc())
        .get()
        .await?;
    assert_eq!(batch_one.len(), 4);

    let occ2 = &batch_one[1];
    assert_eq!(occ2.series_position, Some(2));
    assert_eq!(occ2.starts_at, starts_at.plus(7.days()));
    assert_eq!(occ2.ends_at, Some(ends_at.plus(7.days())));
    assert_eq!(occ2.max_capacity, Some(80));
    assert!(!occ2.send_reminders);
    assert!(occ2.published);

    let occ2_tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(occ2.id))
        .get()
        .await?;
    assert_eq!(occ2_tiers.len(), 1);
    assert_eq!(occ2_tiers[0].capacity, 50);
    assert_eq!(occ2_tiers[0].remaining, 50);
    assert_eq!(occ2_tiers[0].sales_start_at, Some(sales_start_at.plus(7.days())));
    assert_eq!(occ2_tiers[0].sales_end_at, Some(sales_end_at.plus(7.days())));
    assert!(occ2_tiers[0].is_hidden);
    assert_eq!(occ2_tiers[0].access_code.as_deref(), Some("VIPSERIES"));

    let occ2_questions = EventQuestion::query()
        .filter(EventQuestion::event_id.eq(occ2.id))
        .get()
        .await?;
    assert_eq!(occ2_questions.len(), 1);
    assert_eq!(occ2_questions[0].label, "T-shirt size");

    // Second batch appends #5 and #6 anchored from #4 without creating a second series.
    app.post(format!("/dashboard/events/{}/series", updated_source.slug))
        .acting_as(&owner)
        .json(json!({
            "cadence": "weekly",
            "count": 2,
            "publish": false,
        }))
        .await
        .assert_redirect();

    assert_eq!(EventSeries::query().count().await?, 1);
    let all_occurrences = Event::query()
        .filter(Event::series_id.eq(Some(series_id)))
        .order_by(Event::series_position.asc())
        .get()
        .await?;
    assert_eq!(all_occurrences.len(), 6);
    assert_eq!(all_occurrences[4].series_position, Some(5));
    assert_eq!(all_occurrences[4].starts_at, starts_at.plus(28.days()));
    assert!(!all_occurrences[4].published);
    assert_eq!(all_occurrences[5].series_position, Some(6));
    assert_eq!(all_occurrences[5].starts_at, starts_at.plus(35.days()));
    assert!(!all_occurrences[5].published);

    // Dashboard exposes full series list with current occurrence highlighted.
    let dash = app
        .get(format!("/dashboard/events/{}", updated_source.slug))
        .acting_as(&owner)
        .await;
    dash.assert_ok();
    let dash_page = dash.assert_inertia();
    let series_prop = dash_page.prop("eventSeries").expect("eventSeries prop");
    assert_eq!(series_prop["cadence"], json!("weekly"));
    let occs = series_prop["occurrences"].as_array().expect("occurrences array");
    assert_eq!(occs.len(), 6);
    assert_eq!(occs[0]["is_current"], json!(true));
    assert_eq!(occs[1]["is_current"], json!(false));

    Ok(())
}

#[laravel::test]
async fn public_event_page_lists_only_upcoming_published_sibling_occurrences(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let series = create!(EventSeries {
        user_id: owner.id,
        title: "Penang Tech Talks".to_owned(),
        slug: "penang-tech-talks-series".to_owned(),
        cadence: SeriesCadence::Biweekly,
    })
    .await?;

    let past = create!(Event::factory().owned_by(&owner) {
        series_id: Some(series.id),
        series_position: Some(1_i32),
        title: "Penang Tech Talks".to_owned(),
        starts_at: laravel::now().minus(7.days()).timestamp(),
        published: true,
    })
    .await?;
    let current = create!(Event::factory().owned_by(&owner) {
        series_id: Some(series.id),
        series_position: Some(2_i32),
        title: "Penang Tech Talks".to_owned(),
        starts_at: laravel::now().plus(7.days()).timestamp(),
        published: true,
    })
    .await?;
    let upcoming_pub = create!(Event::factory().owned_by(&owner) {
        series_id: Some(series.id),
        series_position: Some(3_i32),
        title: "Penang Tech Talks".to_owned(),
        starts_at: laravel::now().plus(21.days()).timestamp(),
        published: true,
    })
    .await?;
    let _upcoming_draft = create!(Event::factory().owned_by(&owner) {
        series_id: Some(series.id),
        series_position: Some(4_i32),
        title: "Penang Tech Talks".to_owned(),
        starts_at: laravel::now().plus(35.days()).timestamp(),
        published: false,
    })
    .await?;

    let res = app.get(format!("/events/{}", current.slug)).await;
    res.assert_ok();
    let page = res.assert_inertia();
    let siblings = page
        .prop("seriesEvents")
        .expect("seriesEvents prop")
        .as_array()
        .expect("array");
    assert_eq!(siblings.len(), 1);
    assert_eq!(siblings[0]["slug"], json!(upcoming_pub.slug));
    assert_ne!(siblings[0]["slug"], json!(past.slug));
    assert_ne!(siblings[0]["slug"], json!(current.slug));

    Ok(())
}

#[laravel::test]
async fn series_generation_blocks_non_owners(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;

    app.post(format!("/dashboard/events/{}/series", event.slug))
        .acting_as(&stranger)
        .json(json!({
            "cadence": "monthly",
            "count": 2,
            "publish": false,
        }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = moderated_app)]
async fn unapproved_organizer_cannot_generate_published_series_but_can_generate_drafts(
    app: Application,
) -> laravel::Result<()> {
    let pending = create!(User::factory() {
        is_approved_organizer: false,
        is_admin: false,
    })
    .await?;
    let event = create!(Event::factory().owned_by(&pending) {
        published: false,
    })
    .await?;
    TicketTier::factory().for_(TicketTier::event, &event).create().await?;

    app.post(format!("/dashboard/events/{}/series", event.slug))
        .acting_as(&pending)
        .json(json!({
            "cadence": "weekly",
            "count": 2,
            "publish": true,
        }))
        .await
        .assert_invalid(&["publish"]);

    app.post(format!("/dashboard/events/{}/series", event.slug))
        .acting_as(&pending)
        .json(json!({
            "cadence": "weekly",
            "count": 2,
            "publish": false,
        }))
        .await
        .assert_redirect();

    let created = Event::query().filter(Event::user_id.eq(Some(pending.id))).get().await?;
    assert_eq!(created.len(), 3);
    assert!(created.iter().all(|row| !row.published));

    Ok(())
}
