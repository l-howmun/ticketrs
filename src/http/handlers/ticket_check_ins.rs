use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::check_ins::{self, CheckInActor, UndoCheckInResult};
use crate::http::handlers::dashboard;
use crate::models::{Event, EventPolicy, Ticket, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UndoTicketCheckInInput {
    #[serde(default)]
    #[validate(max_length(255))]
    pub reason: Option<String>,
    #[serde(default)]
    #[validate(min_value(1))]
    pub event_session_id: Option<i64>,
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    event: Event,
    ticket: Ticket,
    Valid(form): Valid<UndoTicketCheckInInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    if ticket.event_id != event.id {
        return Err(laravel::abort(404));
    }

    let message = match check_ins::undo_check_in_for_session(
        &event,
        &ticket.code,
        form.event_session_id,
        CheckInActor::organizer(&user),
        form.reason,
    )
    .await?
    {
        UndoCheckInResult::Undone {
            code,
            attendee_name,
            session_name,
            ..
        } => match session_name {
            Some(name) => format!("Session check-in reversed for {attendee_name} ({code}) in '{name}'."),
            None => format!("Check-in reversed for {attendee_name} ({code}). The ticket can be scanned again."),
        },
        UndoCheckInResult::NotCheckedIn { reason, .. } => reason,
        UndoCheckInResult::OrderVoided { reason } => reason,
        UndoCheckInResult::NotFound { .. } => return Err(laravel::abort(404)),
    };

    inertia::flash("toast", message)?;

    Ok(redirect!(dashboard::show, &event))
}
