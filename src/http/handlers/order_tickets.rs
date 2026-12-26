use laravel::inertia;
use laravel::lang;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::invalid;

use crate::actions::tickets::{self, TicketActionError};
use crate::http::handlers::orders;
use crate::models::{Order, Ticket};

#[laravel::input]
#[validate(anyone)]
pub struct UpdateOrderTicketInput {
    #[validate(required, max_length(120))]
    pub attendee_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub attendee_email: String,
}

pub async fn update(
    order: Order,
    ticket: Ticket,
    Valid(form): Valid<UpdateOrderTicketInput>,
) -> laravel::Result<Redirect> {
    if ticket.order_id != order.id {
        return Err(laravel::abort(404));
    }

    if ticket.is_transferred_away_from(&order) {
        return Err(laravel::abort(403));
    }

    let updated = match tickets::update_attendee(ticket.id, form.attendee_name, form.attendee_email).await {
        Ok(updated) => updated,
        Err(TicketActionError::OrderNotPaid) => {
            invalid!(attendee_name => lang::get!("Only paid tickets can be updated."));
        }
        Err(TicketActionError::AlreadyCheckedIn) => {
            invalid!(attendee_name => lang::get!("This ticket has already been checked in and cannot be edited."));
        }
        Err(TicketActionError::TransferLimitReached(max)) => {
            invalid!(attendee_name => lang::get!("Maximum of :max self-service transfers reached.", max = max));
        }
        Err(TicketActionError::Unexpected(err)) => return Err(err),
    };

    inertia::flash(
        "toast",
        lang::get!("Updated attendee details for pass :code.", code = updated.code),
    )?;

    Ok(Redirect::to(url::signed_route(orders::show, &order)?))
}
