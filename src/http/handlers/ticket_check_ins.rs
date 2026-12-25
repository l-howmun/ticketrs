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

    let message =
        match check_ins::undo_check_in(&event, &ticket.code, CheckInActor::organizer(&user), form.reason).await? {
            UndoCheckInResult::Undone {
                code, attendee_name, ..
            } => {
                format!("Check-in reversed for {attendee_name} ({code}). The ticket can be scanned again.")
            }
            UndoCheckInResult::NotCheckedIn { code, .. } => {
                format!("Ticket {code} is not currently checked in.")
            }
            UndoCheckInResult::OrderVoided { reason } => reason,
            UndoCheckInResult::NotFound { .. } => return Err(laravel::abort(404)),
        };

    inertia::flash("toast", message)?;

    Ok(redirect!(dashboard::show, &event))
}
