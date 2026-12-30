use app::models::{Event, EventMember, EventMemberRole, Order, Ticket, TicketTier, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn owner_can_add_update_and_remove_event_members(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let teammate = create!(User::factory() {
        email: "helper@example.my",
    })
    .await?;
    let event = Event::factory().owned_by(&owner).create().await?;

    // Reject unknown email, owner self-add, and unauthorized caller.
    app.post(format!("/dashboard/events/{}/members", event.slug))
        .acting_as(&owner)
        .form([("email", "missing@example.my"), ("role", "checkin")])
        .await
        .assert_invalid(&["email"]);

    app.post(format!("/dashboard/events/{}/members", event.slug))
        .acting_as(&owner)
        .form([("email", owner.email.as_str()), ("role", "manager")])
        .await
        .assert_invalid(&["email"]);

    app.post(format!("/dashboard/events/{}/members", event.slug))
        .acting_as(&teammate)
        .form([("email", teammate.email.as_str()), ("role", "manager")])
        .await
        .assert_forbidden();

    // Add as checkin, reject duplicate.
    app.post(format!("/dashboard/events/{}/members", event.slug))
        .acting_as(&owner)
        .form([("email", "helper@example.my"), ("role", "checkin")])
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));

    app.post(format!("/dashboard/events/{}/members", event.slug))
        .acting_as(&owner)
        .form([("email", "helper@example.my"), ("role", "finance")])
        .await
        .assert_invalid(&["email"]);

    let member = EventMember::query()
        .filter(EventMember::event_id.eq(event.id) & EventMember::user_id.eq(teammate.id))
        .first()
        .await?
        .expect("event member should exist");
    assert_eq!(member.role, EventMemberRole::Checkin);

    // Promote to finance.
    app.patch(format!("/dashboard/events/{}/members/{}", event.slug, member.id))
        .acting_as(&owner)
        .form([("role", "finance")])
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));
    assert_eq!(
        EventMember::find_or_fail(member.id).await?.role,
        EventMemberRole::Finance
    );

    // Cross-event member guard returns 404.
    let other_event = Event::factory().owned_by(&owner).create().await?;
    app.delete(format!("/dashboard/events/{}/members/{}", other_event.slug, member.id))
        .acting_as(&owner)
        .await
        .assert_not_found();

    // Remove member.
    app.delete(format!("/dashboard/events/{}/members/{}", event.slug, member.id))
        .acting_as(&owner)
        .await
        .assert_redirect_to(format!("/dashboard/events/{}", event.slug));
    assert!(EventMember::find(member.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn co_organizer_roles_enforce_exact_permission_boundaries(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let manager = User::factory().create().await?;
    let finance = User::factory().create().await?;
    let checkin = User::factory().create().await?;
    let outsider = User::factory().create().await?;

    let event = Event::factory().owned_by(&owner).create().await?;
    let tier = TicketTier::factory().for_(TicketTier::event, &event).create().await?;
    let order = create!(Order::factory() {
        event_id: event.id,
        ticket_tier_id: tier.id,
        status: app::models::OrderStatus::Paid,
    })
    .await?;
    let _ticket = create!(Ticket::factory() {
        event_id: event.id,
        ticket_tier_id: tier.id,
        order_id: order.id,
    })
    .await?;

    create!(EventMember::factory() {
        event_id: event.id,
        user_id: manager.id,
        role: EventMemberRole::Manager,
    })
    .await?;
    create!(EventMember::factory() {
        event_id: event.id,
        user_id: finance.id,
        role: EventMemberRole::Finance,
    })
    .await?;
    create!(EventMember::factory() {
        event_id: event.id,
        user_id: checkin.id,
        role: EventMemberRole::Checkin,
    })
    .await?;

    // Dashboard index lists shared event with accurate member_role and hides revenue for checkin.
    let checkin_dash = app
        .get("/dashboard")
        .acting_as(&checkin)
        .await
        .assert_ok()
        .assert_inertia();
    let checkin_events = checkin_dash.prop("events").and_then(|v| v.as_array()).expect("events");
    assert_eq!(checkin_events.len(), 1);
    assert_eq!(checkin_events[0]["member_role"].as_str(), Some("checkin"));
    assert_eq!(checkin_events[0]["revenue_sen"].as_i64(), Some(0));

    // Check-in role: can open scanner, blocked from dashboard/edit/exports/delete/team.
    app.get(format!("/events/{}/scanner", event.slug))
        .acting_as(&checkin)
        .await
        .assert_ok();
    app.get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&checkin)
        .await
        .assert_forbidden();
    app.get(format!("/dashboard/events/{}/edit", event.slug))
        .acting_as(&checkin)
        .await
        .assert_forbidden();
    app.get(format!("/dashboard/events/{}/orders.csv", event.slug))
        .acting_as(&checkin)
        .await
        .assert_forbidden();

    // Finance role: can view dashboard, export CSV, scan; blocked from edit/delete/team.
    let finance_page = app
        .get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&finance)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(
        finance_page
            .prop("permissions")
            .and_then(|p| p["canManageEvent"].as_bool()),
        Some(false)
    );
    assert_eq!(
        finance_page
            .prop("permissions")
            .and_then(|p| p["canManageFinance"].as_bool()),
        Some(true)
    );
    assert_eq!(
        finance_page
            .prop("permissions")
            .and_then(|p| p["canManageTeam"].as_bool()),
        Some(false)
    );
    app.get(format!("/dashboard/events/{}/orders.csv", event.slug))
        .acting_as(&finance)
        .await
        .assert_ok();
    app.get(format!("/events/{}/scanner", event.slug))
        .acting_as(&finance)
        .await
        .assert_ok();
    app.get(format!("/dashboard/events/{}/edit", event.slug))
        .acting_as(&finance)
        .await
        .assert_forbidden();
    app.delete(format!("/dashboard/events/{}", event.slug))
        .acting_as(&finance)
        .await
        .assert_forbidden();

    // Manager role: can edit, view dashboard, export CSV, scan; blocked from delete & manage_team.
    let manager_page = app
        .get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(
        manager_page
            .prop("permissions")
            .and_then(|p| p["canManageEvent"].as_bool()),
        Some(true)
    );
    assert_eq!(
        manager_page
            .prop("permissions")
            .and_then(|p| p["canDeleteEvent"].as_bool()),
        Some(false)
    );
    app.get(format!("/dashboard/events/{}/edit", event.slug))
        .acting_as(&manager)
        .await
        .assert_ok();
    app.delete(format!("/dashboard/events/{}", event.slug))
        .acting_as(&manager)
        .await
        .assert_forbidden();
    app.post(format!("/dashboard/events/{}/members", event.slug))
        .acting_as(&manager)
        .form([("email", outsider.email.as_str()), ("role", "checkin")])
        .await
        .assert_forbidden();

    // Outsider blocked everywhere.
    app.get(format!("/events/{}/scanner", event.slug))
        .acting_as(&outsider)
        .await
        .assert_forbidden();
    app.get(format!("/dashboard/events/{}", event.slug))
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    Ok(())
}
