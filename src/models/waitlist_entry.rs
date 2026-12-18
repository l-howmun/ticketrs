use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Event, TicketTier};

#[model]
pub struct WaitlistEntry {
    pub id: i64,
    pub event_id: i64,
    pub ticket_tier_id: Option<i64>,
    pub name: String,
    pub email: String,
    pub notified_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to]
    pub ticket_tier: BelongsTo<Option<TicketTier>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct WaitlistEntryView {
    pub id: i64,
    pub ticket_tier_id: Option<i64>,
    pub tier_name: Option<String>,
    pub name: String,
    pub email: String,
    pub notified_at: Option<String>,
    pub created_at: String,
}

impl WaitlistEntryView {
    pub fn from_entry(entry: WaitlistEntry, tier_name: Option<String>) -> Self {
        Self {
            id: entry.id,
            ticket_tier_id: entry.ticket_tier_id,
            tier_name,
            name: entry.name,
            email: entry.email,
            notified_at: entry.notified_at.map(|ts| ts.to_string()),
            created_at: entry.created_at.to_string(),
        }
    }
}

#[factory(WaitlistEntry)]
pub struct WaitlistEntryFactory;

impl WaitlistEntryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<WaitlistEntry> {
        create!(WaitlistEntry {
            event: Event::factory(),
            ticket_tier_id: None::<i64>,
            name: fake.name(),
            email: fake.email().to_lowercase(),
            notified_at: None::<Timestamp>,
        })
    }
}
