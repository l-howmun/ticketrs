use laravel::db;
use serde::Serialize;

use crate::models::{Event, Order, OrderStatus, Ticket, TicketTier};
use crate::services::ticket_signer;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum CheckInResult {
    Admitted {
        code: String,
        attendee_name: String,
        attendee_email: String,
        tier_name: String,
        checked_in_at: String,
    },
    AlreadyCheckedIn {
        code: String,
        attendee_name: String,
        tier_name: String,
        checked_in_at: String,
    },
    OrderVoided {
        reason: String,
    },
    InvalidSignature {
        reason: String,
    },
    WrongEvent {
        reason: String,
    },
    NotFound {
        reason: String,
    },
}

pub async fn scan_ticket(event: &Event, raw_input: &str) -> laravel::Result<CheckInResult> {
    let input = raw_input.trim();

    // Accept either a signed TK1 QR token (cryptographically verified first) or a manual TKT-... lookup code.
    let lookup_code = if input.starts_with("TK1.") {
        let Some(verified) = ticket_signer::verify(input) else {
            return Ok(CheckInResult::InvalidSignature {
                reason: "Invalid cryptographic signature — QR code may be forged or corrupted.".to_owned(),
            });
        };

        if verified.event_id != event.id {
            return Ok(CheckInResult::WrongEvent {
                reason: "This valid ticket belongs to a different event.".to_owned(),
            });
        }

        verified.code
    } else {
        input.to_uppercase()
    };

    let Some(ticket) = Ticket::query()
        .filter(Ticket::code.eq(&lookup_code) & Ticket::event_id.eq(event.id))
        .first()
        .await?
    else {
        return Ok(CheckInResult::NotFound {
            reason: format!("No ticket found matching '{lookup_code}' for this event."),
        });
    };

    let Some(order) = Order::find(ticket.order_id).await? else {
        return Ok(CheckInResult::OrderVoided {
            reason: "Order has been voided.".to_owned(),
        });
    };

    if order.status != OrderStatus::Paid {
        return Ok(CheckInResult::OrderVoided {
            reason: order_not_paid_reason(order.status),
        });
    }

    let now_ts = laravel::now().timestamp();

    let updated = db::query!(
        "UPDATE tickets
         SET checked_in_at = {now_ts}, updated_at = {now_ts}
         WHERE id = {ticket.id}
           AND event_id = {event.id}
           AND checked_in_at IS NULL
           AND EXISTS (
               SELECT 1 FROM orders
               WHERE orders.id = tickets.order_id AND orders.status = 'paid'
           )"
    )
    .update()
    .await?;

    if updated == 0 {
        // Re-check order status in case the order was voided concurrently between SELECT and UPDATE.
        let latest_order = Order::find(ticket.order_id).await?;
        if latest_order.as_ref().is_none_or(|o| o.status != OrderStatus::Paid) {
            return Ok(CheckInResult::OrderVoided {
                reason: latest_order
                    .map(|o| order_not_paid_reason(o.status))
                    .unwrap_or_else(|| "Order has been voided.".to_owned()),
            });
        }
    }

    let tier_name = TicketTier::find(ticket.ticket_tier_id)
        .await?
        .map(|t| t.name)
        .unwrap_or_else(|| "General".to_owned());

    let checked_in_at = ticket
        .checked_in_at
        .map(|ts| ts.to_string())
        .unwrap_or_else(|| now_ts.to_string());

    if updated == 1 {
        Ok(CheckInResult::Admitted {
            code: ticket.code,
            attendee_name: ticket.attendee_name,
            attendee_email: ticket.attendee_email,
            tier_name,
            checked_in_at,
        })
    } else {
        Ok(CheckInResult::AlreadyCheckedIn {
            code: ticket.code,
            attendee_name: ticket.attendee_name,
            tier_name,
            checked_in_at,
        })
    }
}

fn order_not_paid_reason(status: OrderStatus) -> String {
    match status {
        OrderStatus::Voided => "Order has been voided — this ticket is no longer valid for entry.".to_owned(),
        OrderStatus::Cancelled => "Order has been cancelled — this ticket is no longer valid for entry.".to_owned(),
        OrderStatus::Expired => "Order has expired — this ticket is no longer valid for entry.".to_owned(),
        OrderStatus::Pending => "Order payment is still pending — this ticket is not valid for entry yet.".to_owned(),
        OrderStatus::Paid => unreachable!(),
    }
}
