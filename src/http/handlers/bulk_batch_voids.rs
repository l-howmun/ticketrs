use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::bulk_batches::{self, BulkBatchError};
use crate::http::handlers::dashboard;
use crate::models::{BulkBatch, BulkBatchStatus, Event, EventPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct VoidBulkBatch {
    #[validate(max_length(255))]
    pub reason: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    batch: BulkBatch,
    Valid(form): Valid<VoidBulkBatch>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage_finance, &event).await?;
    laravel::abort_unless(batch.event_id == event.id, 404)?;

    let message = match bulk_batches::void_or_cancel(batch.id, event.id, form.reason).await {
        Ok(updated) if updated.status == BulkBatchStatus::Cancelled => format!(
            "Invoice batch {} cancelled — {} seat(s) returned to inventory.",
            updated.code, updated.quantity
        ),
        Ok(updated) => format!(
            "Sponsor batch {} voided — {} seat(s) returned to inventory and all issued passes revoked.",
            updated.code, updated.quantity
        ),
        Err(BulkBatchError::NotFound) => return Err(laravel::abort(404)),
        Err(BulkBatchError::InvalidState(msg)) => msg.to_owned(),
        Err(BulkBatchError::Unexpected(err)) => return Err(err),
        Err(err) => err.to_string(),
    };

    inertia::flash("toast", message)?;

    Ok(redirect!(dashboard::show, &event))
}
