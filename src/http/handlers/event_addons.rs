use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::dashboard;
use crate::models::{Event, EventAddon, EventPolicy, User};

const MAX_ADDONS_PER_EVENT: u64 = 20;
const DEFAULT_MAX_PER_ORDER: i32 = 5;

fn default_true() -> bool {
    true
}

#[laravel::input]
#[validate(authorize(EventPolicy::manage, route))]
pub struct AddonInput {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(max_length(300))]
    pub description: Option<String>,
    #[validate(min_value(0), max_value(100000000))]
    pub price_sen: i64,
    #[validate(min_value(1), max_value(100000))]
    pub capacity: Option<i32>,
    #[validate(min_value(1), max_value(20))]
    pub max_per_order: Option<i32>,
    #[serde(default = "default_true")]
    pub is_active: bool,
    pub sort_order: Option<i32>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<AddonInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    if event.is_free && form.price_sen > 0 {
        invalid!(
            price_sen => "Free RSVP events only support free ($0) add-ons. Switch the event to a paid provider to sell paid merchandise."
        );
    }

    let name = form.name.trim().to_owned();
    let description = form
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let max_per_order = form.max_per_order.unwrap_or(DEFAULT_MAX_PER_ORDER);
    let event_id = event.id;
    let price_sen = form.price_sen;
    let capacity = form.capacity;
    let is_active = form.is_active;
    let requested_sort = form.sort_order;

    db::transaction(async |_tx| {
        let existing = EventAddon::query()
            .filter(EventAddon::event_id.eq(event_id))
            .get()
            .await?;

        if existing.len() as u64 >= MAX_ADDONS_PER_EVENT {
            invalid!(name => format!("An event can have at most {MAX_ADDONS_PER_EVENT} add-ons."));
        }

        let sort_order = requested_sort.unwrap_or_else(|| {
            existing
                .iter()
                .map(|addon| addon.sort_order)
                .max()
                .map(|max| max + 1)
                .unwrap_or(0)
        });

        create!(EventAddon {
            event_id,
            name: name.clone(),
            description: description.clone(),
            price_sen,
            capacity,
            remaining: capacity,
            max_per_order,
            sort_order,
            is_active,
        })
        .await?;

        Ok(())
    })
    .await?;

    inertia::flash("toast", format!("Add-on '{name}' created."))?;
    Ok(redirect!(dashboard::show, &event))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    event: Event,
    mut addon: EventAddon,
    Valid(form): Valid<AddonInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;
    if addon.event_id != event.id {
        return Err(laravel::abort(404));
    }

    if event.is_free && form.price_sen > 0 {
        invalid!(
            price_sen => "Free RSVP events only support free ($0) add-ons. Switch the event to a paid provider to sell paid merchandise."
        );
    }

    let name = form.name.trim().to_owned();
    let description = form
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let max_per_order = form.max_per_order.unwrap_or(DEFAULT_MAX_PER_ORDER);
    let sort_order = form.sort_order.unwrap_or(addon.sort_order);

    let allocated = addon
        .capacity
        .map(|cap| (cap - addon.remaining.unwrap_or(0)).max(0))
        .unwrap_or(0);
    let new_remaining = match form.capacity {
        Some(new_cap) => {
            if new_cap < allocated {
                invalid!(
                    capacity => format!(
                        "Stock capacity cannot be below the {allocated} already reserved or sold."
                    )
                );
            }
            Some(new_cap - allocated)
        }
        None => None,
    };

    update!(addon {
        name: name.clone(),
        description,
        price_sen: form.price_sen,
        capacity: form.capacity,
        remaining: new_remaining,
        max_per_order,
        sort_order,
        is_active: form.is_active,
    })
    .await?;

    inertia::flash("toast", format!("Add-on '{name}' updated."))?;
    Ok(redirect!(dashboard::show, &event))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    event: Event,
    addon: EventAddon,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;
    if addon.event_id != event.id {
        return Err(laravel::abort(404));
    }

    let name = addon.name.clone();
    addon.delete().await?;

    inertia::flash(
        "toast",
        format!("Add-on '{name}' removed. Historical order snapshots were preserved."),
    )?;
    Ok(redirect!(dashboard::show, &event))
}
