use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{
    EventBroadcast, EventMember, EventMemberRole, EventQuestion, Order, PromoCode, Ticket, TicketTier, User,
    WaitlistEntry, WebhookEndpoint,
};

#[model(route_key = "slug")]
pub struct Event {
    pub id: i64,
    #[serde(skip)]
    pub user_id: Option<i64>,
    #[serde(skip)]
    pub series_id: Option<i64>,
    pub series_position: Option<i32>,
    pub title: String,
    pub slug: String,
    pub description: String,
    pub venue: String,
    pub city: String,
    pub starts_at: Timestamp,
    pub ends_at: Option<Timestamp>,
    #[default]
    pub timezone: String,
    #[default]
    pub currency: String,
    pub organizer_name: String,
    #[default]
    pub is_free: bool,
    #[default]
    pub payment_provider: String,
    pub payment_reference: Option<String>,
    pub payment_instructions: Option<String>,
    pub cover_image_path: Option<String>,
    pub payment_qr_path: Option<String>,
    pub max_capacity: Option<i32>,
    pub tax_label: Option<String>,
    #[default]
    pub tax_rate_bps: i32,
    #[default]
    pub tax_inclusive: bool,
    #[default]
    pub send_reminders: bool,
    #[default]
    pub published: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[has_many]
    pub ticket_tiers: HasMany<TicketTier>,
    #[has_many]
    pub orders: HasMany<Order>,
    #[has_many]
    pub tickets: HasMany<Ticket>,
    #[has_many]
    pub questions: HasMany<EventQuestion>,
    #[has_many]
    pub waitlist_entries: HasMany<WaitlistEntry>,
    #[has_many]
    pub broadcasts: HasMany<EventBroadcast>,
    #[has_many]
    pub promo_codes: HasMany<PromoCode>,
    #[has_many]
    pub webhook_endpoints: HasMany<WebhookEndpoint>,
}

impl Event {
    pub fn total_allocated(tiers: &[TicketTier]) -> i64 {
        tiers
            .iter()
            .map(|tier| i64::from((tier.capacity - tier.remaining).max(0)))
            .sum()
    }

    pub fn shared_remaining(&self, tiers: &[TicketTier]) -> Option<i64> {
        self.max_capacity
            .map(|cap| (i64::from(cap) - Self::total_allocated(tiers)).max(0))
    }

    pub fn public_effective_capacity(&self, tiers: &[TicketTier]) -> i64 {
        let sum: i64 = tiers
            .iter()
            .filter(|tier| !tier.is_hidden)
            .map(|tier| i64::from(tier.capacity.max(0)))
            .sum();

        match self.max_capacity {
            Some(cap) => sum.min(i64::from(cap.max(0))),
            None => sum,
        }
    }

    pub fn public_effective_remaining(&self, tiers: &[TicketTier], now: Timestamp) -> i64 {
        let sum: i64 = tiers
            .iter()
            .filter(|tier| !tier.is_hidden && !tier.has_sales_ended_at(now))
            .map(|tier| i64::from(tier.remaining.max(0)))
            .sum();

        match self.shared_remaining(tiers) {
            Some(shared) => sum.min(shared),
            None => sum,
        }
    }

    pub fn all_effective_capacity(&self, tiers: &[TicketTier]) -> i64 {
        let sum: i64 = tiers.iter().map(|tier| i64::from(tier.capacity.max(0))).sum();

        match self.max_capacity {
            Some(cap) => sum.min(i64::from(cap.max(0))),
            None => sum,
        }
    }

    pub fn all_effective_remaining(&self, tiers: &[TicketTier]) -> i64 {
        let sum: i64 = tiers.iter().map(|tier| i64::from(tier.remaining.max(0))).sum();

        match self.shared_remaining(tiers) {
            Some(shared) => sum.min(shared),
            None => sum,
        }
    }

    pub fn effective_tax_label(&self) -> &str {
        self.tax_label
            .as_deref()
            .map(str::trim)
            .filter(|label| !label.is_empty())
            .unwrap_or("Tax")
    }

    pub fn format_tax_rate_pct(rate_bps: i32) -> String {
        let clamped = rate_bps.max(0);
        let whole = clamped / 100;
        let frac = clamped % 100;
        if frac == 0 {
            whole.to_string()
        } else if frac % 10 == 0 {
            format!("{whole}.{}", frac / 10)
        } else {
            format!("{whole}.{frac:02}")
        }
    }
}

pub struct EventPolicy;

#[policy]
impl EventPolicy {
    pub async fn manage_team(user: &User, event: &Event) -> laravel::Result<Access> {
        if Self::owns_or_admin(user, event) {
            Ok(Access::allow())
        } else {
            Ok(Access::deny("Only the event owner can manage team members."))
        }
    }

    pub async fn delete(user: &User, event: &Event) -> laravel::Result<Access> {
        if Self::owns_or_admin(user, event) {
            Ok(Access::allow())
        } else {
            Ok(Access::deny("Only the event owner can delete this event."))
        }
    }

    pub async fn manage(user: &User, event: &Event) -> laravel::Result<Access> {
        if Self::owns_or_admin(user, event)
            || matches!(
                Self::member_role(user, event).await?,
                Some(role) if role.can_manage_event()
            )
        {
            Ok(Access::allow())
        } else {
            Ok(Access::deny("Only the event organizer can manage this event."))
        }
    }

    pub async fn manage_finance(user: &User, event: &Event) -> laravel::Result<Access> {
        if Self::owns_or_admin(user, event)
            || matches!(
                Self::member_role(user, event).await?,
                Some(role) if role.can_manage_finance()
            )
        {
            Ok(Access::allow())
        } else {
            Ok(Access::deny(
                "Only the organizer or finance team can access orders and invoices.",
            ))
        }
    }

    pub async fn scan(user: &User, event: &Event) -> laravel::Result<Access> {
        if Self::owns_or_admin(user, event)
            || matches!(
                Self::member_role(user, event).await?,
                Some(role) if role.can_scan()
            )
        {
            Ok(Access::allow())
        } else {
            Ok(Access::deny(
                "Only the organizer or a signed volunteer scanner link can check in tickets.",
            ))
        }
    }
}

impl EventPolicy {
    pub fn owns_or_admin(user: &User, event: &Event) -> bool {
        user.is_admin || event.user_id == Some(user.id)
    }

    pub async fn member_role(user: &User, event: &Event) -> laravel::Result<Option<EventMemberRole>> {
        let role = EventMember::query()
            .filter(EventMember::event_id.eq(event.id) & EventMember::user_id.eq(user.id))
            .first()
            .await?
            .map(|member| member.role);
        Ok(role)
    }
}

#[factory(Event)]
pub struct EventFactory;

impl EventFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Event> {
        let slug = format!("event-{}", laravel::str::ulid());

        create!(Event {
            user_id: None::<i64>,
            series_id: None::<i64>,
            series_position: None::<i32>,
            title: fake.sentence(),
            slug,
            description: fake.paragraph(),
            venue: "REXKL Hall".to_owned(),
            city: "Kuala Lumpur".to_owned(),
            starts_at: laravel::now().plus(14.days()).timestamp(),
            ends_at: None::<Timestamp>,
            timezone: "Asia/Kuala_Lumpur".to_owned(),
            currency: "MYR".to_owned(),
            organizer_name: fake.name(),
            is_free: false,
            payment_provider: "sandbox".to_owned(),
            payment_reference: None::<String>,
            payment_instructions: None::<String>,
            cover_image_path: None::<String>,
            payment_qr_path: None::<String>,
            max_capacity: None::<i32>,
            tax_label: None::<String>,
            tax_rate_bps: 0_i32,
            tax_inclusive: false,
            send_reminders: true,
            published: true,
        })
    }

    pub fn owned_by(self, user: &User) -> Self {
        let user_id = user.id;
        self.state(move |event, _| event.user_id(Some(user_id)))
    }

    pub fn with_max_capacity(self, max_capacity: i32) -> Self {
        self.state(move |event, _| event.max_capacity(Some(max_capacity)))
    }
}
