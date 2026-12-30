use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::bulk_batches::{self, BulkBatchError, CreateBulkBatchRequest, MAX_BULK_QUANTITY};
use crate::http::handlers::{dashboard, events};
use crate::models::{BulkBatch, Event, EventPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreBulkBatch {
    #[validate(min_value(1))]
    pub ticket_tier_id: i64,
    #[validate(required, max_length(160))]
    pub company_name: String,
    #[validate(required, max_length(120))]
    pub contact_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub contact_email: String,
    #[validate(max_length(80))]
    pub billing_tax_id: Option<String>,
    #[validate(max_length(500))]
    pub billing_address: Option<String>,
    #[validate(max_length(80))]
    pub purchase_order_ref: Option<String>,
    #[validate(max_length(500))]
    pub notes: Option<String>,
    #[validate(min_value(1), max_value(500))]
    pub quantity: i32,
    pub unit_price_sen: Option<i64>,
    #[validate(max_length(40))]
    pub due_at: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateBulkBatch {
    pub claims_enabled: Option<bool>,
    #[validate(max_length(80))]
    pub purchase_order_ref: Option<String>,
    #[validate(max_length(500))]
    pub notes: Option<String>,
    #[validate(max_length(40))]
    pub due_at: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<StoreBulkBatch>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage_finance, &event).await?;

    let due_at = match trimmed_opt(form.due_at.as_deref()) {
        Some(raw) => {
            let candidate = if raw.len() == 10 && raw.as_bytes().get(4).copied() == Some(b'-') {
                format!("{raw}T23:59")
            } else {
                raw
            };
            let Some(parsed) = events::parse_event_datetime(&candidate, &event.timezone) else {
                invalid!(due_at => "Enter a valid invoice due date.");
            };
            Some(parsed)
        }
        None => None,
    };

    let result = bulk_batches::create_batch(CreateBulkBatchRequest {
        event_id: event.id,
        ticket_tier_id: form.ticket_tier_id,
        company_name: form.company_name.trim().to_owned(),
        contact_name: form.contact_name.trim().to_owned(),
        contact_email: form.contact_email.trim().to_lowercase(),
        billing_tax_id: trimmed_opt(form.billing_tax_id.as_deref()),
        billing_address: trimmed_opt(form.billing_address.as_deref()),
        purchase_order_ref: trimmed_opt(form.purchase_order_ref.as_deref()),
        notes: trimmed_opt(form.notes.as_deref()),
        quantity: form.quantity,
        unit_price_sen: form.unit_price_sen,
        due_at,
    })
    .await;

    let batch = match result {
        Ok(batch) => batch,
        Err(BulkBatchError::InvalidQuantity) => {
            invalid!(quantity => format!("Quantity must be between 1 and {MAX_BULK_QUANTITY} seats."));
        }
        Err(BulkBatchError::InvalidPrice) => {
            invalid!(unit_price_sen => "Unit price cannot be negative.");
        }
        Err(BulkBatchError::TierNotFound) => {
            invalid!(ticket_tier_id => "Selected ticket tier was not found for this event.");
        }
        Err(BulkBatchError::SoldOut) => {
            invalid!(quantity => "Not enough seats remaining for this sponsor allocation.");
        }
        Err(BulkBatchError::NotFound) => return Err(laravel::abort(404)),
        Err(BulkBatchError::InvalidState(msg)) => invalid!(quantity => msg),
        Err(BulkBatchError::Unexpected(err)) => return Err(err),
    };

    inertia::flash(
        "toast",
        format!(
            "Sponsor batch {} created — {} seats reserved under company invoice.",
            batch.code, batch.quantity
        ),
    )?;

    Ok(redirect!(dashboard::show, &event))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    event: Event,
    mut batch: BulkBatch,
    Valid(form): Valid<UpdateBulkBatch>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage_finance, &event).await?;
    laravel::abort_unless(batch.event_id == event.id, 404)?;

    let due_at = match form.due_at.as_deref() {
        Some(raw) if raw.trim().is_empty() => None,
        Some(raw) => {
            let trimmed = raw.trim();
            let candidate = if trimmed.len() == 10 && trimmed.as_bytes().get(4).copied() == Some(b'-') {
                format!("{trimmed}T23:59")
            } else {
                trimmed.to_owned()
            };
            let Some(parsed) = events::parse_event_datetime(&candidate, &event.timezone) else {
                invalid!(due_at => "Enter a valid invoice due date.");
            };
            Some(parsed)
        }
        None => batch.due_at,
    };

    let claims_enabled = form.claims_enabled.unwrap_or(batch.claims_enabled);
    let purchase_order_ref = match form.purchase_order_ref {
        Some(raw) => trimmed_opt(Some(&raw)),
        None => batch.purchase_order_ref.clone(),
    };
    let notes = match form.notes {
        Some(raw) => trimmed_opt(Some(&raw)),
        None => batch.notes.clone(),
    };

    update!(batch {
        claims_enabled,
        purchase_order_ref,
        notes,
        due_at,
    })
    .await?;

    inertia::flash("toast", format!("Sponsor batch {} updated.", batch.code))?;

    Ok(redirect!(dashboard::show, &event))
}

fn trimmed_opt(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim).filter(|v| !v.is_empty()).map(str::to_owned)
}
