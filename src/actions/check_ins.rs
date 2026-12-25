use laravel::db;
use laravel::model::create;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{CheckInAudit, CheckInAuditAction, Event, Order, OrderStatus, Ticket, TicketTier, User};
use crate::services::ticket_signer;

const MAX_OFFLINE_BACKDATE_SECS: i64 = 48 * 60 * 60;
const MAX_OFFLINE_CLOCK_SKEW_SECS: i64 = 5 * 60;
const MAX_UNDO_REASON_CHARS: usize = 255;

#[derive(Clone, Debug)]
pub struct CheckInActor {
    pub user_id: Option<i64>,
    pub label: String,
}

impl CheckInActor {
    pub fn organizer(user: &User) -> Self {
        Self {
            user_id: Some(user.id),
            label: truncate_chars(user.name.trim(), 120),
        }
    }

    pub fn volunteer() -> Self {
        Self {
            user_id: None,
            label: "Volunteer Scanner".to_owned(),
        }
    }

    pub fn api_key() -> Self {
        Self {
            user_id: None,
            label: "Scanner API Key".to_owned(),
        }
    }
}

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

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum UndoCheckInResult {
    Undone {
        code: String,
        attendee_name: String,
        attendee_email: String,
        tier_name: String,
        undone_at: String,
    },
    NotCheckedIn {
        code: String,
        attendee_name: String,
        reason: String,
    },
    OrderVoided {
        reason: String,
    },
    NotFound {
        reason: String,
    },
}

pub async fn scan_ticket(event: &Event, raw_input: &str) -> laravel::Result<CheckInResult> {
    scan_ticket_with_context(event, raw_input, None, CheckInActor::volunteer()).await
}

pub async fn scan_ticket_with_context(
    event: &Event,
    raw_input: &str,
    offline_scanned_at: Option<Timestamp>,
    actor: CheckInActor,
) -> laravel::Result<CheckInResult> {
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
    let effective_ts = clamp_offline_timestamp(offline_scanned_at, now_ts);
    let action = if offline_scanned_at.is_some() {
        CheckInAuditAction::CheckedInOffline
    } else {
        CheckInAuditAction::CheckedIn
    };

    let updated = db::transaction_with_attempts(5, async |tx| {
        let rows = db::query!(
            tx,
            "UPDATE tickets
             SET checked_in_at = {effective_ts}, updated_at = {now_ts}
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

        if rows == 1 {
            create!(CheckInAudit {
                event_id: event.id,
                ticket_id: ticket.id,
                actor_user_id: actor.user_id,
                action,
                actor_label: actor.label.clone(),
                reason: None::<String>,
                occurred_at: effective_ts,
            })
            .await?;
        }

        Ok::<u64, laravel::Error>(rows)
    })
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

    if updated == 1 {
        if let Err(error) = (crate::events::TicketCheckedIn { ticket_id: ticket.id })
            .dispatch()
            .await
        {
            tracing::error!(ticket_id = ticket.id, %error, "Failed to dispatch TicketCheckedIn event");
        }

        Ok(CheckInResult::Admitted {
            code: ticket.code,
            attendee_name: ticket.attendee_name,
            attendee_email: ticket.attendee_email,
            tier_name,
            checked_in_at: effective_ts.to_string(),
        })
    } else {
        let checked_in_at = Ticket::find(ticket.id)
            .await?
            .and_then(|t| t.checked_in_at)
            .or(ticket.checked_in_at)
            .map(|ts| ts.to_string())
            .unwrap_or_else(|| now_ts.to_string());

        Ok(CheckInResult::AlreadyCheckedIn {
            code: ticket.code,
            attendee_name: ticket.attendee_name,
            tier_name,
            checked_in_at,
        })
    }
}

pub async fn undo_check_in(
    event: &Event,
    code_or_payload: &str,
    actor: CheckInActor,
    reason: Option<String>,
) -> laravel::Result<UndoCheckInResult> {
    let input = code_or_payload.trim();
    let lookup_code = if input.starts_with("TK1.") {
        let Some(verified) = ticket_signer::verify(input) else {
            return Ok(UndoCheckInResult::NotFound {
                reason: "Invalid ticket QR signature.".to_owned(),
            });
        };

        if verified.event_id != event.id {
            return Ok(UndoCheckInResult::NotFound {
                reason: "This ticket belongs to a different event.".to_owned(),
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
        return Ok(UndoCheckInResult::NotFound {
            reason: format!("No ticket found matching '{lookup_code}' for this event."),
        });
    };

    let Some(order) = Order::find(ticket.order_id).await? else {
        return Ok(UndoCheckInResult::OrderVoided {
            reason: "Order has been voided.".to_owned(),
        });
    };

    if order.status != OrderStatus::Paid {
        return Ok(UndoCheckInResult::OrderVoided {
            reason: order_not_paid_reason(order.status),
        });
    }

    let now_ts = laravel::now().timestamp();
    let normalized_reason = reason
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| truncate_chars(value, MAX_UNDO_REASON_CHARS));

    let updated = db::transaction_with_attempts(5, async |tx| {
        let rows = db::query!(
            tx,
            "UPDATE tickets
             SET checked_in_at = NULL, updated_at = {now_ts}
             WHERE id = {ticket.id}
               AND event_id = {event.id}
               AND checked_in_at IS NOT NULL
               AND EXISTS (
                   SELECT 1 FROM orders
                   WHERE orders.id = tickets.order_id AND orders.status = 'paid'
               )"
        )
        .update()
        .await?;

        if rows == 1 {
            create!(CheckInAudit {
                event_id: event.id,
                ticket_id: ticket.id,
                actor_user_id: actor.user_id,
                action: CheckInAuditAction::Undone,
                actor_label: actor.label.clone(),
                reason: normalized_reason.clone(),
                occurred_at: now_ts,
            })
            .await?;
        }

        Ok::<u64, laravel::Error>(rows)
    })
    .await?;

    if updated == 0 {
        let latest_order = Order::find(ticket.order_id).await?;
        if latest_order.as_ref().is_none_or(|o| o.status != OrderStatus::Paid) {
            return Ok(UndoCheckInResult::OrderVoided {
                reason: latest_order
                    .map(|o| order_not_paid_reason(o.status))
                    .unwrap_or_else(|| "Order has been voided.".to_owned()),
            });
        }

        return Ok(UndoCheckInResult::NotCheckedIn {
            code: ticket.code,
            attendee_name: ticket.attendee_name,
            reason: "This ticket is not currently checked in.".to_owned(),
        });
    }

    let tier_name = TicketTier::find(ticket.ticket_tier_id)
        .await?
        .map(|t| t.name)
        .unwrap_or_else(|| "General".to_owned());

    Ok(UndoCheckInResult::Undone {
        code: ticket.code,
        attendee_name: ticket.attendee_name,
        attendee_email: ticket.attendee_email,
        tier_name,
        undone_at: now_ts.to_string(),
    })
}

pub async fn paid_check_in_stats(event_id: i64) -> laravel::Result<(u64, u64)> {
    let issued = db::query!(
        "SELECT COUNT(*) FROM tickets INNER JOIN orders ON orders.id = tickets.order_id WHERE tickets.event_id = {event_id} AND orders.status = 'paid'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0)
    .max(0) as u64;

    let checked_in = db::query!(
        "SELECT COUNT(*) FROM tickets INNER JOIN orders ON orders.id = tickets.order_id WHERE tickets.event_id = {event_id} AND orders.status = 'paid' AND tickets.checked_in_at IS NOT NULL"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0)
    .max(0) as u64;

    Ok((issued, checked_in))
}

fn clamp_offline_timestamp(offline_scanned_at: Option<Timestamp>, now_ts: Timestamp) -> Timestamp {
    match offline_scanned_at {
        Some(ts)
            if ts.as_second() >= now_ts.as_second() - MAX_OFFLINE_BACKDATE_SECS
                && ts.as_second() <= now_ts.as_second() + MAX_OFFLINE_CLOCK_SKEW_SECS =>
        {
            ts
        }
        _ => now_ts,
    }
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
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
