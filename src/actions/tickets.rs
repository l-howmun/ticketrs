use laravel::db;
use laravel::mail;
use laravel::model::create;

use crate::mail::TicketTransferredMail;
use crate::models::{Event, Order, OrderStatus, Ticket, TicketTier, TicketTransfer, User};
use crate::services::ticket_signer;

pub const MAX_SELF_SERVICE_TRANSFERS: i32 = 5;

#[derive(Clone, Debug)]
pub struct TicketActor {
    pub user_id: Option<i64>,
    pub label: String,
    pub is_organizer: bool,
}

impl TicketActor {
    pub fn organizer(user: &User) -> Self {
        Self {
            user_id: Some(user.id),
            label: truncate_chars(user.name.trim(), 120),
            is_organizer: true,
        }
    }

    pub fn buyer(email: &str) -> Self {
        Self {
            user_id: None,
            label: truncate_chars(&format!("Buyer ({})", email.trim().to_lowercase()), 120),
            is_organizer: false,
        }
    }

    pub fn pass_holder(email: &str) -> Self {
        Self {
            user_id: None,
            label: truncate_chars(&format!("Pass Holder ({})", email.trim().to_lowercase()), 120),
            is_organizer: false,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum TicketActionError {
    #[error("Only paid tickets can be updated or transferred.")]
    OrderNotPaid,
    #[error("This ticket has already been checked in and can no longer be modified or transferred.")]
    AlreadyCheckedIn,
    #[error("This ticket has reached the maximum of {0} self-service transfers. Contact the organizer for help.")]
    TransferLimitReached(i32),
    #[error("{0}")]
    Unexpected(laravel::Error),
}

impl From<laravel::Error> for TicketActionError {
    fn from(err: laravel::Error) -> Self {
        Self::Unexpected(err)
    }
}

pub async fn update_attendee(
    ticket_id: i64,
    attendee_name: String,
    attendee_email: String,
) -> Result<Ticket, TicketActionError> {
    let name = attendee_name.trim().to_owned();
    let email = attendee_email.trim().to_lowercase();
    let now_ts = laravel::now().timestamp();

    db::transaction_with_attempts(5, async |tx| {
        let ticket = Ticket::find_or_fail(ticket_id).await?;
        let order = Order::find_or_fail(ticket.order_id).await?;

        if order.status != OrderStatus::Paid {
            return Ok(Err(TicketActionError::OrderNotPaid));
        }

        if ticket.checked_in_at.is_some() {
            return Ok(Err(TicketActionError::AlreadyCheckedIn));
        }

        let updated = db::query!(
            tx,
            "UPDATE tickets
             SET attendee_name = {name},
                 attendee_email = {email},
                 updated_at = {now_ts}
             WHERE id = {ticket_id}
               AND checked_in_at IS NULL
               AND EXISTS (
                   SELECT 1 FROM orders
                   WHERE orders.id = tickets.order_id AND orders.status = 'paid'
               )"
        )
        .update()
        .await?;

        if updated == 0 {
            let latest_order = Order::find(ticket.order_id).await?;
            if latest_order.as_ref().is_none_or(|o| o.status != OrderStatus::Paid) {
                return Ok(Err(TicketActionError::OrderNotPaid));
            }
            return Ok(Err(TicketActionError::AlreadyCheckedIn));
        }

        let refreshed = Ticket::find_or_fail(ticket_id).await?;
        Ok::<Result<Ticket, TicketActionError>, laravel::Error>(Ok(refreshed))
    })
    .await?
}

pub async fn transfer_ticket(
    ticket_id: i64,
    to_name: String,
    to_email: String,
    actor: TicketActor,
) -> Result<(Ticket, TicketTransfer), TicketActionError> {
    let recipient_name = to_name.trim().to_owned();
    let recipient_email = to_email.trim().to_lowercase();
    let now_ts = laravel::now().timestamp();

    let outcome = db::transaction_with_attempts(5, async |tx| {
        let ticket = Ticket::find_or_fail(ticket_id).await?;
        let order = Order::find_or_fail(ticket.order_id).await?;

        if order.status != OrderStatus::Paid {
            return Ok(Err(TicketActionError::OrderNotPaid));
        }

        if ticket.checked_in_at.is_some() {
            return Ok(Err(TicketActionError::AlreadyCheckedIn));
        }

        if !actor.is_organizer && ticket.transfer_count >= MAX_SELF_SERVICE_TRANSFERS {
            return Ok(Err(TicketActionError::TransferLimitReached(MAX_SELF_SERVICE_TRANSFERS)));
        }

        let previous_code = ticket.code.clone();
        let from_name = ticket.attendee_name.clone();
        let from_email = ticket.attendee_email.clone();
        let new_code = generate_ticket_code();
        let new_qr_payload = ticket_signer::sign(&new_code, ticket.event_id, ticket.ticket_tier_id);

        let updated = if actor.is_organizer {
            db::query!(
                tx,
                "UPDATE tickets
                 SET code = {new_code},
                     qr_payload = {new_qr_payload},
                     attendee_name = {recipient_name},
                     attendee_email = {recipient_email},
                     transfer_count = transfer_count + 1,
                     transferred_at = {now_ts},
                     updated_at = {now_ts}
                 WHERE id = {ticket_id}
                   AND code = {previous_code}
                   AND checked_in_at IS NULL
                   AND EXISTS (
                       SELECT 1 FROM orders
                       WHERE orders.id = tickets.order_id AND orders.status = 'paid'
                   )"
            )
            .update()
            .await?
        } else {
            db::query!(
                tx,
                "UPDATE tickets
                 SET code = {new_code},
                     qr_payload = {new_qr_payload},
                     attendee_name = {recipient_name},
                     attendee_email = {recipient_email},
                     transfer_count = transfer_count + 1,
                     transferred_at = {now_ts},
                     updated_at = {now_ts}
                 WHERE id = {ticket_id}
                   AND code = {previous_code}
                   AND checked_in_at IS NULL
                   AND transfer_count < {MAX_SELF_SERVICE_TRANSFERS}
                   AND EXISTS (
                       SELECT 1 FROM orders
                       WHERE orders.id = tickets.order_id AND orders.status = 'paid'
                   )"
            )
            .update()
            .await?
        };

        if updated == 0 {
            let latest_order = Order::find(ticket.order_id).await?;
            if latest_order.as_ref().is_none_or(|o| o.status != OrderStatus::Paid) {
                return Ok(Err(TicketActionError::OrderNotPaid));
            }
            let latest_ticket = Ticket::find_or_fail(ticket_id).await?;
            if latest_ticket.checked_in_at.is_some() {
                return Ok(Err(TicketActionError::AlreadyCheckedIn));
            }
            return Ok(Err(TicketActionError::TransferLimitReached(MAX_SELF_SERVICE_TRANSFERS)));
        }

        let transfer = create!(TicketTransfer {
            event_id: ticket.event_id,
            ticket_id: ticket.id,
            order_id: ticket.order_id,
            actor_user_id: actor.user_id,
            actor_label: actor.label.clone(),
            previous_code,
            new_code,
            from_name: truncate_chars(&from_name, 120),
            from_email: truncate_chars(&from_email, 160),
            to_name: truncate_chars(&recipient_name, 120),
            to_email: truncate_chars(&recipient_email, 160),
            transferred_at: now_ts,
        })
        .await?;

        let updated_ticket = Ticket::find_or_fail(ticket_id).await?;
        Ok::<Result<(Ticket, TicketTransfer), TicketActionError>, laravel::Error>(Ok((updated_ticket, transfer)))
    })
    .await?;

    let (updated_ticket, transfer) = outcome?;

    let event = Event::find_or_fail(updated_ticket.event_id).await?;
    let tier = TicketTier::find_or_fail(updated_ticket.ticket_tier_id).await?;

    match TicketTransferredMail::for_transfer(&updated_ticket, &transfer, &event, &tier) {
        Ok(mailable) => {
            if let Err(error) = mail::to(&updated_ticket.attendee_email).send(mailable).await {
                tracing::error!(%error, ticket_id = updated_ticket.id, "Failed to send ticket transfer email");
            }
        }
        Err(error) => {
            tracing::error!(%error, ticket_id = updated_ticket.id, "Failed to build ticket transfer email");
        }
    }

    if let Err(error) = (crate::events::TicketTransferred {
        transfer_id: transfer.id,
    })
    .dispatch()
    .await
    {
        tracing::error!(%error, transfer_id = transfer.id, "Failed to dispatch TicketTransferred event");
    }

    Ok((updated_ticket, transfer))
}

fn generate_ticket_code() -> String {
    let ulid = laravel::str::ulid().to_string().to_uppercase();
    format!("TKT-{}", &ulid[ulid.len() - 10..])
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}
