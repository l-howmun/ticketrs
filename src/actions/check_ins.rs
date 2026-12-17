use laravel::db;
use serde::Serialize;

use crate::models::{Event, Ticket, TicketTier};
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

    let now_ts = laravel::now().timestamp();

    let updated = db::query!(
        "UPDATE tickets
         SET checked_in_at = {now_ts}, updated_at = {now_ts}
         WHERE code = {lookup_code} AND event_id = {event.id} AND checked_in_at IS NULL"
    )
    .update()
    .await?;

    let Some(ticket) = Ticket::query()
        .filter(Ticket::code.eq(&lookup_code) & Ticket::event_id.eq(event.id))
        .first()
        .await?
    else {
        return Ok(CheckInResult::NotFound {
            reason: format!("No ticket found matching '{lookup_code}' for this event."),
        });
    };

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
