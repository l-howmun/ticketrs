use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Event, TicketTier};

pub const MAX_PROMO_CODE_LEN: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PromoDiscountType {
    Percentage,
    Fixed,
    Comp,
}

impl PromoDiscountType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Percentage => "percentage",
            Self::Fixed => "fixed",
            Self::Comp => "comp",
        }
    }
}

#[model]
pub struct PromoCode {
    pub id: i64,
    pub event_id: i64,
    pub ticket_tier_id: Option<i64>,
    pub code: String,
    pub discount_type: PromoDiscountType,
    pub discount_value: i64,
    pub max_redemptions: Option<i32>,
    #[default]
    pub redeemed_count: i32,
    pub expires_at: Option<Timestamp>,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub event: BelongsTo<Event>,
    #[belongs_to]
    pub ticket_tier: BelongsTo<Option<TicketTier>>,
}

impl PromoCode {
    pub fn normalize_code(raw: &str) -> String {
        raw.trim().to_ascii_uppercase()
    }

    /// Computes the discount in minor currency units (sen), safely clamped to `0..=subtotal_sen`.
    pub fn compute_discount_sen(&self, subtotal_sen: i64) -> i64 {
        if subtotal_sen <= 0 {
            return 0;
        }

        match self.discount_type {
            PromoDiscountType::Comp => subtotal_sen,
            PromoDiscountType::Fixed => self.discount_value.clamp(0, subtotal_sen),
            PromoDiscountType::Percentage => {
                let pct = self.discount_value.clamp(0, 100);
                let discount = (i128::from(subtotal_sen) * i128::from(pct)) / 100;
                discount.clamp(0, i128::from(subtotal_sen)) as i64
            }
        }
    }

    pub fn is_expired_at(&self, now: Timestamp) -> bool {
        self.expires_at.is_some_and(|exp| exp <= now)
    }

    pub fn is_exhausted(&self) -> bool {
        self.max_redemptions.is_some_and(|max| self.redeemed_count >= max)
    }

    pub fn applies_to_tier(&self, tier_id: i64) -> bool {
        self.ticket_tier_id.is_none() || self.ticket_tier_id == Some(tier_id)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PromoCodeView {
    pub id: i64,
    pub event_id: i64,
    pub ticket_tier_id: Option<i64>,
    pub tier_name: Option<String>,
    pub code: String,
    pub discount_type: PromoDiscountType,
    pub discount_value: i64,
    pub max_redemptions: Option<i32>,
    pub redeemed_count: i32,
    pub expires_at: Option<String>,
    pub is_active: bool,
    pub is_expired: bool,
    pub is_exhausted: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl PromoCodeView {
    pub fn from_model(promo: PromoCode, tier_name: Option<String>, now: Timestamp) -> Self {
        let is_expired = promo.is_expired_at(now);
        let is_exhausted = promo.is_exhausted();

        Self {
            id: promo.id,
            event_id: promo.event_id,
            ticket_tier_id: promo.ticket_tier_id,
            tier_name,
            code: promo.code,
            discount_type: promo.discount_type,
            discount_value: promo.discount_value,
            max_redemptions: promo.max_redemptions,
            redeemed_count: promo.redeemed_count,
            expires_at: promo.expires_at.map(|ts| ts.to_string()),
            is_active: promo.is_active,
            is_expired,
            is_exhausted,
            created_at: promo.created_at.to_string(),
            updated_at: promo.updated_at.to_string(),
        }
    }
}

#[factory(PromoCode)]
pub struct PromoCodeFactory;

impl PromoCodeFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<PromoCode> {
        let ulid = laravel::str::ulid().to_string().to_uppercase();
        let code = format!("PROMO-{}", &ulid[ulid.len() - 6..]);

        create!(PromoCode {
            event: Event::factory(),
            ticket_tier_id: None::<i64>,
            code,
            discount_type: PromoDiscountType::Percentage,
            discount_value: 20_i64,
            max_redemptions: None::<i32>,
            redeemed_count: 0_i32,
            expires_at: None::<Timestamp>,
            is_active: true,
        })
    }

    pub fn with_code(self, code: &str) -> Self {
        let normalized = PromoCode::normalize_code(code);
        self.state(move |promo, _| promo.code(normalized.clone()))
    }

    pub fn percentage(self, percent: i64) -> Self {
        self.state(move |promo, _| {
            promo
                .discount_type(PromoDiscountType::Percentage)
                .discount_value(percent)
        })
    }

    pub fn fixed(self, amount_sen: i64) -> Self {
        self.state(move |promo, _| promo.discount_type(PromoDiscountType::Fixed).discount_value(amount_sen))
    }

    pub fn comp(self) -> Self {
        self.state(|promo, _| promo.discount_type(PromoDiscountType::Comp).discount_value(100_i64))
    }

    pub fn for_tier(self, tier: &TicketTier) -> Self {
        let tier_id = tier.id;
        self.state(move |promo, _| promo.ticket_tier_id(Some(tier_id)))
    }

    pub fn max_uses(self, max: i32) -> Self {
        self.state(move |promo, _| promo.max_redemptions(Some(max)))
    }

    pub fn inactive(self) -> Self {
        self.state(|promo, _| promo.is_active(false))
    }

    pub fn expired(self) -> Self {
        let past = laravel::now().minus(1.hours()).timestamp();
        self.state(move |promo, _| promo.expires_at(Some(past)))
    }
}
