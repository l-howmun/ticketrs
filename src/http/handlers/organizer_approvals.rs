use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateOrganizerApprovalInput {
    pub approved: bool,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<UpdateOrganizerApprovalInput>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.is_admin, 403)?;

    let (form, request) = input.into_parts();
    let mut organizer: User = request.model("organizer").await?;

    if organizer.is_admin && !form.approved {
        invalid!(approved => "Cannot revoke organizer publishing approval for an admin account.");
    }

    let is_approved_organizer = form.approved;
    update!(organizer { is_approved_organizer }).await?;
    crate::support::custom_domains::forget_domain(organizer.organizer_custom_domain.as_deref()).await;

    let message = if is_approved_organizer {
        format!("Approved {} to publish events.", organizer.name)
    } else {
        format!("Paused publishing approval for {}.", organizer.name)
    };
    inertia::flash("toast", message)?;

    Ok(redirect!(dashboard::index))
}
