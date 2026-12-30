use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::dashboard;
use crate::models::{Event, EventMember, EventMemberRole, EventPolicy, User};

#[laravel::input]
#[validate(authorize(EventPolicy::manage_team, route))]
pub struct AddEventMemberInput {
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub email: String,
    #[validate(required)]
    pub role: EventMemberRole,
}

#[laravel::input]
#[validate(authorize(EventPolicy::manage_team, route))]
pub struct UpdateEventMemberInput {
    #[validate(required)]
    pub role: EventMemberRole,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<AddEventMemberInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage_team, &event).await?;

    let Some(target) = User::query().filter(User::email.eq(&form.email)).first().await? else {
        invalid!(email => "No registered account was found with that email address.");
    };

    if event.user_id == Some(target.id) {
        invalid!(email => "That user already owns this event.");
    }

    let existing = EventMember::query()
        .filter(EventMember::event_id.eq(event.id) & EventMember::user_id.eq(target.id))
        .exists()
        .await?;
    if existing {
        invalid!(email => "That user is already a team member on this event.");
    }

    let result = create!(EventMember {
        event_id: event.id,
        user_id: target.id,
        role: form.role,
        invited_by_user_id: Some(user.id),
    })
    .await;

    if let Err(err) = result {
        if db::is_unique_violation(&err) {
            invalid!(email => "That user is already a team member on this event.");
        }
        return Err(err);
    }

    inertia::flash("toast", format!("Added {} as {}.", target.name, role_label(form.role)))?;

    Ok(redirect!(dashboard::show, &event))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    event: Event,
    mut member: EventMember,
    Valid(form): Valid<UpdateEventMemberInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage_team, &event).await?;
    laravel::abort_unless(member.event_id == event.id, 404)?;

    update!(member { role: form.role }).await?;

    inertia::flash("toast", format!("Updated team role to {}.", role_label(form.role)))?;

    Ok(redirect!(dashboard::show, &event))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    event: Event,
    member: EventMember,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage_team, &event).await?;
    laravel::abort_unless(member.event_id == event.id, 404)?;

    member.delete().await?;

    inertia::flash("toast", "Removed team member from this event.")?;

    Ok(redirect!(dashboard::show, &event))
}

fn role_label(role: EventMemberRole) -> &'static str {
    match role {
        EventMemberRole::Manager => "Manager",
        EventMemberRole::Finance => "Finance",
        EventMemberRole::Checkin => "Check-in Staff",
    }
}
