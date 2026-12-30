use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::bulk_batches::{self, BulkBatchError};
use crate::http::handlers::dashboard;
use crate::models::{BulkBatch, Event, EventPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct MarkBulkBatchPaid {
    #[validate(max_length(120))]
    pub payment_ref: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    batch: BulkBatch,
    Valid(form): Valid<MarkBulkBatchPaid>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage_finance, &event).await?;
    laravel::abort_unless(batch.event_id == event.id, 404)?;

    let message = match bulk_batches::mark_paid(batch.id, event.id, form.payment_ref).await {
        Ok(updated) => format!(
            "Sponsor batch {} marked paid — claim link and CSV attendee import are now active.",
            updated.code
        ),
        Err(BulkBatchError::NotFound) => return Err(laravel::abort(404)),
        Err(BulkBatchError::InvalidState(msg)) => msg.to_owned(),
        Err(BulkBatchError::Unexpected(err)) => return Err(err),
        Err(err) => err.to_string(),
    };

    inertia::flash("toast", message)?;

    Ok(redirect!(dashboard::show, &event))
}
