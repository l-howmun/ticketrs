use std::collections::{HashMap, HashSet};

use laravel::auth::{Auth, Authenticated};
use laravel::config::Section;
use laravel::db;
use laravel::head::{self, Head, OgImage, OgType, TwitterCard};
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, ZonedDateTime, civil};
use laravel::validation::{InvalidInput, invalid};
use serde::Serialize;
use serde_json::json;

use crate::actions::orders;
use crate::config::ticketing::Ticketing;
use crate::http::handlers::{dashboard, organizer_profiles, waitlists};
use crate::models::{
    Event, EventAddon, EventAddonView, EventPolicy, EventQuestion, EventQuestionView, MAX_ACCESS_CODE_LEN, Order,
    PublicSeriesEvent, PublicTicketTierView, Ticket, TicketTier, User,
};
use crate::support::{custom_domains, media};

const DEFAULT_MAX_PER_ORDER: i32 = 5;

#[derive(Serialize)]
pub struct EventCard {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub description: String,
    pub venue: String,
    pub city: String,
    pub starts_at: String,
    pub ends_at: Option<String>,
    pub timezone: String,
    pub currency: String,
    pub organizer_name: String,
    pub organizer_handle: Option<String>,
    pub is_free: bool,
    pub payment_provider: String,
    pub cover_image_url: Option<String>,
    pub min_price_sen: i64,
    pub total_capacity: i64,
    pub total_remaining: i64,
    pub tiers_count: usize,
}

pub fn partition_event_cards(
    events: Vec<Event>,
    now_ts: Timestamp,
    resolve_handle: impl Fn(Option<i64>) -> Option<String>,
) -> (Vec<EventCard>, Vec<EventCard>, i64) {
    let mut upcoming = Vec::new();
    let mut past = Vec::new();
    let mut available_seats = 0_i64;

    for event in events {
        let is_past = event.ends_at.unwrap_or(event.starts_at) < now_ts;
        let public_tiers: Vec<&TicketTier> = event.ticket_tiers.iter().filter(|t| !t.is_hidden).collect();
        let min_price_sen = public_tiers.iter().map(|t| t.price_sen).min().unwrap_or(0);
        let total_capacity = event.public_effective_capacity(&event.ticket_tiers);
        let total_remaining = event.public_effective_remaining(&event.ticket_tiers, now_ts);
        let tiers_count = public_tiers.len();
        let organizer_handle = resolve_handle(event.user_id);

        let card = EventCard {
            id: event.id,
            title: event.title,
            slug: event.slug,
            description: event.description,
            venue: event.venue,
            city: event.city,
            starts_at: event.starts_at.to_string(),
            ends_at: event.ends_at.map(|ts| ts.to_string()),
            timezone: event.timezone,
            currency: event.currency,
            organizer_name: event.organizer_name,
            organizer_handle,
            is_free: event.is_free,
            payment_provider: event.payment_provider,
            cover_image_url: media::public_url(event.cover_image_path.as_deref()),
            min_price_sen,
            total_capacity,
            total_remaining,
            tiers_count,
        };

        if is_past {
            past.push((event.starts_at, event.id, card));
        } else {
            available_seats += total_remaining.max(0);
            upcoming.push(card);
        }
    }

    past.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    let past_cards: Vec<EventCard> = past.into_iter().take(12).map(|(_, _, card)| card).collect();

    (upcoming, past_cards, available_seats)
}

#[derive(Serialize)]
struct EditTierRow {
    id: i64,
    name: String,
    description: Option<String>,
    price_sen: i64,
    capacity: i32,
    remaining: i32,
    allocated: i32,
    max_per_order: i32,
    sort_order: i32,
    has_orders: bool,
    sales_start_at_local: Option<String>,
    sales_end_at_local: Option<String>,
    is_hidden: bool,
    access_code: Option<String>,
}

#[laravel::input]
pub struct StoreTierInput {
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(max_length(240))]
    pub description: Option<String>,
    #[validate(min_value(0), max_value(1000000000))]
    pub price_sen: i64,
    #[validate(min_value(1), max_value(100000))]
    pub capacity: i32,
    #[validate(min_value(1), max_value(20))]
    pub max_per_order: Option<i32>,
    #[validate(max_length(64))]
    pub sales_start_at: Option<String>,
    #[validate(max_length(64))]
    pub sales_end_at: Option<String>,
    #[serde(default)]
    pub is_hidden: bool,
    #[validate(max_length(40))]
    pub access_code: Option<String>,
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
    #[validate(required, max_length(64))]
    pub starts_at: String,
    #[validate(max_length(64))]
    pub ends_at: Option<String>,
    #[validate(required, max_length(64), timezone)]
    pub timezone: String,
    #[transform(uppercase)]
    #[validate(required, min_length(3), max_length(8))]
    pub currency: String,
    #[serde(default)]
    pub is_free: bool,
    #[validate(required, one_of(["free", "manual_qr", "sandbox", "toyyibpay", "billplz", "hitpay", "stripe"]))]
    pub payment_provider: String,
    #[validate(max_length(120))]
    pub payment_reference: Option<String>,
    #[validate(max_length(1000))]
    pub payment_instructions: Option<String>,
    #[validate(min_value(1), max_value(1000000))]
    pub max_capacity: Option<i32>,
    #[validate(max_length(32))]
    pub tax_label: Option<String>,
    #[serde(default)]
    #[validate(min_value(0), max_value(5000))]
    pub tax_rate_bps: i32,
    #[serde(default)]
    pub tax_inclusive: bool,
    #[serde(default = "default_true")]
    pub send_reminders: bool,
    pub published: Option<bool>,
    pub cover_image: Option<UploadedFile>,
    pub payment_qr: Option<UploadedFile>,
    #[validate(required, min_items(1), max_items(10))]
    pub tiers: Vec<StoreTierInput>,
}

fn default_true() -> bool {
    true
}

fn normalize_tax_settings(
    is_free: bool,
    raw_label: Option<&str>,
    raw_rate_bps: i32,
    raw_inclusive: bool,
) -> (Option<String>, i32, bool) {
    if is_free || raw_rate_bps <= 0 {
        return (None, 0, false);
    }
    let label = raw_label
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| "Tax".to_owned());
    (Some(label), raw_rate_bps.clamp(0, 5000), raw_inclusive)
}

#[laravel::input]
pub struct UpdateTierInput {
    pub id: Option<i64>,
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(max_length(240))]
    pub description: Option<String>,
    #[validate(min_value(0), max_value(1000000000))]
    pub price_sen: i64,
    #[validate(min_value(1), max_value(100000))]
    pub capacity: i32,
    #[validate(min_value(1), max_value(20))]
    pub max_per_order: Option<i32>,
    #[validate(max_length(64))]
    pub sales_start_at: Option<String>,
    #[validate(max_length(64))]
    pub sales_end_at: Option<String>,
    #[serde(default)]
    pub is_hidden: bool,
    #[validate(max_length(40))]
    pub access_code: Option<String>,
}

#[laravel::input]
#[validate(authorize(EventPolicy::manage, route))]
pub struct UpdateEvent {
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
    #[validate(required, max_length(64))]
    pub starts_at: String,
    #[validate(max_length(64))]
    pub ends_at: Option<String>,
    #[validate(required, max_length(64), timezone)]
    pub timezone: String,
    #[transform(uppercase)]
    #[validate(required, min_length(3), max_length(8))]
    pub currency: String,
    #[serde(default)]
    pub is_free: bool,
    #[validate(required, one_of(["free", "manual_qr", "sandbox", "toyyibpay", "billplz", "hitpay", "stripe"]))]
    pub payment_provider: String,
    #[validate(max_length(120))]
    pub payment_reference: Option<String>,
    #[validate(max_length(1000))]
    pub payment_instructions: Option<String>,
    #[validate(min_value(1), max_value(1000000))]
    pub max_capacity: Option<i32>,
    #[validate(max_length(32))]
    pub tax_label: Option<String>,
    #[serde(default)]
    #[validate(min_value(0), max_value(5000))]
    pub tax_rate_bps: i32,
    #[serde(default)]
    pub tax_inclusive: bool,
    #[serde(default = "default_true")]
    pub send_reminders: bool,
    #[serde(default)]
    pub published: bool,
    #[validate(required, min_items(1), max_items(10))]
    pub tiers: Vec<UpdateTierInput>,
}

pub async fn index(ticketing: Section<Ticketing>, request: Request) -> laravel::Result<Page> {
    if let Some(organizer) = custom_domains::resolve_organizer(&request, &ticketing).await? {
        return organizer_profiles::render_organizer_page(organizer, &ticketing, Some(&request)).await;
    }

    let _ = orders::release_all_expired().await;

    let events = Event::query()
        .filter(Event::published.eq(true))
        .with(Event::ticket_tiers)
        .order_by(Event::starts_at.asc())
        .order_by(Event::id.desc())
        .get()
        .await?;

    let owner_ids: Vec<i64> = events
        .iter()
        .filter_map(|event| event.user_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let handles_by_user: HashMap<i64, String> = if owner_ids.is_empty() {
        HashMap::new()
    } else {
        User::query()
            .filter(User::id.is_in(owner_ids))
            .get()
            .await?
            .into_iter()
            .filter(|owner| owner.can_publish_events(&ticketing))
            .filter_map(|owner| owner.organizer_handle.map(|handle| (owner.id, handle)))
            .collect()
    };

    let now_ts = laravel::now().timestamp();
    let (upcoming, past_cards, available_seats) = partition_event_cards(events, now_ts, |user_id| {
        user_id.and_then(|id| handles_by_user.get(&id).cloned())
    });

    let total_issued_tickets = db::query!(
        "SELECT COUNT(*) FROM tickets INNER JOIN orders ON orders.id = tickets.order_id WHERE orders.status = 'paid'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0)
    .max(0) as u64;
    let total_checked_in = db::query!(
        "SELECT COUNT(*) FROM tickets INNER JOIN orders ON orders.id = tickets.order_id WHERE orders.status = 'paid' AND tickets.checked_in_at IS NOT NULL"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0)
    .max(0) as u64;
    let events_count = upcoming.len();

    let config = laravel::config();
    head::merge(
        Head::new()
            .exact_title(format!("{} — Event Ticketing", config.app.name))
            .description(&ticketing.tagline)
            .og_type(OgType::Website)
            .meta("og:url", media::absolute_app_url("/")),
    );

    Ok(inertia::render(
        "Events/Index",
        props! {
            events => upcoming,
            pastEvents => past_cards,
            stats => json!({
                "eventsCount": events_count,
                "availableSeats": available_seats,
                "ticketsIssued": total_issued_tickets,
                "ticketsCheckedIn": total_checked_in,
                "laravelVersion": laravel::VERSION,
            }),
        },
    ))
}

pub async fn create(Authenticated(user): Authenticated<User>, ticketing: Section<Ticketing>) -> Page {
    let default_date = laravel::now()
        .in_tz(&ticketing.default_timezone)
        .unwrap_or_else(|_| laravel::now())
        .plus(14.days())
        .date();
    let default_starts_at = format!("{default_date}T19:00");
    let can_publish_events = user.can_publish_events(&ticketing);

    inertia::render(
        "Events/Create",
        props! {
            defaults => json!({
                "organizerName": user.name,
                "city": ticketing.default_city,
                "currency": ticketing.default_currency,
                "timezone": ticketing.default_timezone,
                "startsAt": default_starts_at,
                "paymentProvider": user.default_payment_provider,
                "paymentInstructions": user.payment_instructions,
                "defaultPaymentQrUrl": media::public_url(user.payment_qr_path.as_deref()),
                "canPublishEvents": can_publish_events,
            }),
        },
    )
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    ticketing: Section<Ticketing>,
    Valid(form): Valid<StoreEvent>,
) -> laravel::Result<Redirect> {
    let can_publish_events = user.can_publish_events(&ticketing);
    let published = form.published.unwrap_or(can_publish_events);
    if published && !can_publish_events {
        invalid!(published => "Your organizer account is pending admin approval. Save as Draft until approved.");
    }

    let (starts_at, ends_at) = parse_schedule(&form.starts_at, form.ends_at.as_deref(), &form.timezone)?;
    let mut tier_errors = InvalidInput::new();
    let mut parsed_tiers = Vec::with_capacity(form.tiers.len());
    for (index, tier) in form.tiers.iter().enumerate() {
        parsed_tiers.push(validate_tier_options(
            index,
            tier.sales_start_at.as_deref(),
            tier.sales_end_at.as_deref(),
            tier.is_hidden,
            tier.access_code.as_deref(),
            &form.timezone,
            &mut tier_errors,
        ));
    }
    if !tier_errors.is_empty() {
        return Err(tier_errors.into());
    }

    let validated_cover = match form.cover_image.as_ref() {
        Some(file) => Some(media::validate_uploaded_image(file, media::MAX_COVER_BYTES, "cover_image").await?),
        None => None,
    };
    let validated_qr = match form.payment_qr.as_ref() {
        Some(file) if !form.is_free => {
            Some(media::validate_uploaded_image(file, media::MAX_PAYMENT_QR_BYTES, "payment_qr").await?)
        }
        _ => None,
    };

    let slug = slugify(&form.title);
    let payment_provider = if form.is_free {
        "free".to_owned()
    } else {
        form.payment_provider.clone()
    };

    let cover_image_path = match validated_cover {
        Some(image) => Some(image.store(media::COVERS_FOLDER).await?),
        None => None,
    };
    let payment_qr_path = match validated_qr {
        Some(image) => match image.store(media::PAYMENT_QRS_FOLDER).await {
            Ok(path) => Some(path),
            Err(error) => {
                media::delete_media(cover_image_path.as_deref()).await;
                return Err(error);
            }
        },
        None => None,
    };

    let (tax_label, tax_rate_bps, tax_inclusive) = normalize_tax_settings(
        form.is_free,
        form.tax_label.as_deref(),
        form.tax_rate_bps,
        form.tax_inclusive,
    );

    let event_result = db::transaction(async |_tx| {
        let event = create!(Event {
            user_id: Some(user.id),
            title: form.title.clone(),
            slug,
            description: form.description.clone(),
            venue: form.venue.clone(),
            city: form.city.clone(),
            starts_at,
            ends_at,
            timezone: form.timezone.clone(),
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
            cover_image_path: cover_image_path.clone(),
            payment_qr_path: payment_qr_path.clone(),
            max_capacity: form.max_capacity,
            tax_label: tax_label.clone(),
            tax_rate_bps,
            tax_inclusive,
            send_reminders: form.send_reminders,
            published,
        })
        .await?;

        for (index, tier) in form.tiers.iter().enumerate() {
            let price_sen = if form.is_free { 0 } else { tier.price_sen };
            let max_per_order = tier.max_per_order.unwrap_or(DEFAULT_MAX_PER_ORDER);
            let (sales_start_at, sales_end_at, access_code) = parsed_tiers[index].clone();

            create!(TicketTier {
                event_id: event.id,
                name: tier.name.clone(),
                description: tier.description.clone(),
                price_sen,
                capacity: tier.capacity,
                remaining: tier.capacity,
                max_per_order,
                sort_order: index as i32,
                sales_start_at,
                sales_end_at,
                is_hidden: tier.is_hidden,
                access_code,
            })
            .await?;
        }

        Ok(event)
    })
    .await;

    let event = match event_result {
        Ok(event) => event,
        Err(error) => {
            media::delete_media(cover_image_path.as_deref()).await;
            media::delete_media(payment_qr_path.as_deref()).await;
            return Err(error);
        }
    };

    let toast = if event.published {
        "Event published! Ready for live ticket reservations."
    } else {
        "Event saved as draft. Only you can preview it until published."
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(show, &event))
}

pub async fn show(
    auth: Auth<User>,
    event: Event,
    ticketing: Section<Ticketing>,
    request: Request,
) -> laravel::Result<Page> {
    custom_domains::ensure_event_matches_request_host(&request, &event, &ticketing).await?;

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

    let now_ts = laravel::now().timestamp();
    let shared_remaining = event.shared_remaining(&tiers);
    let total_allocated = Event::total_allocated(&tiers);
    let has_hidden_tiers = tiers.iter().any(|t| t.is_hidden);
    let public_tiers: Vec<PublicTicketTierView> = tiers
        .into_iter()
        .filter(|t| !t.is_hidden)
        .map(|t| PublicTicketTierView::from_tier(t, now_ts, shared_remaining))
        .collect();

    let questions: Vec<EventQuestionView> = EventQuestion::query()
        .filter(EventQuestion::event_id.eq(event.id))
        .order_by(EventQuestion::sort_order.asc())
        .order_by(EventQuestion::id.asc())
        .get()
        .await?
        .into_iter()
        .map(EventQuestionView::from)
        .collect();

    let addons: Vec<EventAddonView> = EventAddon::query()
        .filter(EventAddon::event_id.eq(event.id) & EventAddon::is_active.eq(true))
        .order_by(EventAddon::sort_order.asc())
        .order_by(EventAddon::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|addon| EventAddonView::from_model(addon, 0))
        .collect();

    let owner = match event.user_id {
        Some(owner_id) => User::find(owner_id).await?,
        None => None,
    };
    let brand_color = owner.as_ref().and_then(User::normalized_brand_color);
    let organizer_profile = owner
        .filter(|owner| owner.can_publish_events(&ticketing))
        .and_then(|owner| {
            owner.organizer_handle.map(|handle| {
                json!({
                    "handle": handle,
                    "name": owner.name,
                })
            })
        });

    let series_events: Vec<PublicSeriesEvent> = match event.series_id {
        Some(series_id) => Event::query()
            .filter(
                Event::series_id.eq(Some(series_id))
                    & Event::published.eq(true)
                    & Event::id.ne(event.id)
                    & Event::starts_at.ge(now_ts),
            )
            .order_by(Event::starts_at.asc())
            .order_by(Event::id.asc())
            .limit(6)
            .get()
            .await?
            .into_iter()
            .map(PublicSeriesEvent::from)
            .collect(),
        None => Vec::new(),
    };

    let tickets_issued = db::query!(
        "SELECT COUNT(*) FROM tickets INNER JOIN orders ON orders.id = tickets.order_id WHERE tickets.event_id = {event.id} AND orders.status = 'paid'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0)
    .max(0) as u64;
    let tickets_checked_in = db::query!(
        "SELECT COUNT(*) FROM tickets INNER JOIN orders ON orders.id = tickets.order_id WHERE tickets.event_id = {event.id} AND orders.status = 'paid' AND tickets.checked_in_at IS NOT NULL"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0)
    .max(0) as u64;

    let cover_image_url = media::public_url(event.cover_image_path.as_deref());
    let config = laravel::config();
    let og_description = event.description.squish().limit(200);
    let on_custom_domain = custom_domains::resolve_organizer(&request, &ticketing).await?.is_some();
    let og_url = if on_custom_domain {
        format!("{}/events/{}", request.origin().trim_end_matches('/'), event.slug)
    } else {
        media::absolute_app_url(&format!("/events/{}", event.slug))
    };
    let mut page_head = Head::new()
        .title(&event.title)
        .description(&og_description)
        .og_type(OgType::Website)
        .og_title(format!("{} — {}", event.title, config.app.name))
        .og_description(&og_description)
        .meta("og:url", &og_url);

    if let Some(cover_path) = cover_image_url.as_deref() {
        page_head = page_head
            .og_image(OgImage::new(media::absolute_app_url(cover_path)).alt(&event.title))
            .twitter_card(TwitterCard::SummaryLargeImage);
    }

    if !event.published {
        page_head = page_head.hidden_from_robots();
    }

    head::merge(page_head);

    Ok(inertia::render(
        "Events/Show",
        props! {
            event,
            tiers => public_tiers,
            capacityInfo => json!({
                "maxCapacity": event.max_capacity,
                "sharedRemaining": shared_remaining,
                "totalAllocated": total_allocated,
                "hasHiddenTiers": has_hidden_tiers,
            }),
            questions,
            addons,
            coverImageUrl => cover_image_url,
            organizerProfile => organizer_profile,
            brandColor => brand_color,
            seriesEvents => series_events,
            canManage => can_manage,
            attendance => json!({
                "issued": tickets_issued,
                "checkedIn": tickets_checked_in,
            }),
        },
    ))
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    event: Event,
    ticketing: Section<Ticketing>,
) -> laravel::Result<Page> {
    user.authorize(EventPolicy::manage, &event).await?;
    let _ = orders::release_all_expired().await;

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .order_by(TicketTier::sort_order.asc())
        .order_by(TicketTier::id.asc())
        .get()
        .await?;

    let mut tiers_with_orders: HashSet<i64> = Order::query()
        .filter(Order::event_id.eq(event.id))
        .pluck(Order::ticket_tier_id)
        .await?
        .into_iter()
        .collect();

    for tier_id in Ticket::query()
        .filter(Ticket::event_id.eq(event.id))
        .pluck(Ticket::ticket_tier_id)
        .await?
    {
        tiers_with_orders.insert(tier_id);
    }

    let orders_count = Order::query().filter(Order::event_id.eq(event.id)).count().await?;
    let tickets_count = Ticket::query().filter(Ticket::event_id.eq(event.id)).count().await?;
    let total_allocated = Event::total_allocated(&tiers);

    let tier_rows: Vec<EditTierRow> = tiers
        .into_iter()
        .map(|tier| EditTierRow {
            id: tier.id,
            name: tier.name,
            description: tier.description,
            price_sen: tier.price_sen,
            capacity: tier.capacity,
            remaining: tier.remaining,
            allocated: (tier.capacity - tier.remaining).max(0),
            max_per_order: tier.max_per_order,
            sort_order: tier.sort_order,
            has_orders: tiers_with_orders.contains(&tier.id),
            sales_start_at_local: tier.sales_start_at.map(|ts| format_local_datetime(ts, &event.timezone)),
            sales_end_at_local: tier.sales_end_at.map(|ts| format_local_datetime(ts, &event.timezone)),
            is_hidden: tier.is_hidden,
            access_code: tier.access_code,
        })
        .collect();

    let starts_at_local = format_local_datetime(event.starts_at, &event.timezone);
    let ends_at_local = event.ends_at.map(|ts| format_local_datetime(ts, &event.timezone));
    let organizer_default_qr_url = match event.user_id {
        Some(owner_id) if owner_id == user.id => media::public_url(user.payment_qr_path.as_deref()),
        Some(owner_id) => User::find(owner_id)
            .await?
            .and_then(|owner| media::public_url(owner.payment_qr_path.as_deref())),
        None => None,
    };
    let cover_image_url = media::public_url(event.cover_image_path.as_deref());
    let payment_qr_url = media::public_url(event.payment_qr_path.as_deref());
    let can_publish_events = user.can_publish_events(&ticketing);
    let can_delete_event = user.can(EventPolicy::delete, &event).await?;

    Ok(inertia::render(
        "Events/Edit",
        props! {
            event,
            tiers => tier_rows,
            canPublishEvents => can_publish_events,
            canDeleteEvent => can_delete_event,
            schedule => json!({
                "startsAtLocal": starts_at_local,
                "endsAtLocal": ends_at_local,
            }),
            activity => json!({
                "ordersCount": orders_count,
                "ticketsCount": tickets_count,
                "totalAllocated": total_allocated,
            }),
            media => json!({
                "coverImageUrl": cover_image_url,
                "paymentQrUrl": payment_qr_url,
                "organizerDefaultPaymentQrUrl": organizer_default_qr_url,
            }),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut event: Event,
    ticketing: Section<Ticketing>,
    Valid(form): Valid<UpdateEvent>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    if form.published && !user.can_publish_events(&ticketing) {
        invalid!(published => "Your organizer account is pending admin approval. Keep this event as Draft until approved.");
    }

    let (starts_at, ends_at) = parse_schedule(&form.starts_at, form.ends_at.as_deref(), &form.timezone)?;
    let mut tier_errors = InvalidInput::new();
    let mut parsed_tiers = Vec::with_capacity(form.tiers.len());
    for (index, tier) in form.tiers.iter().enumerate() {
        parsed_tiers.push(validate_tier_options(
            index,
            tier.sales_start_at.as_deref(),
            tier.sales_end_at.as_deref(),
            tier.is_hidden,
            tier.access_code.as_deref(),
            &form.timezone,
            &mut tier_errors,
        ));
    }
    if !tier_errors.is_empty() {
        return Err(tier_errors.into());
    }

    let _ = orders::release_all_expired().await;

    let payment_provider = if form.is_free {
        "free".to_owned()
    } else {
        form.payment_provider.clone()
    };
    let payment_reference = if form.is_free {
        None
    } else {
        form.payment_reference.clone()
    };
    let payment_instructions = if form.is_free {
        None
    } else {
        form.payment_instructions.clone()
    };

    let event_id = event.id;
    let previous_remaining = waitlists::total_remaining_for_event(event_id).await?;
    let now_ts = laravel::now().timestamp();

    let updated_event = db::transaction(async |tx| {
        db::query!(tx, "UPDATE events SET updated_at = {now_ts} WHERE id = {event_id}")
            .update()
            .await?;

        let existing_tier_list = TicketTier::query()
            .filter(TicketTier::event_id.eq(event_id))
            .get()
            .await?;
        let total_allocated = Event::total_allocated(&existing_tier_list);

        let existing_tiers: HashMap<i64, TicketTier> =
            existing_tier_list.into_iter().map(|tier| (tier.id, tier)).collect();

        let mut errors = InvalidInput::new();
        let mut kept_ids = HashSet::new();

        if let Some(max_cap) = form.max_capacity
            && i64::from(max_cap) < total_allocated
        {
            errors.add(
                "max_capacity",
                format!("Event capacity cap cannot be less than the {total_allocated} ticket(s) already sold or held."),
            );
        }

        for (index, tier) in form.tiers.iter().enumerate() {
            let Some(tier_id) = tier.id else {
                continue;
            };

            if !kept_ids.insert(tier_id) {
                errors.add(format!("tiers.{index}.id"), "Duplicate ticket tier in request.");
                continue;
            }

            let Some(existing) = existing_tiers.get(&tier_id) else {
                errors.add(
                    format!("tiers.{index}.id"),
                    "Ticket tier does not belong to this event.",
                );
                continue;
            };

            let allocated = (existing.capacity - existing.remaining).max(0);
            if tier.capacity < allocated {
                errors.add(
                    format!("tiers.{index}.capacity"),
                    format!("Capacity cannot be less than the {allocated} ticket(s) already sold or held."),
                );
            }
        }

        let mut removed_ids = Vec::new();
        for existing in existing_tiers.values() {
            if kept_ids.contains(&existing.id) {
                continue;
            }

            let has_orders = Order::query()
                .filter(Order::ticket_tier_id.eq(existing.id))
                .exists()
                .await?;
            let has_tickets = Ticket::query()
                .filter(Ticket::ticket_tier_id.eq(existing.id))
                .exists()
                .await?;

            if has_orders || has_tickets {
                errors.add(
                    "tiers",
                    format!(
                        "Cannot remove tier '{}' because orders already exist for it.",
                        existing.name
                    ),
                );
            } else {
                removed_ids.push(existing.id);
            }
        }

        if !errors.is_empty() {
            return Err(errors.into());
        }

        let (tax_label, tax_rate_bps, tax_inclusive) = normalize_tax_settings(
            form.is_free,
            form.tax_label.as_deref(),
            form.tax_rate_bps,
            form.tax_inclusive,
        );

        update!(event {
            title: form.title.clone(),
            description: form.description.clone(),
            venue: form.venue.clone(),
            city: form.city.clone(),
            starts_at,
            ends_at,
            timezone: form.timezone.clone(),
            currency: form.currency.clone(),
            organizer_name: form.organizer_name.clone(),
            is_free: form.is_free,
            payment_provider: payment_provider.clone(),
            payment_reference: payment_reference.clone(),
            payment_instructions: payment_instructions.clone(),
            max_capacity: form.max_capacity,
            tax_label: tax_label.clone(),
            tax_rate_bps,
            tax_inclusive,
            send_reminders: form.send_reminders,
            published: form.published,
        })
        .await?;

        for removed_id in removed_ids {
            TicketTier::query()
                .filter(TicketTier::id.eq(removed_id) & TicketTier::event_id.eq(event_id))
                .delete()
                .await?;
        }

        for (index, tier) in form.tiers.iter().enumerate() {
            let price_sen = if form.is_free { 0 } else { tier.price_sen };
            let max_per_order = tier.max_per_order.unwrap_or(DEFAULT_MAX_PER_ORDER);
            let sort_order = index as i32;
            let (sales_start_at, sales_end_at, access_code) = parsed_tiers[index].clone();
            let is_hidden = tier.is_hidden;

            if let Some(tier_id) = tier.id {
                let tier_name = tier.name.clone();
                let tier_description = tier.description.clone();
                let new_capacity = tier.capacity;

                let affected = db::query!(
                    tx,
                    "UPDATE ticket_tiers
                     SET name = {tier_name},
                         description = {tier_description},
                         price_sen = {price_sen},
                         capacity = {new_capacity},
                         remaining = {new_capacity} - (capacity - remaining),
                         max_per_order = {max_per_order},
                         sort_order = {sort_order},
                         sales_start_at = {sales_start_at},
                         sales_end_at = {sales_end_at},
                         is_hidden = {is_hidden},
                         access_code = {access_code},
                         updated_at = {now_ts}
                     WHERE id = {tier_id}
                       AND event_id = {event_id}
                       AND {new_capacity} >= (capacity - remaining)"
                )
                .update()
                .await?;

                if affected == 0 {
                    let mut capacity_error = InvalidInput::new();
                    capacity_error.add(
                        format!("tiers.{index}.capacity"),
                        "Capacity cannot be less than the tickets already sold or held.",
                    );
                    return Err(capacity_error.into());
                }
            } else {
                create!(TicketTier {
                    event_id,
                    name: tier.name.clone(),
                    description: tier.description.clone(),
                    price_sen,
                    capacity: tier.capacity,
                    remaining: tier.capacity,
                    max_per_order,
                    sort_order,
                    sales_start_at,
                    sales_end_at,
                    is_hidden,
                    access_code,
                })
                .await?;
            }
        }

        Ok(event)
    })
    .await?;

    if previous_remaining == 0
        && updated_event.published
        && let Err(error) = waitlists::dispatch_if_reopened(event_id).await
    {
        tracing::error!(event_id, %error, "Failed to dispatch waitlist notifications after updating event capacity");
    }

    let toast = if updated_event.published {
        "Event updated and published."
    } else {
        "Event updated and saved as draft."
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(dashboard::show, &updated_event))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, event: Event) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::delete, &event).await?;

    let event_id = event.id;
    let title = event.title.clone();
    let cover_image_path = event.cover_image_path.clone();
    let payment_qr_path = event.payment_qr_path.clone();

    db::transaction(async |_tx| {
        let has_orders = Order::query().filter(Order::event_id.eq(event_id)).exists().await?;
        let has_tickets = Ticket::query().filter(Ticket::event_id.eq(event_id)).exists().await?;

        if has_orders || has_tickets {
            invalid!(
                event => "Cannot delete an event with existing orders or issued tickets. Switch the event to Draft (Unpublished) instead."
            );
        }

        TicketTier::query()
            .filter(TicketTier::event_id.eq(event_id))
            .delete()
            .await?;

        event.delete().await?;

        Ok(())
    })
    .await?;

    media::delete_media(cover_image_path.as_deref()).await;
    media::delete_media(payment_qr_path.as_deref()).await;

    inertia::flash("toast", format!("Event '{title}' has been deleted."))?;

    Ok(redirect!(dashboard::index))
}

fn parse_schedule(
    starts_at_raw: &str,
    ends_at_raw: Option<&str>,
    timezone: &str,
) -> Result<(Timestamp, Option<Timestamp>), InvalidInput> {
    let mut errors = InvalidInput::new();

    let starts_at = parse_event_datetime(starts_at_raw, timezone);
    if starts_at.is_none() {
        errors.add("starts_at", "Enter a valid start date and time.");
    }

    let ends_at = match ends_at_raw.map(str::trim).filter(|value| !value.is_empty()) {
        Some(raw) => {
            let parsed = parse_event_datetime(raw, timezone);
            if parsed.is_none() {
                errors.add("ends_at", "Enter a valid end date and time.");
            }
            parsed
        }
        None => None,
    };

    if let (Some(start), Some(end)) = (starts_at, ends_at)
        && end <= start
    {
        errors.add("ends_at", "End time must be after the start time.");
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    Ok((starts_at.expect("validated starts_at"), ends_at))
}

#[allow(clippy::too_many_arguments)]
fn validate_tier_options(
    index: usize,
    sales_start_raw: Option<&str>,
    sales_end_raw: Option<&str>,
    is_hidden: bool,
    access_code_raw: Option<&str>,
    timezone: &str,
    errors: &mut InvalidInput,
) -> (Option<Timestamp>, Option<Timestamp>, Option<String>) {
    let sales_start_at = match sales_start_raw.map(str::trim).filter(|value| !value.is_empty()) {
        Some(raw) => {
            let parsed = parse_event_datetime(raw, timezone);
            if parsed.is_none() {
                errors.add(
                    format!("tiers.{index}.sales_start_at"),
                    "Enter a valid sales start date and time.",
                );
            }
            parsed
        }
        None => None,
    };

    let sales_end_at = match sales_end_raw.map(str::trim).filter(|value| !value.is_empty()) {
        Some(raw) => {
            let parsed = parse_event_datetime(raw, timezone);
            if parsed.is_none() {
                errors.add(
                    format!("tiers.{index}.sales_end_at"),
                    "Enter a valid sales end date and time.",
                );
            }
            parsed
        }
        None => None,
    };

    if let (Some(start), Some(end)) = (sales_start_at, sales_end_at)
        && end <= start
    {
        errors.add(
            format!("tiers.{index}.sales_end_at"),
            "Sales end time must be after sales start time.",
        );
    }

    let access_code = if is_hidden {
        let normalized = TicketTier::normalize_access_code(access_code_raw.unwrap_or(""));
        if normalized.is_empty() {
            errors.add(
                format!("tiers.{index}.access_code"),
                "Access code is required for hidden tiers.",
            );
            None
        } else if normalized.len() > MAX_ACCESS_CODE_LEN {
            errors.add(
                format!("tiers.{index}.access_code"),
                format!("Access code must be {MAX_ACCESS_CODE_LEN} characters or fewer."),
            );
            None
        } else if !normalized
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            errors.add(
                format!("tiers.{index}.access_code"),
                "Access code may only contain letters, numbers, hyphens, and underscores.",
            );
            None
        } else {
            Some(normalized)
        }
    } else {
        None
    };

    (sales_start_at, sales_end_at, access_code)
}

pub(crate) fn parse_event_datetime(raw: &str, timezone: &str) -> Option<Timestamp> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Ok(ts) = trimmed.parse::<Timestamp>() {
        return Some(ts);
    }

    if let Ok(zoned) = trimmed.parse::<ZonedDateTime>() {
        return Some(zoned.timestamp());
    }

    trimmed
        .parse::<civil::DateTime>()
        .ok()
        .and_then(|dt| dt.in_tz(timezone).ok())
        .map(|zoned| zoned.timestamp())
}

fn format_local_datetime(ts: Timestamp, timezone: &str) -> String {
    let zoned = ts
        .in_tz(timezone)
        .or_else(|_| ts.in_tz("UTC"))
        .expect("UTC timezone always exists");

    zoned.format("%Y-%m-%dT%H:%M")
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
