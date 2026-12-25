use laravel::inertia;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::invalid;

use crate::actions::tickets::{self, TicketActionError, TicketActor};
use crate::http::handlers::orders;
use crate::models::{Order, Ticket};

#[laravel::input]
#[validate(anyone)]
pub struct TransferOrderTicketInput {
    #[validate(required, max_length(120))]
    pub to_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub to_email: String,
}

pub async fn store(
    order: Order,
    ticket: Ticket,
    Valid(form): Valid<TransferOrderTicketInput>,
) -> laravel::Result<Redirect> {
    if ticket.order_id != order.id {
        return Err(laravel::abort(404));
    }

    if ticket.is_transferred_away_from(&order) {
        return Err(laravel::abort(403));
    }

    let (updated, _) = match tickets::transfer_ticket(
        ticket.id,
        form.to_name,
        form.to_email,
        TicketActor::buyer(&order.buyer_email),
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

    inertia::flash(
        "toast",
        format!(
            "Ticket transferred to {} ({}) with a fresh QR code. Previous pass invalidated.",
            updated.attendee_name, updated.attendee_email
        ),
    )?;

    Ok(Redirect::to(url::signed_route(orders::show, &order)?))
}
