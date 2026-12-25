use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::tickets::{self, TicketActionError, TicketActor};
use crate::http::handlers::dashboard;
use crate::models::{Event, EventPolicy, Ticket, User};

#[laravel::input]
#[validate(authenticated)]
pub struct TransferDashboardTicketInput {
    #[validate(required, max_length(120))]
    pub to_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub to_email: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    ticket: Ticket,
    Valid(form): Valid<TransferDashboardTicketInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    if ticket.event_id != event.id {
        return Err(laravel::abort(404));
    }

    let (updated, _) =
        match tickets::transfer_ticket(ticket.id, form.to_name, form.to_email, TicketActor::organizer(&user)).await {
            Ok(result) => result,
            Err(TicketActionError::OrderNotPaid) => {
                invalid!(to_email => "Only paid tickets can be transferred.");
            }
            Err(TicketActionError::AlreadyCheckedIn) => {
                invalid!(to_email => "This ticket has already been checked in and cannot be transferred.");
            }
            Err(TicketActionError::TransferLimitReached(max)) => {
                invalid!(to_email => format!("Maximum of {max} self-service transfers reached."));
            }
            Err(TicketActionError::Unexpected(err)) => return Err(err),
        };

    inertia::flash(
        "toast",
        format!(
            "Ticket transferred to {} ({}) with a fresh QR code ({}).",
            updated.attendee_name, updated.attendee_email, updated.code
        ),
    )?;

    Ok(redirect!(dashboard::show, &event))
}
