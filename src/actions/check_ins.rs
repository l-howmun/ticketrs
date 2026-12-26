use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::model::create;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{
    CheckInAudit, CheckInAuditAction, Event, EventSession, EventSessionView, Order, OrderStatus, Ticket,
    TicketSessionCheckIn, TicketTier, User,
};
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
        session_id: Option<i64>,
        session_name: Option<String>,
    },
    AlreadyCheckedIn {
        code: String,
        attendee_name: String,
        tier_name: String,
        checked_in_at: String,
        session_id: Option<i64>,
        session_name: Option<String>,
    },
    WrongTier {
        code: String,
        attendee_name: String,
        tier_name: String,
        required_tier_name: String,
        session_name: String,
        reason: String,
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
        session_id: Option<i64>,
        session_name: Option<String>,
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
    scan_ticket_for_session(event, raw_input, None, offline_scanned_at, actor).await
}

pub async fn scan_ticket_for_session(
    event: &Event,
    raw_input: &str,
    event_session_id: Option<i64>,
    offline_scanned_at: Option<Timestamp>,
    actor: CheckInActor,
) -> laravel::Result<CheckInResult> {
    let session = match event_session_id {
        Some(session_id) => {
            let Some(found) = EventSession::query()
                .filter(EventSession::id.eq(session_id) & EventSession::event_id.eq(event.id))
                .first()
                .await?
            else {
                return Ok(CheckInResult::NotFound {
                    reason: "Session not found for this event.".to_owned(),
                });
            };
            Some(found)
        }
        None => None,
    };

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

    if let Some(session) = session {
        return scan_into_session(event, &session, &ticket, effective_ts, now_ts, action, actor).await;
    }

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
                event_session_id: None::<i64>,
                session_name: None::<String>,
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
        if let Err(error) = (crate::events::TicketCheckedIn {
            ticket_id: ticket.id,
            event_session_id: None,
            session_name: None,
            checked_in_at: effective_ts,
        })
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
            session_id: None,
            session_name: None,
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
            session_id: None,
            session_name: None,
        })
    }
}

async fn scan_into_session(
    event: &Event,
    session: &EventSession,
    ticket: &Ticket,
    effective_ts: Timestamp,
    now_ts: Timestamp,
    action: CheckInAuditAction,
    actor: CheckInActor,
) -> laravel::Result<CheckInResult> {
    let tier_name = TicketTier::find(ticket.ticket_tier_id)
        .await?
        .map(|t| t.name)
        .unwrap_or_else(|| "General".to_owned());

    if let Some(required_tier_id) = session.allowed_tier_id
        && ticket.ticket_tier_id != required_tier_id
    {
        return wrong_tier_result(ticket, &tier_name, session, required_tier_id).await;
    }

    // Use INSERT ... SELECT ... ON CONFLICT DO NOTHING so concurrent duplicate scans never abort a Postgres tx.
    let inserted = db::transaction_with_attempts(5, async |tx| {
        let result = db::query!(
            tx,
            "INSERT INTO ticket_session_check_ins (event_id, event_session_id, ticket_id, checked_in_at, created_at, updated_at)
             SELECT tickets.event_id, {session.id}, tickets.id, {effective_ts}, {now_ts}, {now_ts}
             FROM tickets
             INNER JOIN orders ON orders.id = tickets.order_id
             WHERE tickets.id = {ticket.id}
               AND tickets.event_id = {event.id}
               AND orders.status = 'paid'
               AND EXISTS (
                   SELECT 1 FROM event_sessions
                   WHERE event_sessions.id = {session.id}
                     AND event_sessions.event_id = {event.id}
                     AND (event_sessions.allowed_tier_id IS NULL OR event_sessions.allowed_tier_id = tickets.ticket_tier_id)
               )
             ON CONFLICT (event_session_id, ticket_id) DO NOTHING"
        )
        .insert()
        .await?;

        let rows = result.rows_affected();
        if rows == 1 {
            create!(CheckInAudit {
                event_id: event.id,
                ticket_id: ticket.id,
                event_session_id: Some(session.id),
                session_name: Some(session.name.clone()),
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

    if inserted == 1 {
        if let Err(error) = (crate::events::TicketCheckedIn {
            ticket_id: ticket.id,
            event_session_id: Some(session.id),
            session_name: Some(session.name.clone()),
            checked_in_at: effective_ts,
        })
        .dispatch()
        .await
        {
            tracing::error!(
                ticket_id = ticket.id,
                event_session_id = session.id,
                %error,
                "Failed to dispatch TicketCheckedIn event"
            );
        }

        return Ok(CheckInResult::Admitted {
            code: ticket.code.clone(),
            attendee_name: ticket.attendee_name.clone(),
            attendee_email: ticket.attendee_email.clone(),
            tier_name,
            checked_in_at: effective_ts.to_string(),
            session_id: Some(session.id),
            session_name: Some(session.name.clone()),
        });
    }

    let latest_order = Order::find(ticket.order_id).await?;
    if latest_order.as_ref().is_none_or(|o| o.status != OrderStatus::Paid) {
        return Ok(CheckInResult::OrderVoided {
            reason: latest_order
                .map(|o| order_not_paid_reason(o.status))
                .unwrap_or_else(|| "Order has been voided.".to_owned()),
        });
    }

    if let Some(existing) = TicketSessionCheckIn::query()
        .filter(TicketSessionCheckIn::event_session_id.eq(session.id) & TicketSessionCheckIn::ticket_id.eq(ticket.id))
        .first()
        .await?
    {
        return Ok(CheckInResult::AlreadyCheckedIn {
            code: ticket.code.clone(),
            attendee_name: ticket.attendee_name.clone(),
            tier_name,
            checked_in_at: existing.checked_in_at.to_string(),
            session_id: Some(session.id),
            session_name: Some(session.name.clone()),
        });
    }

    let Some(latest_session) = EventSession::query()
        .filter(EventSession::id.eq(session.id) & EventSession::event_id.eq(event.id))
        .first()
        .await?
    else {
        return Ok(CheckInResult::NotFound {
            reason: "Session not found for this event.".to_owned(),
        });
    };

    if let Some(required_tier_id) = latest_session.allowed_tier_id
        && ticket.ticket_tier_id != required_tier_id
    {
        return wrong_tier_result(ticket, &tier_name, &latest_session, required_tier_id).await;
    }

    Ok(CheckInResult::NotFound {
        reason: "Unable to complete session check-in. Please try again.".to_owned(),
    })
}

async fn wrong_tier_result(
    ticket: &Ticket,
    tier_name: &str,
    session: &EventSession,
    required_tier_id: i64,
) -> laravel::Result<CheckInResult> {
    let required_tier_name = TicketTier::find(required_tier_id)
        .await?
        .map(|t| t.name)
        .unwrap_or_else(|| "Restricted tier".to_owned());

    Ok(CheckInResult::WrongTier {
        code: ticket.code.clone(),
        attendee_name: ticket.attendee_name.clone(),
        tier_name: tier_name.to_owned(),
        reason: format!(
            "{} is only open to '{}' tickets (this pass is '{}').",
            session.name, required_tier_name, tier_name
        ),
        required_tier_name,
        session_name: session.name.clone(),
    })
}

pub async fn undo_check_in(
    event: &Event,
    code_or_payload: &str,
    actor: CheckInActor,
    reason: Option<String>,
) -> laravel::Result<UndoCheckInResult> {
    undo_check_in_for_session(event, code_or_payload, None, actor, reason).await
}

pub async fn undo_check_in_for_session(
    event: &Event,
    code_or_payload: &str,
    event_session_id: Option<i64>,
    actor: CheckInActor,
    reason: Option<String>,
) -> laravel::Result<UndoCheckInResult> {
    let session = match event_session_id {
        Some(session_id) => {
            let Some(found) = EventSession::query()
                .filter(EventSession::id.eq(session_id) & EventSession::event_id.eq(event.id))
                .first()
                .await?
            else {
                return Ok(UndoCheckInResult::NotFound {
                    reason: "Session not found for this event.".to_owned(),
                });
            };
            Some(found)
        }
        None => None,
    };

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

    let session_id = session.as_ref().map(|s| s.id);
    let session_name = session.as_ref().map(|s| s.name.clone());

    let updated = db::transaction_with_attempts(5, async |tx| {
        let rows = if let Some(sid) = session_id {
            db::query!(
                tx,
                "DELETE FROM ticket_session_check_ins
                 WHERE event_id = {event.id}
                   AND event_session_id = {sid}
                   AND ticket_id = {ticket.id}
                   AND EXISTS (
                       SELECT 1 FROM orders
                       WHERE orders.id = {ticket.order_id} AND orders.status = 'paid'
                   )"
            )
            .delete()
            .await?
        } else {
            db::query!(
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
            .await?
        };

        if rows == 1 {
            create!(CheckInAudit {
                event_id: event.id,
                ticket_id: ticket.id,
                event_session_id: session_id,
                session_name: session_name.clone(),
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

        let not_checked_in_reason = match &session_name {
            Some(name) => format!("This ticket is not currently checked in to '{name}'."),
            None => "This ticket is not currently checked in.".to_owned(),
        };

        return Ok(UndoCheckInResult::NotCheckedIn {
            code: ticket.code,
            attendee_name: ticket.attendee_name,
            reason: not_checked_in_reason,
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
        session_id,
        session_name,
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

pub async fn event_session_views(
    event_id: i64,
    tier_names: &HashMap<i64, String>,
) -> laravel::Result<Vec<EventSessionView>> {
    let sessions = EventSession::query()
        .filter(EventSession::event_id.eq(event_id))
        .order_by(EventSession::sort_order.asc())
        .order_by(EventSession::id.asc())
        .get()
        .await?;

    if sessions.is_empty() {
        return Ok(Vec::new());
    }

    let mut paid_by_tier: HashMap<i64, u64> = HashMap::new();
    let mut total_paid = 0_u64;
    for (tier_id, count) in db::table("tickets")
        .join("orders", col("orders.id").eq(col("tickets.order_id")))
        .select(("tickets.ticket_tier_id", col("*").count()))
        .filter(col("tickets.event_id").eq(event_id) & col("orders.status").eq("paid"))
        .group_by(["tickets.ticket_tier_id"])
        .get::<(i64, i64)>()
        .await?
    {
        let value = count.max(0) as u64;
        paid_by_tier.insert(tier_id, value);
        total_paid += value;
    }

    let mut checked_in_by_session: HashMap<i64, u64> = HashMap::new();
    for (session_id, count) in db::table("ticket_session_check_ins")
        .join(
            "tickets",
            col("tickets.id").eq(col("ticket_session_check_ins.ticket_id")),
        )
        .join("orders", col("orders.id").eq(col("tickets.order_id")))
        .select(("ticket_session_check_ins.event_session_id", col("*").count()))
        .filter(col("ticket_session_check_ins.event_id").eq(event_id) & col("orders.status").eq("paid"))
        .group_by(["ticket_session_check_ins.event_session_id"])
        .get::<(i64, i64)>()
        .await?
    {
        checked_in_by_session.insert(session_id, count.max(0) as u64);
    }

    Ok(sessions
        .into_iter()
        .map(|session| {
            let allowed_tier_name = session
                .allowed_tier_id
                .and_then(|tier_id| tier_names.get(&tier_id).cloned());
            let eligible_count = match session.allowed_tier_id {
                Some(tier_id) => paid_by_tier.get(&tier_id).copied().unwrap_or(0),
                None => total_paid,
            };
            let checked_in_count = checked_in_by_session.get(&session.id).copied().unwrap_or(0);
            EventSessionView::from_model(session, allowed_tier_name, eligible_count, checked_in_count)
        })
        .collect())
}

pub async fn session_check_ins_by_ticket(
    event_id: i64,
    ticket_ids: &[i64],
) -> laravel::Result<HashMap<i64, HashMap<i64, String>>> {
    if ticket_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let rows = TicketSessionCheckIn::query()
        .filter(
            TicketSessionCheckIn::event_id.eq(event_id) & TicketSessionCheckIn::ticket_id.is_in(ticket_ids.to_vec()),
        )
        .get()
        .await?;

    let mut map: HashMap<i64, HashMap<i64, String>> = HashMap::new();
    for row in rows {
        map.entry(row.ticket_id)
            .or_default()
            .insert(row.event_session_id, row.checked_in_at.to_string());
    }

    Ok(map)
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
