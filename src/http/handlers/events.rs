use laravel::auth::{Auth, Authenticated};
use laravel::config::Section;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::orders;
use crate::config::ticketing::Ticketing;
use crate::models::{Event, EventPolicy, Ticket, TicketTier, User};

#[derive(Serialize)]
struct EventCard {
    id: i64,
    title: String,
    slug: String,
    description: String,
    venue: String,
    city: String,
    starts_at: String,
    currency: String,
    organizer_name: String,
    is_free: bool,
    payment_provider: String,
    min_price_sen: i64,
    total_capacity: i64,
    total_remaining: i64,
    tiers_count: usize,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreEvent {
    #[validate(required, max_length(160))]
    pub title: String,
    #[validate(required, max_length(2000))]
    pub description: String,
    #[validate(required, max_length(160))]
    pub venue: String,
    #[validate(required, max_length(80))]
    pub city: String,
    #[validate(required, max_length(120))]
    pub organizer_name: String,
    #[validate(min_value(1), max_value(365))]
    pub starts_in_days: i64,
    #[transform(uppercase)]
    #[validate(required, min_length(3), max_length(8))]
    pub currency: String,
    #[serde(default)]
    pub is_free: bool,
    #[validate(required, one_of(["free", "manual_qr", "sandbox", "toyyibpay", "billplz", "stripe"]))]
    pub payment_provider: String,
    #[validate(max_length(120))]
    pub payment_reference: Option<String>,
    #[validate(max_length(1000))]
    pub payment_instructions: Option<String>,
    #[validate(required, max_length(100))]
    pub tier_name: String,
    #[validate(max_length(240))]
    pub tier_description: Option<String>,
    #[validate(min_value(0), max_value(10000000))]
    pub tier_price_sen: i64,
    #[validate(min_value(1), max_value(100000))]
    pub tier_capacity: i32,
    #[validate(max_length(100))]
    pub second_tier_name: Option<String>,
    #[validate(min_value(0), max_value(10000000))]
    pub second_tier_price_sen: Option<i64>,
    #[validate(min_value(1), max_value(100000))]
    pub second_tier_capacity: Option<i32>,
}

pub async fn index() -> laravel::Result<Page> {
    let _ = orders::release_all_expired().await;

    let events = Event::query()
        .filter(Event::published.eq(true))
        .with(Event::ticket_tiers)
        .order_by(Event::starts_at.asc())
        .order_by(Event::id.desc())
        .get()
        .await?;

    let cards: Vec<EventCard> = events
        .into_iter()
        .map(|event| {
            let tiers = event.ticket_tiers.iter();
            let min_price_sen = tiers.clone().map(|t| t.price_sen).min().unwrap_or(0);
            let total_capacity: i64 = tiers.clone().map(|t| i64::from(t.capacity)).sum();
            let total_remaining: i64 = tiers.clone().map(|t| i64::from(t.remaining)).sum();
            let tiers_count = event.ticket_tiers.len();

            EventCard {
                id: event.id,
                title: event.title,
                slug: event.slug,
                description: event.description,
                venue: event.venue,
                city: event.city,
                starts_at: event.starts_at.to_string(),
                currency: event.currency,
                organizer_name: event.organizer_name,
                is_free: event.is_free,
                payment_provider: event.payment_provider,
                min_price_sen,
                total_capacity,
                total_remaining,
                tiers_count,
            }
        })
        .collect();

    let total_issued_tickets = Ticket::query().count().await?;
    let total_checked_in = Ticket::query()
        .filter(Ticket::checked_in_at.is_not_null())
        .count()
        .await?;
    let events_count = cards.len();

    Ok(inertia::render(
        "Events/Index",
        props! {
            events => cards,
            stats => serde_json::json!({
                "eventsCount": events_count,
                "ticketsIssued": total_issued_tickets,
                "ticketsCheckedIn": total_checked_in,
                "laravelVersion": laravel::VERSION,
            }),
        },
    ))
}

pub async fn create(Authenticated(user): Authenticated<User>, ticketing: Section<Ticketing>) -> Page {
    inertia::render(
        "Events/Create",
        props! {
            defaults => serde_json::json!({
                "organizerName": user.name,
                "currency": ticketing.default_currency,
                "paymentProvider": user.default_payment_provider,
                "paymentInstructions": user.payment_instructions,
            }),
        },
    )
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StoreEvent>,
) -> laravel::Result<Redirect> {
    let slug = slugify(&form.title);
    let starts_at = laravel::now().plus(form.starts_in_days.days()).timestamp();
    let payment_provider = if form.is_free {
        "free".to_owned()
    } else {
        form.payment_provider.clone()
    };
    let primary_price_sen = if form.is_free { 0 } else { form.tier_price_sen };

    let event = db::transaction(async |_tx| {
        let event = create!(Event {
            user_id: Some(user.id),
            title: form.title.clone(),
            slug,
            description: form.description.clone(),
            venue: form.venue.clone(),
            city: form.city.clone(),
            starts_at,
            currency: form.currency.clone(),
            organizer_name: form.organizer_name.clone(),
            is_free: form.is_free,
            payment_provider: payment_provider.clone(),
            payment_reference: if form.is_free {
                None
            } else {
                form.payment_reference.clone()
            },
            payment_instructions: if form.is_free {
                None
            } else {
                form.payment_instructions.clone()
            },
            published: true,
        })
        .await?;

        create!(TicketTier {
            event_id: event.id,
            name: form.tier_name.clone(),
            description: form.tier_description.clone(),
            price_sen: primary_price_sen,
            capacity: form.tier_capacity,
            remaining: form.tier_capacity,
            max_per_order: 5_i32,
            sort_order: 0_i32,
        })
        .await?;

        if let (Some(name), Some(capacity)) = (form.second_tier_name.clone(), form.second_tier_capacity) {
            let price_sen = if form.is_free {
                0
            } else {
                form.second_tier_price_sen.unwrap_or(0)
            };

            create!(TicketTier {
                event_id: event.id,
                name,
                description: None::<String>,
                price_sen,
                capacity,
                remaining: capacity,
                max_per_order: 5_i32,
                sort_order: 1_i32,
            })
            .await?;
        }

        Ok(event)
    })
    .await?;

    inertia::flash("toast", "Event published! Ready for live ticket reservations.")?;

    Ok(redirect!(show, &event))
}

pub async fn show(auth: Auth<User>, event: Event) -> laravel::Result<Page> {
    let can_manage = match auth.user().await? {
        Some(user) => user.can(EventPolicy::manage, &event).await?,
        None => false,
    };

    if !event.published && !can_manage {
        return Err(laravel::abort(404));
    }

    let _ = orders::release_all_expired().await;

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .order_by(TicketTier::sort_order.asc())
        .order_by(TicketTier::id.asc())
        .get()
        .await?;

    let tickets_issued = Ticket::query().filter(Ticket::event_id.eq(event.id)).count().await?;
    let tickets_checked_in = Ticket::query()
        .filter(Ticket::event_id.eq(event.id) & Ticket::checked_in_at.is_not_null())
        .count()
        .await?;

    Ok(inertia::render(
        "Events/Show",
        props! {
            event,
            tiers,
            canManage => can_manage,
            attendance => serde_json::json!({
                "issued": tickets_issued,
                "checkedIn": tickets_checked_in,
            }),
        },
    ))
}

fn slugify(title: &str) -> String {
    let base: String = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|segment| !segment.is_empty())
        .take(6)
        .collect::<Vec<_>>()
        .join("-");

    let ulid = laravel::str::ulid().to_string();
    let suffix = &ulid[ulid.len() - 6..];

    if base.is_empty() {
        format!("event-{suffix}")
    } else {
        format!("{base}-{suffix}")
    }
}
