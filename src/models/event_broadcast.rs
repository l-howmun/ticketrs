use std::collections::{BTreeSet, HashMap};

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Event, Order, OrderStatus, Ticket, User};

#[model]
pub struct EventBroadcast {
    pub id: i64,
    pub event_id: i64,
    pub sender_user_id: Option<i64>,
    pub subject: String,
    pub body: String,
    #[default]
    pub recipient_count: i32,
    pub sent_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to(foreign_key = "sender_user_id")]
    pub sender: BelongsTo<Option<User>>,
}

impl EventBroadcast {
    pub async fn recipient_emails(event_id: i64) -> laravel::Result<Vec<String>> {
        let paid_orders = Order::query()
            .filter(Order::event_id.eq(event_id) & Order::status.eq(OrderStatus::Paid))
            .get()
            .await?;

        if paid_orders.is_empty() {
            return Ok(Vec::new());
        }

        let order_ids: Vec<i64> = paid_orders.iter().map(|order| order.id).collect();
        let tickets = Ticket::query()
            .filter(Ticket::event_id.eq(event_id) & Ticket::order_id.is_in(order_ids))
            .get()
            .await?;

        let mut ticket_emails_by_order: HashMap<i64, Vec<String>> = HashMap::new();
        for ticket in tickets {
            ticket_emails_by_order
                .entry(ticket.order_id)
                .or_default()
                .push(ticket.attendee_email);
        }

        let mut unique = BTreeSet::new();
        for order in paid_orders {
            if let Some(emails) = ticket_emails_by_order.get(&order.id)
                && !emails.is_empty()
            {
                for email in emails {
                    let normalized = email.trim().to_lowercase();
                    if !normalized.is_empty() {
                        unique.insert(normalized);
                    }
                }
            } else {
                let normalized = order.buyer_email.trim().to_lowercase();
                if !normalized.is_empty() {
                    unique.insert(normalized);
                }
            }
        }

        Ok(unique.into_iter().collect())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct EventBroadcastView {
    pub id: i64,
    pub subject: String,
    pub body: String,
    pub recipient_count: i32,
    pub sent_at: Option<String>,
    pub created_at: String,
}

impl From<EventBroadcast> for EventBroadcastView {
    fn from(broadcast: EventBroadcast) -> Self {
        Self {
            id: broadcast.id,
            subject: broadcast.subject,
            body: broadcast.body,
            recipient_count: broadcast.recipient_count,
            sent_at: broadcast.sent_at.map(|ts| ts.to_string()),
            created_at: broadcast.created_at.to_string(),
        }
    }
}

#[factory(EventBroadcast)]
pub struct EventBroadcastFactory;

impl EventBroadcastFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<EventBroadcast> {
        create!(EventBroadcast {
            event: Event::factory(),
            sender_user_id: None::<i64>,
            subject: "Event update".to_owned(),
            body: "Doors open 30 minutes early.".to_owned(),
            recipient_count: 0_i32,
            sent_at: None::<Timestamp>,
        })
    }
}
