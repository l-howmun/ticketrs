use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::Event;

pub const MAX_ACCESS_CODE_LEN: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TierSalesStatus {
    OnSale,
    Scheduled,
    Ended,
    SoldOut,
}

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
    pub sales_start_at: Option<Timestamp>,
    pub sales_end_at: Option<Timestamp>,
    #[default]
    pub is_hidden: bool,
    #[serde(skip)]
    pub access_code: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
}

impl TicketTier {
    pub fn normalize_access_code(raw: &str) -> String {
        raw.trim().to_ascii_uppercase()
    }

    pub fn matches_access_code(&self, raw_code: &str) -> bool {
        let candidate = Self::normalize_access_code(raw_code);
        if candidate.is_empty() {
            return false;
        }

        let Some(stored) = self.access_code.as_deref() else {
            return false;
        };

        let expected = Self::normalize_access_code(stored);
        if expected.is_empty() || expected.len() != candidate.len() {
            return false;
        }

        expected
            .bytes()
            .zip(candidate.bytes())
            .fold(0_u8, |acc, (left, right)| acc | (left ^ right))
            == 0
    }

    pub fn has_sales_started_at(&self, now: Timestamp) -> bool {
        self.sales_start_at.is_none_or(|start| now >= start)
    }

    pub fn has_sales_ended_at(&self, now: Timestamp) -> bool {
        self.sales_end_at.is_some_and(|end| now >= end)
    }

    pub fn effective_remaining(&self, shared_remaining: Option<i64>) -> i32 {
        let raw = i64::from(self.remaining.max(0));
        match shared_remaining {
            Some(shared) => raw.min(shared.max(0)) as i32,
            None => raw as i32,
        }
    }

    pub fn sales_status_at(&self, now: Timestamp, shared_remaining: Option<i64>) -> TierSalesStatus {
        if self.has_sales_ended_at(now) {
            TierSalesStatus::Ended
        } else if self.effective_remaining(shared_remaining) <= 0 {
            TierSalesStatus::SoldOut
        } else if !self.has_sales_started_at(now) {
            TierSalesStatus::Scheduled
        } else {
            TierSalesStatus::OnSale
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PublicTicketTierView {
    pub id: i64,
    pub event_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub price_sen: i64,
    pub capacity: i32,
    pub remaining: i32,
    pub tier_remaining: i32,
    pub max_per_order: i32,
    pub sort_order: i32,
    pub sales_start_at: Option<String>,
    pub sales_end_at: Option<String>,
    pub is_hidden: bool,
    pub sales_status: TierSalesStatus,
}

impl PublicTicketTierView {
    pub fn from_tier(tier: TicketTier, now: Timestamp, shared_remaining: Option<i64>) -> Self {
        let effective_remaining = tier.effective_remaining(shared_remaining);
        let sales_status = tier.sales_status_at(now, shared_remaining);

        Self {
            id: tier.id,
            event_id: tier.event_id,
            name: tier.name,
            description: tier.description,
            price_sen: tier.price_sen,
            capacity: tier.capacity,
            remaining: effective_remaining,
            tier_remaining: tier.remaining,
            max_per_order: tier.max_per_order,
            sort_order: tier.sort_order,
            sales_start_at: tier.sales_start_at.map(|ts| ts.to_string()),
            sales_end_at: tier.sales_end_at.map(|ts| ts.to_string()),
            is_hidden: tier.is_hidden,
            sales_status,
        }
    }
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
            sales_start_at: None::<Timestamp>,
            sales_end_at: None::<Timestamp>,
            is_hidden: false,
            access_code: None::<String>,
        })
    }

    pub fn with_capacity(self, capacity: i32) -> Self {
        self.state(move |tier, _| tier.capacity(capacity).remaining(capacity))
    }

    pub fn free(self) -> Self {
        self.state(|tier, _| tier.price_sen(0_i64))
    }

    pub fn hidden(self, access_code: &str) -> Self {
        let normalized = TicketTier::normalize_access_code(access_code);
        self.state(move |tier, _| tier.is_hidden(true).access_code(Some(normalized.clone())))
    }

    pub fn sales_window(self, start: Option<Timestamp>, end: Option<Timestamp>) -> Self {
        self.state(move |tier, _| tier.sales_start_at(start).sales_end_at(end))
    }
}
