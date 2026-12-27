use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Event, Order, TicketTier};

#[model]
pub struct Ticket {
    pub id: i64,
    pub code: String,
    pub order_id: i64,
    pub event_id: i64,
    pub ticket_tier_id: i64,
    pub bulk_batch_id: Option<i64>,
    pub attendee_name: String,
    pub attendee_email: String,
    pub qr_payload: String,
    pub checked_in_at: Option<Timestamp>,
    #[default]
    pub transfer_count: i32,
    pub transferred_at: Option<Timestamp>,
    pub reminder_sent_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to]
    pub ticket_tier: BelongsTo<TicketTier>,
}

impl Ticket {
    pub fn is_checked_in(&self) -> bool {
        self.checked_in_at.is_some()
    }

    pub fn is_transferred_away_from(&self, order: &Order) -> bool {
        self.transferred_at.is_some()
            && self.attendee_email.trim().to_lowercase() != order.buyer_email.trim().to_lowercase()
    }
}

#[factory(Ticket)]
pub struct TicketFactory;

impl TicketFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Ticket> {
        let ulid = laravel::str::ulid().to_string().to_uppercase();
        let code = format!("TKT-{}", &ulid[ulid.len() - 10..]);

        create!(Ticket {
            code: code.clone(),
            order: Order::factory(),
            event: Event::factory(),
            ticket_tier: TicketTier::factory(),
            bulk_batch_id: None::<i64>,
            attendee_name: fake.name(),
            attendee_email: fake.email(),
            qr_payload: format!("TK1.{code}.1.1.0000000000000000"),
            checked_in_at: None::<Timestamp>,
            transfer_count: 0_i32,
            transferred_at: None::<Timestamp>,
            reminder_sent_at: None::<Timestamp>,
        })
    }
}
