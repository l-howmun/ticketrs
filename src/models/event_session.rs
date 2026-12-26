use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Event, Ticket, TicketTier};

#[model]
pub struct EventSession {
    pub id: i64,
    pub event_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub starts_at: Option<Timestamp>,
    pub ends_at: Option<Timestamp>,
    pub allowed_tier_id: Option<i64>,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to(foreign_key = "allowed_tier_id")]
    pub allowed_tier: BelongsTo<Option<TicketTier>>,
}

#[model(table = "ticket_session_check_ins")]
pub struct TicketSessionCheckIn {
    pub id: i64,
    pub event_id: i64,
    pub event_session_id: i64,
    pub ticket_id: i64,
    pub checked_in_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to]
    pub event_session: BelongsTo<EventSession>,
    #[belongs_to]
    pub ticket: BelongsTo<Ticket>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EventSessionView {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub starts_at: Option<String>,
    pub ends_at: Option<String>,
    pub allowed_tier_id: Option<i64>,
    pub allowed_tier_name: Option<String>,
    pub sort_order: i32,
    pub eligible_count: u64,
    pub checked_in_count: u64,
}

impl EventSessionView {
    pub fn from_model(
        session: EventSession,
        allowed_tier_name: Option<String>,
        eligible_count: u64,
        checked_in_count: u64,
    ) -> Self {
        Self {
            id: session.id,
            name: session.name,
            description: session.description,
            location: session.location,
            starts_at: session.starts_at.map(|ts| ts.to_string()),
            ends_at: session.ends_at.map(|ts| ts.to_string()),
            allowed_tier_id: session.allowed_tier_id,
            allowed_tier_name,
            sort_order: session.sort_order,
            eligible_count,
            checked_in_count,
        }
    }
}

#[factory(EventSession)]
pub struct EventSessionFactory;

impl EventSessionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<EventSession> {
        create!(EventSession {
            event: Event::factory(),
            name: format!("{} Session", fake.word()),
            description: None::<String>,
            location: Some("Hall A".to_owned()),
            starts_at: None::<Timestamp>,
            ends_at: None::<Timestamp>,
            allowed_tier_id: None::<i64>,
            sort_order: 0_i32,
        })
    }

    pub fn for_tier(self, tier: &TicketTier) -> Self {
        let tier_id = tier.id;
        self.state(move |session, _| session.allowed_tier_id(Some(tier_id)))
    }
}
