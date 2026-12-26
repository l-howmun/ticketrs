use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Event, Ticket, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CheckInAuditAction {
    CheckedIn,
    CheckedInOffline,
    Undone,
}

#[model]
pub struct CheckInAudit {
    pub id: i64,
    pub event_id: i64,
    pub ticket_id: i64,
    pub event_session_id: Option<i64>,
    pub session_name: Option<String>,
    pub actor_user_id: Option<i64>,
    pub action: CheckInAuditAction,
    pub actor_label: String,
    pub reason: Option<String>,
    pub occurred_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to]
    pub ticket: BelongsTo<Ticket>,
    #[belongs_to]
    pub actor_user: BelongsTo<Option<User>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CheckInAuditView {
    pub id: i64,
    pub ticket_id: i64,
    pub ticket_code: String,
    pub attendee_name: String,
    pub event_session_id: Option<i64>,
    pub session_name: Option<String>,
    pub action: CheckInAuditAction,
    pub actor_label: String,
    pub reason: Option<String>,
    pub occurred_at: String,
}

impl CheckInAuditView {
    pub fn from_model(audit: CheckInAudit, ticket_code: String, attendee_name: String) -> Self {
        Self {
            id: audit.id,
            ticket_id: audit.ticket_id,
            ticket_code,
            attendee_name,
            event_session_id: audit.event_session_id,
            session_name: audit.session_name,
            action: audit.action,
            actor_label: audit.actor_label,
            reason: audit.reason,
            occurred_at: audit.occurred_at.to_string(),
        }
    }
}
