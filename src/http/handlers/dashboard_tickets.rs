use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::tickets::{self, TicketActionError};
use crate::http::handlers::dashboard;
use crate::models::{Event, EventPolicy, Ticket, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateDashboardTicketInput {
    #[validate(required, max_length(120))]
    pub attendee_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub attendee_email: String,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    event: Event,
    ticket: Ticket,
    Valid(form): Valid<UpdateDashboardTicketInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    if ticket.event_id != event.id {
        return Err(laravel::abort(404));
    }

    let updated = match tickets::update_attendee(ticket.id, form.attendee_name, form.attendee_email).await {
        Ok(updated) => updated,
        Err(TicketActionError::OrderNotPaid) => {
            invalid!(attendee_name => "Only paid tickets can be updated.");
        }
        Err(TicketActionError::AlreadyCheckedIn) => {
            invalid!(attendee_name => "This ticket has already been checked in and cannot be edited.");
        }
        Err(TicketActionError::TransferLimitReached(max)) => {
            invalid!(attendee_name => format!("Maximum of {max} self-service transfers reached."));
        }
        Err(TicketActionError::Unexpected(err)) => return Err(err),
    };

    inertia::flash("toast", format!("Updated attendee details for pass {}.", updated.code))?;

    Ok(redirect!(dashboard::show, &event))
}
