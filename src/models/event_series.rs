use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Event, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SeriesCadence {
    Weekly,
    Biweekly,
    Monthly,
}

impl SeriesCadence {
    pub fn from_str_name(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "weekly" => Some(Self::Weekly),
            "biweekly" => Some(Self::Biweekly),
            "monthly" => Some(Self::Monthly),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Weekly => "Weekly",
            Self::Biweekly => "Biweekly",
            Self::Monthly => "Monthly",
        }
    }
}

#[model(table = "event_series")]
pub struct EventSeries {
    pub id: i64,
    #[serde(skip)]
    pub user_id: i64,
    pub title: String,
    pub slug: String,
    pub cadence: SeriesCadence,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EventSeriesOccurrenceView {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub starts_at: String,
    pub ends_at: Option<String>,
    pub timezone: String,
    pub published: bool,
    pub series_position: Option<i32>,
    pub is_current: bool,
}

impl EventSeriesOccurrenceView {
    pub fn from_event(event: Event, current_event_id: i64) -> Self {
        Self {
            id: event.id,
            title: event.title,
            slug: event.slug,
            starts_at: event.starts_at.to_string(),
            ends_at: event.ends_at.map(|ts| ts.to_string()),
            timezone: event.timezone,
            published: event.published,
            series_position: event.series_position,
            is_current: event.id == current_event_id,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct EventSeriesView {
    pub id: i64,
    pub title: String,
    pub cadence: SeriesCadence,
    pub occurrences: Vec<EventSeriesOccurrenceView>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PublicSeriesEvent {
    pub id: i64,
    pub title: String,
    pub slug: String,
    pub starts_at: String,
    pub ends_at: Option<String>,
    pub timezone: String,
    pub city: String,
    pub venue: String,
}

impl From<Event> for PublicSeriesEvent {
    fn from(event: Event) -> Self {
        Self {
            id: event.id,
            title: event.title,
            slug: event.slug,
            starts_at: event.starts_at.to_string(),
            ends_at: event.ends_at.map(|ts| ts.to_string()),
            timezone: event.timezone,
            city: event.city,
            venue: event.venue,
        }
    }
}
