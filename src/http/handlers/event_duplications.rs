use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;

use crate::http::handlers::dashboard;
use crate::models::{Event, EventPolicy, TicketTier, User};

pub async fn store(Authenticated(user): Authenticated<User>, event: Event) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .order_by(TicketTier::sort_order.asc())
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

    let cloned = db::transaction(async |_tx| {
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
            published: true,
        })
        .await?;

        for tier in &tiers {
            create!(TicketTier {
                event_id: cloned.id,
                name: tier.name.clone(),
                description: tier.description.clone(),
                price_sen: tier.price_sen,
                capacity: tier.capacity,
                remaining: tier.capacity,
                max_per_order: tier.max_per_order,
                sort_order: tier.sort_order,
            })
            .await?;
        }

        Ok(cloned)
    })
    .await?;

    inertia::flash(
        "toast",
        format!("Duplicated '{}' with fresh ticket capacity!", cloned.title),
    )?;

    Ok(redirect!(dashboard::show, &cloned))
}
