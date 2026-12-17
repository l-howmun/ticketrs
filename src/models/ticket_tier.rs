use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Event;

#[model]
pub struct TicketTier {
    pub id: i64,
    pub event_id: i64,
    pub name: String,
    pub description: Option<String>,
    #[default]
    pub price_sen: i64,
    pub capacity: i32,
    pub remaining: i32,
    #[default]
    pub max_per_order: i32,
    #[default]
    pub sort_order: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
}

#[factory(TicketTier)]
pub struct TicketTierFactory;

impl TicketTierFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<TicketTier> {
        create!(TicketTier {
            event: Event::factory(),
            name: "Early Bird".to_owned(),
            description: Some("Standard entry with QR pass".to_owned()),
            price_sen: 3500_i64,
            capacity: 50_i32,
            remaining: 50_i32,
            max_per_order: 5_i32,
            sort_order: 0_i32,
        })
    }

    pub fn with_capacity(self, capacity: i32) -> Self {
        self.state(move |tier, _| tier.capacity(capacity).remaining(capacity))
    }

    pub fn free(self) -> Self {
        self.state(|tier, _| tier.price_sen(0_i64))
    }
}
