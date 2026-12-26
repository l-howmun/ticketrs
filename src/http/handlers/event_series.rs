use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::event_series;
use crate::config::ticketing::Ticketing;
use crate::http::handlers::dashboard;
use crate::models::{Event, EventPolicy, SeriesCadence, User};

#[laravel::input]
#[validate(authorize(EventPolicy::manage, route))]
pub struct GenerateEventSeriesInput {
    #[validate(required, one_of(["weekly", "biweekly", "monthly"]))]
    pub cadence: String,
    #[validate(min_value(1), max_value(12))]
    pub count: i32,
    #[serde(default)]
    pub publish: bool,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    ticketing: Section<Ticketing>,
    Valid(form): Valid<GenerateEventSeriesInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    if form.publish && !user.can_publish_events(&ticketing) {
        invalid!(
            publish => "Your organizer account is pending admin approval. Generate series occurrences as Drafts until approved."
        );
    }

    let Some(cadence) = SeriesCadence::from_str_name(&form.cadence) else {
        invalid!(cadence => "Choose weekly, biweekly, or monthly cadence.");
    };

    let (_series, created) =
        event_series::generate_occurrences(&user, &event, cadence, form.count as usize, form.publish).await?;

    let state_label = if form.publish { "published" } else { "draft" };
    let plural = if created.len() == 1 {
        "occurrence"
    } else {
        "occurrences"
    };
    inertia::flash(
        "toast",
        format!(
            "Generated {} {} {} ({}).",
            created.len(),
            cadence.label().to_ascii_lowercase(),
            plural,
            state_label
        ),
    )?;

    Ok(redirect!(dashboard::show, &event))
}
