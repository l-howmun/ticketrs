use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::db;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;

use crate::config::ticketing::Ticketing;
use crate::http::handlers::dashboard;
use crate::models::{Event, EventAddon, EventPolicy, EventQuestion, EventSession, TicketTier, User};
use crate::support::media;

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    ticketing: Section<Ticketing>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let published = event.published && user.can_publish_events(&ticketing);

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .order_by(TicketTier::sort_order.asc())
        .get()
        .await?;

    let questions = EventQuestion::query()
        .filter(EventQuestion::event_id.eq(event.id))
        .order_by(EventQuestion::sort_order.asc())
        .order_by(EventQuestion::id.asc())
        .get()
        .await?;

    let addons = EventAddon::query()
        .filter(EventAddon::event_id.eq(event.id))
        .order_by(EventAddon::sort_order.asc())
        .order_by(EventAddon::id.asc())
        .get()
        .await?;

    let sessions = EventSession::query()
        .filter(EventSession::event_id.eq(event.id))
        .order_by(EventSession::sort_order.asc())
        .order_by(EventSession::id.asc())
        .get()
        .await?;

    let ulid = laravel::str::ulid().to_string();
    let suffix = &ulid[ulid.len() - 6..];
    let new_slug = format!("{}-copy-{suffix}", event.slug);
    let new_title = format!("{} (Next Edition)", event.title);
    let new_starts_at = laravel::time::Timestamp::from_second(event.starts_at.as_second() + 7 * 86_400)?;
    let new_ends_at = event
        .ends_at
        .map(|ends_at| laravel::time::Timestamp::from_second(ends_at.as_second() + 7 * 86_400))
        .transpose()?;

    let duplicated_cover = media::duplicate_media(event.cover_image_path.as_deref()).await?;
    let duplicated_qr = match media::duplicate_media(event.payment_qr_path.as_deref()).await {
        Ok(path) => path,
        Err(error) => {
            media::delete_media(duplicated_cover.as_deref()).await;
            return Err(error);
        }
    };

    let cloned_result = db::transaction(async |_tx| {
        let cloned = create!(Event {
            user_id: Some(user.id),
            title: new_title.clone(),
            slug: new_slug.clone(),
            description: event.description.clone(),
            venue: event.venue.clone(),
            city: event.city.clone(),
            starts_at: new_starts_at,
            ends_at: new_ends_at,
            timezone: event.timezone.clone(),
            currency: event.currency.clone(),
            organizer_name: event.organizer_name.clone(),
            is_free: event.is_free,
            payment_provider: event.payment_provider.clone(),
            payment_reference: event.payment_reference.clone(),
            payment_instructions: event.payment_instructions.clone(),
            cover_image_path: duplicated_cover.clone(),
            payment_qr_path: duplicated_qr.clone(),
            max_capacity: event.max_capacity,
            tax_label: event.tax_label.clone(),
            tax_rate_bps: event.tax_rate_bps,
            tax_inclusive: event.tax_inclusive,
            send_reminders: event.send_reminders,
            published,
        })
        .await?;

        let mut tier_id_map: HashMap<i64, i64> = HashMap::with_capacity(tiers.len());
        for tier in &tiers {
            let new_sales_start_at = tier
                .sales_start_at
                .map(|ts| laravel::time::Timestamp::from_second(ts.as_second() + 7 * 86_400))
                .transpose()?;
            let new_sales_end_at = tier
                .sales_end_at
                .map(|ts| laravel::time::Timestamp::from_second(ts.as_second() + 7 * 86_400))
                .transpose()?;

            let cloned_tier = create!(TicketTier {
                event_id: cloned.id,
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
                event_id: cloned.id,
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
                event_id: cloned.id,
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
                .map(|ts| laravel::time::Timestamp::from_second(ts.as_second() + 7 * 86_400))
                .transpose()?;
            let new_session_end = session
                .ends_at
                .map(|ts| laravel::time::Timestamp::from_second(ts.as_second() + 7 * 86_400))
                .transpose()?;
            let mapped_tier_id = session
                .allowed_tier_id
                .and_then(|old_id| tier_id_map.get(&old_id).copied());

            create!(EventSession {
                event_id: cloned.id,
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

        Ok(cloned)
    })
    .await;

    let cloned = match cloned_result {
        Ok(cloned) => cloned,
        Err(error) => {
            media::delete_media(duplicated_cover.as_deref()).await;
            media::delete_media(duplicated_qr.as_deref()).await;
            return Err(error);
        }
    };

    let toast = if cloned.published {
        format!("Duplicated '{}' with fresh ticket capacity!", cloned.title)
    } else {
        format!("Duplicated '{}' as a draft with fresh ticket capacity.", cloned.title)
    };
    inertia::flash("toast", toast)?;

    Ok(redirect!(dashboard::show, &cloned))
}
