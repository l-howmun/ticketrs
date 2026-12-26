use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Event, Order};

#[model]
pub struct EventAddon {
    pub id: i64,
    pub event_id: i64,
    pub name: String,
    pub description: Option<String>,
    #[default]
    pub price_sen: i64,
    pub capacity: Option<i32>,
    pub remaining: Option<i32>,
    #[default]
    pub max_per_order: i32,
    #[default]
    pub sort_order: i32,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EventAddonView {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub price_sen: i64,
    pub capacity: Option<i32>,
    pub remaining: Option<i32>,
    pub max_per_order: i32,
    pub sort_order: i32,
    pub is_active: bool,
    pub sold: u64,
}

impl EventAddonView {
    pub fn from_model(addon: EventAddon, sold: u64) -> Self {
        Self {
            id: addon.id,
            name: addon.name,
            description: addon.description,
            price_sen: addon.price_sen,
            capacity: addon.capacity,
            remaining: addon.remaining,
            max_per_order: addon.max_per_order,
            sort_order: addon.sort_order,
            is_active: addon.is_active,
            sold,
        }
    }
}

#[model]
pub struct OrderAddon {
    pub id: i64,
    pub order_id: i64,
    pub event_addon_id: Option<i64>,
    pub addon_name: String,
    pub unit_price_sen: i64,
    pub quantity: i32,
    pub total_sen: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
}

#[derive(Clone, Debug, Serialize)]
pub struct OrderAddonView {
    pub id: i64,
    pub event_addon_id: Option<i64>,
    pub addon_name: String,
    pub unit_price_sen: i64,
    pub quantity: i32,
    pub total_sen: i64,
}

impl From<OrderAddon> for OrderAddonView {
    fn from(row: OrderAddon) -> Self {
        Self {
            id: row.id,
            event_addon_id: row.event_addon_id,
            addon_name: row.addon_name,
            unit_price_sen: row.unit_price_sen,
            quantity: row.quantity,
            total_sen: row.total_sen,
        }
    }
}

#[factory(EventAddon)]
pub struct EventAddonFactory;

impl EventAddonFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<EventAddon> {
        create!(EventAddon {
            event: Event::factory(),
            name: format!("{} Merch", fake.word()),
            description: None::<String>,
            price_sen: 1500_i64,
            capacity: None::<i32>,
            remaining: None::<i32>,
            max_per_order: 5_i32,
            sort_order: 0_i32,
            is_active: true,
        })
    }

    pub fn with_stock(self, capacity: i32) -> Self {
        self.state(move |addon, _| addon.capacity(Some(capacity)).remaining(Some(capacity)))
    }
}
