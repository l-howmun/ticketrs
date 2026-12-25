use laravel::config::Section;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::actions::check_ins::{self, UndoCheckInResult};
use crate::config::ticketing::Ticketing;
use crate::http::handlers::check_ins as check_in_handlers;
use crate::models::Event;

#[laravel::input]
#[validate(anyone)]
pub struct UndoCheckInInput {
    #[validate(required, max_length(512))]
    pub code: String,
    #[validate(max_length(255))]
    pub reason: Option<String>,
}

pub async fn store(
    event: Event,
    ticketing: Section<Ticketing>,
    input: ValidRequest<UndoCheckInInput>,
) -> laravel::Result<(StatusCode, Json<UndoCheckInResult>)> {
    let (form, request) = input.into_parts();
    let actor = check_in_handlers::authorize_scanner(&request, &ticketing)?;

    let result = check_ins::undo_check_in(&event, &form.code, actor, form.reason).await?;

    let status = match result {
        UndoCheckInResult::Undone { .. } => StatusCode::OK,
        UndoCheckInResult::NotCheckedIn { .. } => StatusCode::CONFLICT,
        UndoCheckInResult::OrderVoided { .. } => StatusCode::UNPROCESSABLE_ENTITY,
        UndoCheckInResult::NotFound { .. } => StatusCode::NOT_FOUND,
    };

    Ok((status, Json(result)))
}
