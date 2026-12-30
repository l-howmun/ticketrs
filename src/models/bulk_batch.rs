use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Event, Order, TicketTier};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BulkBatchStatus {
    Invoiced,
    Paid,
    Voided,
    Cancelled,
}

#[model(route_key = "code")]
pub struct BulkBatch {
    pub id: i64,
    pub code: String,
    pub event_id: i64,
    pub ticket_tier_id: i64,
    pub order_id: i64,
    pub company_name: String,
    pub contact_name: String,
    pub contact_email: String,
    pub billing_tax_id: Option<String>,
    pub billing_address: Option<String>,
    pub purchase_order_ref: Option<String>,
    pub notes: Option<String>,
    pub quantity: i32,
    #[default]
    pub claimed_count: i32,
    pub unit_price_sen: i64,
    #[default]
    pub tax_sen: i64,
    pub total_sen: i64,
    #[default]
    pub status: BulkBatchStatus,
    pub due_at: Option<Timestamp>,
    pub paid_at: Option<Timestamp>,
    pub claim_token: String,
    #[default]
    pub claims_enabled: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to]
    pub ticket_tier: BelongsTo<TicketTier>,
    #[belongs_to]
    pub order: BelongsTo<Order>,
}

impl BulkBatch {
    pub fn remaining_claims(&self) -> i32 {
        (self.quantity - self.claimed_count).max(0)
    }

    pub fn can_claim(&self) -> bool {
        self.status == BulkBatchStatus::Paid && self.claims_enabled && self.claimed_count < self.quantity
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct BulkBatchView {
    pub id: i64,
    pub code: String,
    pub event_id: i64,
    pub ticket_tier_id: i64,
    pub tier_name: String,
    pub order_id: i64,
    pub order_reference: String,
    pub company_name: String,
    pub contact_name: String,
    pub contact_email: String,
    pub billing_tax_id: Option<String>,
    pub billing_address: Option<String>,
    pub purchase_order_ref: Option<String>,
    pub notes: Option<String>,
    pub quantity: i32,
    pub claimed_count: i32,
    pub remaining_claims: i32,
    pub unit_price_sen: i64,
    pub tax_sen: i64,
    pub total_sen: i64,
    pub status: BulkBatchStatus,
    pub due_at: Option<String>,
    pub paid_at: Option<String>,
    pub claims_enabled: bool,
    pub claim_url: String,
    pub invoice_url: String,
    pub invoice_pdf_url: String,
    pub created_at: String,
}

impl BulkBatchView {
    pub fn from_model(
        batch: BulkBatch,
        tier_name: String,
        order_reference: String,
        claim_url: String,
        invoice_url: String,
        invoice_pdf_url: String,
    ) -> Self {
        let remaining_claims = batch.remaining_claims();
        Self {
            id: batch.id,
            code: batch.code,
            event_id: batch.event_id,
            ticket_tier_id: batch.ticket_tier_id,
            tier_name,
            order_id: batch.order_id,
            order_reference,
            company_name: batch.company_name,
            contact_name: batch.contact_name,
            contact_email: batch.contact_email,
            billing_tax_id: batch.billing_tax_id,
            billing_address: batch.billing_address,
            purchase_order_ref: batch.purchase_order_ref,
            notes: batch.notes,
            quantity: batch.quantity,
            claimed_count: batch.claimed_count,
            remaining_claims,
            unit_price_sen: batch.unit_price_sen,
            tax_sen: batch.tax_sen,
            total_sen: batch.total_sen,
            status: batch.status,
            due_at: batch.due_at.map(|ts| ts.to_string()),
            paid_at: batch.paid_at.map(|ts| ts.to_string()),
            claims_enabled: batch.claims_enabled,
            claim_url,
            invoice_url,
            invoice_pdf_url,
            created_at: batch.created_at.to_string(),
        }
    }
}

#[factory(BulkBatch)]
pub struct BulkBatchFactory;

impl BulkBatchFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<BulkBatch> {
        let ulid = laravel::str::ulid().to_string().to_uppercase();
        let code = format!("BLK-{}", &ulid[ulid.len() - 8..]);
        let claim_token = format!("{}{}", laravel::str::ulid(), laravel::str::ulid()).to_ascii_lowercase();

        create!(BulkBatch {
            code,
            event: Event::factory(),
            ticket_tier: TicketTier::factory(),
            order: Order::factory(),
            company_name: "Acme Corp".to_owned(),
            contact_name: fake.name(),
            contact_email: fake.email(),
            billing_tax_id: None::<String>,
            billing_address: None::<String>,
            purchase_order_ref: None::<String>,
            notes: None::<String>,
            quantity: 10_i32,
            claimed_count: 0_i32,
            unit_price_sen: 5000_i64,
            tax_sen: 0_i64,
            total_sen: 50000_i64,
            status: BulkBatchStatus::Invoiced,
            due_at: None::<Timestamp>,
            paid_at: None::<Timestamp>,
            claim_token,
            claims_enabled: true,
        })
    }
}
