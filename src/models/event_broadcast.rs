use std::collections::BTreeSet;

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Event, Order, OrderStatus, User};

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
        let emails = Order::query()
            .filter(Order::event_id.eq(event_id) & Order::status.eq(OrderStatus::Paid))
            .pluck(Order::buyer_email)
            .await?;

        let unique: BTreeSet<String> = emails
            .into_iter()
            .map(|email| email.trim().to_lowercase())
            .filter(|email| !email.is_empty())
            .collect();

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
