use laravel::inertia;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::invalid;

use crate::actions::tickets::{self, TicketActionError, TicketActor};
use crate::http::handlers::{events, ticket_passes};
use crate::models::{Event, Ticket};

#[laravel::input]
#[validate(anyone)]
pub struct TransferTicketInput {
    #[validate(required, max_length(120))]
    pub to_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub to_email: String,
}

pub async fn store(ticket: Ticket, Valid(form): Valid<TransferTicketInput>) -> laravel::Result<Redirect> {
    let previous_email = ticket.attendee_email.trim().to_lowercase();

    let (updated, _) = match tickets::transfer_ticket(
        ticket.id,
        form.to_name,
        form.to_email,
        TicketActor::pass_holder(&previous_email),
    )
    .await
    {
        Ok(result) => result,
        Err(TicketActionError::OrderNotPaid) => {
            invalid!(to_email => "Only paid tickets can be transferred.");
        }
        Err(TicketActionError::AlreadyCheckedIn) => {
            invalid!(to_email => "This ticket has already been checked in and cannot be transferred.");
        }
        Err(TicketActionError::TransferLimitReached(max)) => {
            invalid!(to_email => format!("This ticket has reached the maximum of {max} self-service transfers. Contact the organizer for help."));
        }
        Err(TicketActionError::Unexpected(err)) => return Err(err),
    };

    if updated.attendee_email == previous_email {
        inertia::flash("toast", "Pass QR code rotated and emailed to you.")?;
        return Ok(Redirect::to(url::signed_route(ticket_passes::show, &updated.code)?));
    }

    let event = Event::find_or_fail(updated.event_id).await?;
    inertia::flash(
        "toast",
        format!(
            "Ticket transferred to {} ({}). Your previous QR code and pass link are now invalid.",
            updated.attendee_name, updated.attendee_email
        ),
    )?;

    Ok(redirect!(events::show, &event))
}
