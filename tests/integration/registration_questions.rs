use app::models::{Event, EventQuestion, Order, OrderAnswer, QuestionFieldType, TicketTier, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::workflow;

#[laravel::test]
async fn organizer_can_crud_questions_and_enforce_guards(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let intruder = User::factory().create().await?;
    let event = Event::factory().owned_by(&owner).create().await?;
    let other_event = Event::factory().owned_by(&owner).create().await?;

    // Unauthenticated web requests redirect to login; JSON requests get 401.
    app.post(format!("/dashboard/events/{}/questions", event.slug))
        .form([("label", "Company"), ("field_type", "text")])
        .await
        .assert_redirect_to("/login");

    app.post(format!("/dashboard/events/{}/questions", event.slug))
        .json(json!({
            "label": "Company",
            "field_type": "text",
        }))
        .await
        .assert_unauthorized();

    // Non-owner is blocked by EventPolicy::manage.
    app.post(format!("/dashboard/events/{}/questions", event.slug))
        .acting_as(&intruder)
        .json(json!({
            "label": "Company",
            "field_type": "text",
        }))
        .await
        .assert_forbidden();

    // Validation: select requires 2-20 non-empty trimmed unique options (<= 100 chars each).
    app.post(format!("/dashboard/events/{}/questions", event.slug))
        .acting_as(&owner)
        .json(json!({
            "label": "T-shirt size",
            "field_type": "select",
            "options": ["Only one"],
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["options"]);

    app.post(format!("/dashboard/events/{}/questions", event.slug))
        .acting_as(&owner)
        .json(json!({
            "label": "T-shirt size",
            "field_type": "select",
            "options": ["Medium", " medium "],
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["options"]);

    app.post(format!("/dashboard/events/{}/questions", event.slug))
        .acting_as(&owner)
        .json(json!({
            "label": "T-shirt size",
            "field_type": "select",
            "options": ["Small", "   "],
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["options.1"]);

    let long_option = "x".repeat(101);
    app.post(format!("/dashboard/events/{}/questions", event.slug))
        .acting_as(&owner)
        .json(json!({
            "label": "T-shirt size",
            "field_type": "select",
            "options": ["Small", long_option],
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["options"]);

    let twenty_one: Vec<String> = (1..=21).map(|i| format!("Option {i}")).collect();
    app.post(format!("/dashboard/events/{}/questions", event.slug))
        .acting_as(&owner)
        .json(json!({
            "label": "Many choices",
            "field_type": "select",
            "options": twenty_one,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["options"]);

    // Validation: label required and <= 160 chars.
    app.post(format!("/dashboard/events/{}/questions", event.slug))
        .acting_as(&owner)
        .json(json!({
            "label": "   ",
            "field_type": "text",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["label"]);

    let long_label = "a".repeat(161);
    app.post(format!("/dashboard/events/{}/questions", event.slug))
        .acting_as(&owner)
        .json(json!({
            "label": long_label,
            "field_type": "text",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["label"]);

    // Valid create for text, select, and checkbox.
    app.post(format!("/dashboard/events/{}/questions", event.slug))
        .acting_as(&owner)
        .json(json!({
            "label": "Dietary preference",
            "field_type": "select",
            "options": ["  Halal ", "Vegetarian", "Vegan"],
            "is_required": true,
            "sort_order": 1,
        }))
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));

    let created = EventQuestion::first_where(EventQuestion::event_id.eq(event.id))
        .await?
        .expect("question created");
    assert_eq!(created.label, "Dietary preference");
    assert_eq!(created.field_type, QuestionFieldType::Select);
    assert!(created.is_required);
    assert_eq!(created.sort_order, 1);
    assert_eq!(created.options(), vec!["Halal", "Vegetarian", "Vegan"]);

    // Non-owner blocked on update and destroy.
    app.put(format!("/dashboard/events/{}/questions/{}", event.slug, created.id))
        .acting_as(&intruder)
        .json(json!({
            "label": "Hijacked",
            "field_type": "text",
        }))
        .await
        .assert_forbidden();

    app.delete(format!("/dashboard/events/{}/questions/{}", event.slug, created.id))
        .acting_as(&intruder)
        .await
        .assert_forbidden();

    // Cross-event tampering rejected with 404.
    app.put(format!(
        "/dashboard/events/{}/questions/{}",
        other_event.slug, created.id
    ))
    .acting_as(&owner)
    .json(json!({
        "label": "Cross event edit",
        "field_type": "text",
    }))
    .await
    .assert_not_found();

    app.delete(format!(
        "/dashboard/events/{}/questions/{}",
        other_event.slug, created.id
    ))
    .acting_as(&owner)
    .await
    .assert_not_found();

    // Valid update.
    app.put(format!("/dashboard/events/{}/questions/{}", event.slug, created.id))
        .acting_as(&owner)
        .json(json!({
            "label": "Meal choice",
            "field_type": "select",
            "options": ["Standard", "Vegetarian"],
            "is_required": false,
            "sort_order": 5,
        }))
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));

    let updated = EventQuestion::find_or_fail(created.id).await?;
    assert_eq!(updated.label, "Meal choice");
    assert_eq!(updated.options(), vec!["Standard", "Vegetarian"]);
    assert!(!updated.is_required);
    assert_eq!(updated.sort_order, 5);

    // Max-15 guard: seed 14 more questions (total 15), 16th must fail.
    for i in 1..15 {
        create!(EventQuestion {
            event_id: event.id,
            label: format!("Extra question {i}"),
            field_type: QuestionFieldType::Text,
            options_json: None::<String>,
            is_required: false,
            sort_order: 10 + i,
        })
        .await?;
    }

    app.post(format!("/dashboard/events/{}/questions", event.slug))
        .acting_as(&owner)
        .json(json!({
            "label": "Sixteenth question",
            "field_type": "text",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["label"]);

    // Valid delete.
    app.delete(format!("/dashboard/events/{}/questions/{}", event.slug, created.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));

    assert!(EventQuestion::find(created.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn duplicating_event_copies_registration_questions(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        title: "Rust Workshop".to_owned(),
    })
    .await?;

    TicketTier::factory()
        .for_(TicketTier::event, &event)
        .with_capacity(20)
        .create()
        .await?;

    create!(EventQuestion {
        event_id: event.id,
        label: "Experience level".to_owned(),
        field_type: QuestionFieldType::Select,
        options_json: Some(serde_json::to_string(&vec!["Beginner", "Intermediate", "Advanced"]).unwrap()),
        is_required: true,
        sort_order: 2,
    })
    .await?;

    create!(EventQuestion {
        event_id: event.id,
        label: "Bring laptop confirmation".to_owned(),
        field_type: QuestionFieldType::Checkbox,
        options_json: None::<String>,
        is_required: true,
        sort_order: 1,
    })
    .await?;

    app.post(format!("/dashboard/events/{}/duplicate", event.slug))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let copy = Event::first_where(Event::title.eq("Rust Workshop (Next Edition)"))
        .await?
        .expect("duplicated event exists");

    let copied_questions = EventQuestion::query()
        .filter(EventQuestion::event_id.eq(copy.id))
        .order_by(EventQuestion::sort_order.asc())
        .get()
        .await?;

    assert_eq!(copied_questions.len(), 2);
    assert_eq!(copied_questions[0].label, "Bring laptop confirmation");
    assert_eq!(copied_questions[0].field_type, QuestionFieldType::Checkbox);
    assert!(copied_questions[0].is_required);
    assert_eq!(copied_questions[0].sort_order, 1);

    assert_eq!(copied_questions[1].label, "Experience level");
    assert_eq!(copied_questions[1].field_type, QuestionFieldType::Select);
    assert_eq!(
        copied_questions[1].options(),
        vec!["Beginner", "Intermediate", "Advanced"]
    );
    assert!(copied_questions[1].is_required);
    assert_eq!(copied_questions[1].sort_order, 2);

    Ok(())
}

#[laravel::test]
async fn checkout_validates_persists_answers_and_exports_csv_with_history_and_neutralization(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let owner = User::factory().create().await?;
    let event = create!(Event::factory().owned_by(&owner) {
        is_free: true,
        payment_provider: "free".to_owned(),
    })
    .await?;
    let tier = TicketTier::factory()
        .for_(TicketTier::event, &event)
        .free()
        .with_capacity(20)
        .create()
        .await?;

    let q_text = create!(EventQuestion {
        event_id: event.id,
        label: "Company".to_owned(),
        field_type: QuestionFieldType::Text,
        options_json: None::<String>,
        is_required: true,
        sort_order: 1,
    })
    .await?;

    let q_select = create!(EventQuestion {
        event_id: event.id,
        label: "T-Shirt Size".to_owned(),
        field_type: QuestionFieldType::Select,
        options_json: Some(serde_json::to_string(&vec!["S", "M", "L"]).unwrap()),
        is_required: true,
        sort_order: 2,
    })
    .await?;

    let q_checkbox = create!(EventQuestion {
        event_id: event.id,
        label: "Code of Conduct".to_owned(),
        field_type: QuestionFieldType::Checkbox,
        options_json: None::<String>,
        is_required: true,
        sort_order: 3,
    })
    .await?;

    let q_optional_formula_header = create!(EventQuestion {
        event_id: event.id,
        label: "=SUM(1,2)".to_owned(),
        field_type: QuestionFieldType::Text,
        options_json: None::<String>,
        is_required: false,
        sort_order: 4,
    })
    .await?;

    // Public event page exposes ordered questions prop.
    app.get(format!("/events/{}", event.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Events/Show")
        .has("questions");

    // 1. Missing required text, select, and checkbox fail validation.
    let err_text = format!("answers.{}", q_text.id);
    let err_select = format!("answers.{}", q_select.id);
    let err_checkbox = format!("answers.{}", q_checkbox.id);
    app.post(format!("/events/{}/orders", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Missing Answers",
            "buyer_email": "missing@example.my",
            "quantity": 1,
            "answers": {
                q_checkbox.id.to_string(): "false",
            }
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&[err_text.as_str(), err_select.as_str(), err_checkbox.as_str()]);

    // 2. Invalid select option and overly long text answer rejected.
    let too_long = "z".repeat(501);
    app.post(format!("/events/{}/orders", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Bad Option",
            "buyer_email": "bad@example.my",
            "quantity": 1,
            "answers": {
                q_text.id.to_string(): too_long,
                q_select.id.to_string(): "XXXL",
                q_checkbox.id.to_string(): "true",
            }
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&[err_text.as_str(), err_select.as_str()]);

    // No order or seats reserved on failed validation.
    assert_eq!(Order::query().filter(Order::event_id.eq(event.id)).count().await?, 0);
    assert_eq!(TicketTier::find_or_fail(tier.id).await?.remaining, 20);

    // 3. Valid submission persists order_answers including formula payload in answer.
    app.post(format!("/events/{}/orders", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Aiman Hakim",
            "buyer_email": "aiman@example.my",
            "quantity": 1,
            "answers": {
                q_text.id.to_string(): "Acme Labs",
                q_select.id.to_string(): "M",
                q_checkbox.id.to_string(): "true",
                q_optional_formula_header.id.to_string(): "=CMD|' /C calc'!A0",
            }
        }))
        .await
        .assert_redirect();

    let order = Order::first_where(Order::buyer_email.eq("aiman@example.my"))
        .await?
        .expect("order created");

    let saved_answers = OrderAnswer::query()
        .filter(OrderAnswer::order_id.eq(order.id))
        .order_by(OrderAnswer::id.asc())
        .get()
        .await?;
    assert_eq!(saved_answers.len(), 4);
    assert_eq!(saved_answers[0].question_label, "Company");
    assert_eq!(saved_answers[0].answer_value, "Acme Labs");
    assert_eq!(saved_answers[1].question_label, "T-Shirt Size");
    assert_eq!(saved_answers[1].answer_value, "M");
    assert_eq!(saved_answers[2].question_label, "Code of Conduct");
    assert_eq!(saved_answers[2].answer_value, "Yes");
    assert_eq!(saved_answers[3].question_label, "=SUM(1,2)");
    assert_eq!(saved_answers[3].answer_value, "=CMD|' /C calc'!A0");

    // 4. Organizer dashboard::show includes questions and answers.
    let dashboard_response = app
        .get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&owner)
        .await;
    dashboard_response.assert_ok();
    dashboard_response
        .assert_inertia()
        .component("Dashboard/EventShow")
        .has("questions");
    let body = dashboard_response.text();
    assert!(body.contains("Acme Labs"));
    assert!(body.contains("T-Shirt Size"));

    // 5. Delete "T-Shirt Size" question and verify historical snapshot survives in DB & CSV export.
    app.delete(format!("/dashboard/events/{}/questions/{}", event.slug, q_select.id))
        .acting_as(&owner)
        .await
        .assert_redirect();

    let surviving = OrderAnswer::query()
        .filter(OrderAnswer::order_id.eq(order.id) & OrderAnswer::question_label.eq("T-Shirt Size"))
        .first()
        .await?
        .expect("historical answer survives question deletion");
    assert!(surviving.event_question_id.is_none());
    assert_eq!(surviving.answer_value, "M");

    let csv = app
        .get(format!("/dashboard/events/{}/attendees.csv", event.slug))
        .acting_as(&owner)
        .await
        .assert_ok()
        .text();

    let mut lines = csv.lines();
    let header = lines.next().expect("CSV header row");
    assert!(
        header.contains("Company,Code of Conduct,\"'=SUM(1,2)\",T-Shirt Size")
            || header.contains("Company,Code of Conduct,'=SUM(1,2),T-Shirt Size"),
        "unexpected CSV header: {header}"
    );
    assert!(!header.contains(",=SUM(1,2)"));

    let row = lines.next().expect("CSV attendee row");
    assert!(row.contains("Acme Labs"), "missing text answer in row: {row}");
    assert!(
        row.contains(",Yes,"),
        "missing normalized checkbox answer in row: {row}"
    );
    assert!(
        row.contains("'=CMD|' /C calc'!A0"),
        "formula answer was not neutralized in row: {row}"
    );
    assert!(!row.contains(",=CMD|"), "raw formula leaked in row: {row}");
    assert!(
        row.ends_with(",M"),
        "missing historical deleted question answer in row: {row}"
    );

    Ok(())
}
