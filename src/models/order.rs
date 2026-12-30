use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::workflow::RunId;
use serde::{Deserialize, Serialize};

use crate::models::{Event, OrderAnswer, Ticket, TicketTier};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    Pending,
    Paid,
    Expired,
    Cancelled,
    Voided,
}

#[model(route_key = "reference")]
pub struct Order {
    pub id: i64,
    pub reference: String,
    pub event_id: i64,
    pub ticket_tier_id: i64,
    pub buyer_name: String,
    pub buyer_email: String,
    pub quantity: i32,
    pub unit_price_sen: i64,
    pub promo_code_id: Option<i64>,
    pub promo_code: Option<String>,
    #[default]
    pub discount_sen: i64,
    #[default]
    pub addons_total_sen: i64,
    #[default]
    pub tax_sen: i64,
    pub total_sen: i64,
    #[default]
    pub status: OrderStatus,
    pub hold_expires_at: Timestamp,
    pub paid_at: Option<Timestamp>,
    pub voided_at: Option<Timestamp>,
    pub void_reason: Option<String>,
    pub needs_refund_at: Option<Timestamp>,
    pub needs_refund_ref: Option<String>,
    #[default]
    pub is_comp: bool,
    #[default]
    pub is_bulk_invoice: bool,
    pub receipt_note: Option<String>,
    #[serde(skip)]
    pub receipt_image_path: Option<String>,
    pub payment_provider: Option<String>,
    pub payment_ref: Option<String>,
    pub gateway_bill_id: Option<String>,
    pub workflow_run_id: Option<RunId>,
    #[serde(skip)]
    pub client_ip: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to]
    pub ticket_tier: BelongsTo<TicketTier>,
    #[has_many]
    pub tickets: HasMany<Ticket>,
    #[has_many]
    pub answers: HasMany<OrderAnswer>,
}

impl Order {
    pub fn is_pending(&self) -> bool {
        self.status == OrderStatus::Pending
    }

    pub fn is_paid(&self) -> bool {
        self.status == OrderStatus::Paid
    }

    pub fn is_voided(&self) -> bool {
        self.status == OrderStatus::Voided
    }
}

#[factory(Order)]
pub struct OrderFactory;

impl OrderFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Order> {
        let code = laravel::str::ulid().to_string().to_uppercase();
        let reference = format!("TK-{}", &code[code.len() - 8..]);

        create!(Order {
            reference,
            event: Event::factory(),
            ticket_tier: TicketTier::factory(),
            buyer_name: fake.name(),
            buyer_email: fake.email(),
            quantity: 1_i32,
            unit_price_sen: 3500_i64,
            promo_code_id: None::<i64>,
            promo_code: None::<String>,
            discount_sen: 0_i64,
            addons_total_sen: 0_i64,
            tax_sen: 0_i64,
            total_sen: 3500_i64,
            status: OrderStatus::Pending,
            hold_expires_at: laravel::now().plus(10.minutes()).timestamp(),
            paid_at: None::<Timestamp>,
            voided_at: None::<Timestamp>,
            void_reason: None::<String>,
            needs_refund_at: None::<Timestamp>,
            needs_refund_ref: None::<String>,
            is_comp: false,
            is_bulk_invoice: false,
            receipt_note: None::<String>,
            receipt_image_path: None::<String>,
            payment_provider: None::<String>,
            payment_ref: None::<String>,
            gateway_bill_id: None::<String>,
            workflow_run_id: None::<RunId>,
        })
    }
}
