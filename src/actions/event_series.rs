use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};

use crate::models::{Event, EventAddon, EventQuestion, EventSeries, EventSession, SeriesCadence, TicketTier, User};
use crate::support::media;

pub const MAX_GENERATE_OCCURRENCES: usize = 12;

/// Shifts `ts` from the anchor's civil date/time in `timezone` by `step` cadence intervals.
/// Callers should pass increasing `step` values against the original anchor so month-end dates
/// clamp cleanly (e.g. Jan 31 -> Feb 28 -> Mar 31) without drifting.
pub fn shift_timestamp_by_cadence(
    ts: Timestamp,
    timezone: &str,
    cadence: SeriesCadence,
    step: i32,
) -> laravel::Result<Timestamp> {
    let zoned = ts.in_tz(timezone).or_else(|_| ts.in_tz("UTC"))?;
    let shifted = match cadence {
        SeriesCadence::Weekly => zoned.checked_add((7 * step).days())?,
        SeriesCadence::Biweekly => zoned.checked_add((14 * step).days())?,
        SeriesCadence::Monthly => zoned.checked_add(step.months())?,
    };
    Ok(shifted.timestamp())
}

pub async fn generate_occurrences(
    owner: &User,
    source_event: &Event,
    cadence: SeriesCadence,
    count: usize,
    publish: bool,
) -> laravel::Result<(EventSeries, Vec<Event>)> {
    if !(1..=MAX_GENERATE_OCCURRENCES).contains(&count) {
        return Err(laravel::Error::msg(format!(
            "Occurrence count must be between 1 and {MAX_GENERATE_OCCURRENCES}."
        )));
    }

    let (existing_series, anchor, next_position) = if let Some(series_id) = source_event.series_id {
        let series = EventSeries::find_or_fail(series_id).await?;
        let existing_events = Event::query()
            .filter(Event::series_id.eq(Some(series_id)))
            .order_by(Event::series_position.desc())
            .order_by(Event::starts_at.desc())
            .get()
            .await?;
        let existing_count = existing_events.len() as i32;
        let latest = existing_events
            .into_iter()
            .next()
            .unwrap_or_else(|| source_event.clone());
        let next_pos = latest.series_position.unwrap_or(existing_count) + 1;
        (Some(series), latest, next_pos)
    } else {
        (None, source_event.clone(), 2)
    };

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(anchor.id))
        .order_by(TicketTier::sort_order.asc())
        .order_by(TicketTier::id.asc())
        .get()
        .await?;

    let questions = EventQuestion::query()
        .filter(EventQuestion::event_id.eq(anchor.id))
        .order_by(EventQuestion::sort_order.asc())
        .order_by(EventQuestion::id.asc())
        .get()
        .await?;

    let addons = EventAddon::query()
        .filter(EventAddon::event_id.eq(anchor.id))
        .order_by(EventAddon::sort_order.asc())
        .order_by(EventAddon::id.asc())
        .get()
        .await?;

    let sessions = EventSession::query()
        .filter(EventSession::event_id.eq(anchor.id))
        .order_by(EventSession::sort_order.asc())
        .order_by(EventSession::id.asc())
        .get()
        .await?;

    let mut media_copies: Vec<(Option<String>, Option<String>)> = Vec::with_capacity(count);
    for _ in 0..count {
        let cover_copy = match media::duplicate_media(anchor.cover_image_path.as_deref()).await {
            Ok(path) => path,
            Err(error) => {
                cleanup_media_copies(&media_copies).await;
                return Err(error);
            }
        };
        let qr_copy = match media::duplicate_media(anchor.payment_qr_path.as_deref()).await {
            Ok(path) => path,
            Err(error) => {
                media::delete_media(cover_copy.as_deref()).await;
                cleanup_media_copies(&media_copies).await;
                return Err(error);
            }
        };
        media_copies.push((cover_copy, qr_copy));
    }

    let series_base_slug = truncate_chars(
        existing_series
            .as_ref()
            .map(|s| s.slug.as_str())
            .unwrap_or(source_event.slug.as_str()),
        150,
    );
    let source_title = truncate_chars(&source_event.title, 160);
    let occurrence_title = existing_series
        .as_ref()
        .map(|s| s.title.clone())
        .unwrap_or_else(|| anchor.title.clone());
    let owner_id = owner.id;
    let source_clone = source_event.clone();
    let media_for_tx = media_copies.clone();

    let tx_result = db::transaction(async |_tx| {
        let series = match existing_series {
            Some(series) => series,
            None => {
                let suffix = short_ulid_suffix();
                let series_slug = format!("{}-series-{suffix}", truncate_chars(&source_event.slug, 160));
                let created_series = create!(EventSeries {
                    user_id: owner_id,
                    title: source_title.clone(),
                    slug: series_slug,
                    cadence,
                })
                .await?;

                let mut source_row = source_clone.clone();
                update!(source_row {
                    series_id: Some(created_series.id),
                    series_position: Some(1_i32),
                })
                .await?;

                created_series
            }
        };

        let mut created_events = Vec::with_capacity(count);
        for (idx, (cover_copy, qr_copy)) in media_for_tx.iter().enumerate() {
            let step = (idx + 1) as i32;
            let pos = next_position + idx as i32;
            let new_starts_at = shift_timestamp_by_cadence(anchor.starts_at, &anchor.timezone, cadence, step)?;
            let new_ends_at = anchor
                .ends_at
                .map(|ts| shift_timestamp_by_cadence(ts, &anchor.timezone, cadence, step))
                .transpose()?;
            let new_slug = format!("{series_base_slug}-s{pos}-{}", short_ulid_suffix());

            let created = create!(Event {
                user_id: Some(owner_id),
                series_id: Some(series.id),
                series_position: Some(pos),
                title: occurrence_title.clone(),
                slug: new_slug,
                description: anchor.description.clone(),
                venue: anchor.venue.clone(),
                city: anchor.city.clone(),
                starts_at: new_starts_at,
                ends_at: new_ends_at,
                timezone: anchor.timezone.clone(),
                currency: anchor.currency.clone(),
                organizer_name: anchor.organizer_name.clone(),
                is_free: anchor.is_free,
                payment_provider: anchor.payment_provider.clone(),
                payment_reference: anchor.payment_reference.clone(),
                payment_instructions: anchor.payment_instructions.clone(),
                cover_image_path: cover_copy.clone(),
                payment_qr_path: qr_copy.clone(),
                max_capacity: anchor.max_capacity,
                tax_label: anchor.tax_label.clone(),
                tax_rate_bps: anchor.tax_rate_bps,
                tax_inclusive: anchor.tax_inclusive,
                send_reminders: anchor.send_reminders,
                published: publish,
            })
            .await?;

            let mut tier_id_map: HashMap<i64, i64> = HashMap::with_capacity(tiers.len());
            for tier in &tiers {
                let new_sales_start_at = tier
                    .sales_start_at
                    .map(|ts| shift_timestamp_by_cadence(ts, &anchor.timezone, cadence, step))
                    .transpose()?;
                let new_sales_end_at = tier
                    .sales_end_at
                    .map(|ts| shift_timestamp_by_cadence(ts, &anchor.timezone, cadence, step))
                    .transpose()?;

                let cloned_tier = create!(TicketTier {
                    event_id: created.id,
                    name: tier.name.clone(),
                    description: tier.description.clone(),
                    price_sen: tier.price_sen,
                    capacity: tier.capacity,
                    remaining: tier.capacity,
                    max_per_order: tier.max_per_order,
                    sort_order: tier.sort_order,
                    sales_start_at: new_sales_start_at,
                    sales_end_at: new_sales_end_at,
                    is_hidden: tier.is_hidden,
                    access_code: tier.access_code.clone(),
                })
                .await?;
                tier_id_map.insert(tier.id, cloned_tier.id);
            }

            for question in &questions {
                create!(EventQuestion {
                    event_id: created.id,
                    label: question.label.clone(),
                    field_type: question.field_type,
                    options_json: question.options_json.clone(),
                    is_required: question.is_required,
                    sort_order: question.sort_order,
                })
                .await?;
            }

            for addon in &addons {
                create!(EventAddon {
                    event_id: created.id,
                    name: addon.name.clone(),
                    description: addon.description.clone(),
                    price_sen: addon.price_sen,
                    capacity: addon.capacity,
                    remaining: addon.capacity,
                    max_per_order: addon.max_per_order,
                    sort_order: addon.sort_order,
                    is_active: addon.is_active,
                })
                .await?;
            }

            for session in &sessions {
                let new_session_start = session
                    .starts_at
                    .map(|ts| shift_timestamp_by_cadence(ts, &anchor.timezone, cadence, step))
                    .transpose()?;
                let new_session_end = session
                    .ends_at
                    .map(|ts| shift_timestamp_by_cadence(ts, &anchor.timezone, cadence, step))
                    .transpose()?;
                let mapped_tier_id = session
                    .allowed_tier_id
                    .and_then(|old_id| tier_id_map.get(&old_id).copied());

                create!(EventSession {
                    event_id: created.id,
                    name: session.name.clone(),
                    description: session.description.clone(),
                    location: session.location.clone(),
                    starts_at: new_session_start,
                    ends_at: new_session_end,
                    allowed_tier_id: mapped_tier_id,
                    sort_order: session.sort_order,
                })
                .await?;
            }

            created_events.push(created);
        }

        Ok((series, created_events))
    })
    .await;

    match tx_result {
        Ok(result) => Ok(result),
        Err(error) => {
            cleanup_media_copies(&media_copies).await;
            Err(error)
        }
    }
}

async fn cleanup_media_copies(copies: &[(Option<String>, Option<String>)]) {
    for (cover, qr) in copies {
        media::delete_media(cover.as_deref()).await;
        media::delete_media(qr.as_deref()).await;
    }
}

fn short_ulid_suffix() -> String {
    let ulid = laravel::str::ulid().to_string();
    ulid[ulid.len() - 6..].to_ascii_lowercase()
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}
