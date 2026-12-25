use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Event, Order, Ticket, User};

#[model]
pub struct TicketTransfer {
    pub id: i64,
    pub event_id: i64,
    pub ticket_id: i64,
    pub order_id: i64,
    pub actor_user_id: Option<i64>,
    pub actor_label: String,
    pub previous_code: String,
    pub new_code: String,
    pub from_name: String,
    pub from_email: String,
    pub to_name: String,
    pub to_email: String,
    pub transferred_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to]
    pub ticket: BelongsTo<Ticket>,
    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to]
    pub actor_user: BelongsTo<Option<User>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TicketTransferView {
    pub id: i64,
    pub ticket_id: i64,
    pub previous_code: String,
    pub new_code: String,
    pub from_name: String,
    pub from_email: String,
    pub to_name: String,
    pub to_email: String,
    pub actor_label: String,
    pub transferred_at: String,
}

impl From<TicketTransfer> for TicketTransferView {
    fn from(transfer: TicketTransfer) -> Self {
        Self {
            id: transfer.id,
            ticket_id: transfer.ticket_id,
            previous_code: transfer.previous_code,
            new_code: transfer.new_code,
            from_name: transfer.from_name,
            from_email: transfer.from_email,
            to_name: transfer.to_name,
            to_email: transfer.to_email,
            actor_label: transfer.actor_label,
            transferred_at: transfer.transferred_at.to_string(),
        }
    }
}
