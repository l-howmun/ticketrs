use std::collections::HashMap;

use laravel::config::Section;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;
use serde::Serialize;
use serde_json::json;

use crate::actions::check_ins::{self, CheckInResult};
use crate::config::ticketing::Ticketing;
use crate::http::handlers::check_ins as check_in_handlers;
use crate::models::{Event, TicketTier};

#[laravel::input]
pub struct SyncCheckInItem {
    #[validate(required, max_length(64))]
    pub client_id: String,
    #[validate(required, max_length(512))]
    pub payload: String,
    #[validate(max_length(64))]
    pub scanned_at: Option<String>,
    #[serde(default)]
    #[validate(min_value(1))]
    pub event_session_id: Option<i64>,
}

#[laravel::input]
#[validate(anyone)]
pub struct SyncCheckInsInput {
    #[validate(required, min_items(1), max_items(200))]
    pub scans: Vec<SyncCheckInItem>,
}

#[derive(Serialize)]
struct SyncScanOutcome {
    client_id: String,
    #[serde(flatten)]
    result: CheckInResult,
}

pub async fn store(
    event: Event,
    ticketing: Section<Ticketing>,
    input: ValidRequest<SyncCheckInsInput>,
) -> laravel::Result<Json<serde_json::Value>> {
    let (form, request) = input.into_parts();
    let actor = check_in_handlers::authorize_scanner(&request, &ticketing)?;

    let mut results = Vec::with_capacity(form.scans.len());
    let mut admitted = 0_u64;
    let mut already_checked_in = 0_u64;
    let mut rejected = 0_u64;

    for item in form.scans {
        let offline_scanned_at = item
            .scanned_at
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .and_then(|value| value.parse::<Timestamp>().ok());

        let result = check_ins::scan_ticket_for_session(
            &event,
            &item.payload,
            item.event_session_id,
            offline_scanned_at,
            actor.clone(),
        )
        .await?;

        match result {
            CheckInResult::Admitted { .. } => admitted += 1,
            CheckInResult::AlreadyCheckedIn { .. } => already_checked_in += 1,
            CheckInResult::WrongTier { .. }
            | CheckInResult::OrderVoided { .. }
            | CheckInResult::InvalidSignature { .. }
            | CheckInResult::WrongEvent { .. }
            | CheckInResult::NotFound { .. } => rejected += 1,
        }

        results.push(SyncScanOutcome {
            client_id: item.client_id,
            result,
        });
    }

    let (issued, checked_in) = check_ins::paid_check_in_stats(event.id).await?;
    let tier_names: HashMap<i64, String> = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .get()
        .await?
        .into_iter()
        .map(|t| (t.id, t.name))
        .collect();
    let sessions = check_ins::event_session_views(event.id, &tier_names).await?;

    Ok(Json(json!({
        "results": results,
        "summary": {
            "admitted": admitted,
            "already_checked_in": already_checked_in,
            "rejected": rejected,
        },
        "stats": {
            "issued": issued,
            "checkedIn": checked_in,
        },
        "sessions": sessions,
    })))
}
