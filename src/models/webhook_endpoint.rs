use laravel::crypt::Encrypted;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::Event;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WebhookEventType {
    #[serde(rename = "order.paid")]
    OrderPaid,
    #[serde(rename = "order.voided")]
    OrderVoided,
    #[serde(rename = "ticket.checked_in")]
    TicketCheckedIn,
    #[serde(rename = "ticket.transferred")]
    TicketTransferred,
    #[serde(rename = "webhook.test")]
    WebhookTest,
}

impl WebhookEventType {
    pub const SUBSCRIBABLE: &[Self] = &[
        Self::OrderPaid,
        Self::OrderVoided,
        Self::TicketCheckedIn,
        Self::TicketTransferred,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::OrderPaid => "order.paid",
            Self::OrderVoided => "order.voided",
            Self::TicketCheckedIn => "ticket.checked_in",
            Self::TicketTransferred => "ticket.transferred",
            Self::WebhookTest => "webhook.test",
        }
    }

    pub fn from_subscribable_str(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        Self::SUBSCRIBABLE.iter().copied().find(|kind| kind.as_str() == trimmed)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WebhookDeliveryStatus {
    Pending,
    Delivered,
    Failed,
}

#[model]
pub struct WebhookEndpoint {
    pub id: i64,
    pub event_id: i64,
    pub url: String,
    #[serde(skip)]
    pub signing_secret: Encrypted<String>,
    pub events_json: String,
    #[default]
    pub is_active: bool,
    pub description: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[has_many]
    pub deliveries: HasMany<WebhookDelivery>,
}

impl WebhookEndpoint {
    pub fn subscribed_events(&self) -> Vec<String> {
        serde_json::from_str::<Vec<String>>(&self.events_json).unwrap_or_default()
    }

    pub fn subscribes_to(&self, event_type: WebhookEventType) -> bool {
        self.subscribed_events().iter().any(|name| name == event_type.as_str())
    }

    pub fn secret_hint(&self) -> String {
        let raw = self.signing_secret.as_str();
        let tail_start = raw.len().saturating_sub(4);
        let tail = raw.chars().skip(tail_start).collect::<String>();
        format!("whsec_••••{tail}")
    }

    pub fn generate_signing_secret() -> String {
        let mut hasher = Sha256::new();
        hasher.update(laravel::str::ulid().to_string().as_bytes());
        hasher.update(b":");
        hasher.update(laravel::str::ulid().to_string().as_bytes());
        format!("whsec_{}", hex::encode(hasher.finalize()))
    }
}

#[model]
pub struct WebhookDelivery {
    pub id: i64,
    pub webhook_endpoint_id: i64,
    pub event_id: i64,
    pub delivery_id: String,
    pub event_type: String,
    pub payload_json: String,
    #[default]
    pub status: WebhookDeliveryStatus,
    #[default]
    pub attempts: i32,
    pub response_status: Option<i32>,
    pub response_excerpt: Option<String>,
    pub error_message: Option<String>,
    pub last_attempted_at: Option<Timestamp>,
    pub delivered_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub webhook_endpoint: BelongsTo<WebhookEndpoint>,
    #[belongs_to]
    pub event: BelongsTo<Event>,
}

#[derive(Clone, Debug, Serialize)]
pub struct WebhookEndpointView {
    pub id: i64,
    pub event_id: i64,
    pub url: String,
    pub events: Vec<String>,
    pub is_active: bool,
    pub description: Option<String>,
    pub secret_hint: String,
    pub created_at: String,
    pub updated_at: String,
}

impl From<WebhookEndpoint> for WebhookEndpointView {
    fn from(endpoint: WebhookEndpoint) -> Self {
        let events = endpoint.subscribed_events();
        let secret_hint = endpoint.secret_hint();

        Self {
            id: endpoint.id,
            event_id: endpoint.event_id,
            url: endpoint.url,
            events,
            is_active: endpoint.is_active,
            description: endpoint.description,
            secret_hint,
            created_at: endpoint.created_at.to_string(),
            updated_at: endpoint.updated_at.to_string(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct WebhookDeliveryView {
    pub id: i64,
    pub webhook_endpoint_id: i64,
    pub endpoint_url: String,
    pub delivery_id: String,
    pub event_type: String,
    pub status: WebhookDeliveryStatus,
    pub attempts: i32,
    pub response_status: Option<i32>,
    pub response_excerpt: Option<String>,
    pub error_message: Option<String>,
    pub last_attempted_at: Option<String>,
    pub delivered_at: Option<String>,
    pub created_at: String,
}

impl WebhookDeliveryView {
    pub fn from_delivery(delivery: WebhookDelivery, endpoint_url: String) -> Self {
        Self {
            id: delivery.id,
            webhook_endpoint_id: delivery.webhook_endpoint_id,
            endpoint_url,
            delivery_id: delivery.delivery_id,
            event_type: delivery.event_type,
            status: delivery.status,
            attempts: delivery.attempts,
            response_status: delivery.response_status,
            response_excerpt: delivery.response_excerpt,
            error_message: delivery.error_message,
            last_attempted_at: delivery.last_attempted_at.map(|ts| ts.to_string()),
            delivered_at: delivery.delivered_at.map(|ts| ts.to_string()),
            created_at: delivery.created_at.to_string(),
        }
    }
}

#[factory(WebhookEndpoint)]
pub struct WebhookEndpointFactory;

impl WebhookEndpointFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<WebhookEndpoint> {
        let events_json = serde_json::to_string(&["order.paid", "order.voided"]).expect("static json");

        create!(WebhookEndpoint {
            event: Event::factory(),
            url: "https://hooks.example.org/ticketrs".to_owned(),
            signing_secret: WebhookEndpoint::generate_signing_secret(),
            events_json,
            is_active: true,
            description: None::<String>,
        })
    }
}
