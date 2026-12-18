use std::collections::HashSet;

use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest, invalid};

use crate::http::handlers::dashboard;
use crate::models::{Event, EventPolicy, EventQuestion, QuestionFieldType, User};

const MAX_QUESTIONS_PER_EVENT: u64 = 15;
const MAX_LABEL_CHARS: usize = 160;
const MIN_SELECT_OPTIONS: usize = 2;
const MAX_SELECT_OPTIONS: usize = 20;
const MAX_OPTION_CHARS: usize = 100;

#[laravel::input]
#[validate(authorize(EventPolicy::manage, route))]
pub struct QuestionInput {
    #[validate(required, max_length(160))]
    pub label: String,
    pub field_type: QuestionFieldType,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub is_required: bool,
    pub sort_order: Option<i32>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<QuestionInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let (label, options_json) = validate_question_fields(&form)?;
    let event_id = event.id;
    let field_type = form.field_type;
    let is_required = form.is_required;
    let requested_sort = form.sort_order;

    db::transaction(async |_tx| {
        let existing = EventQuestion::query()
            .filter(EventQuestion::event_id.eq(event_id))
            .get()
            .await?;

        if existing.len() as u64 >= MAX_QUESTIONS_PER_EVENT {
            invalid!(
                label => format!("An event can have at most {MAX_QUESTIONS_PER_EVENT} registration questions.")
            );
        }

        let sort_order = requested_sort.unwrap_or_else(|| {
            existing
                .iter()
                .map(|question| question.sort_order)
                .max()
                .map(|max| max + 1)
                .unwrap_or(0)
        });

        create!(EventQuestion {
            event_id,
            label: label.clone(),
            field_type,
            options_json: options_json.clone(),
            is_required,
            sort_order,
        })
        .await?;

        Ok(())
    })
    .await?;

    inertia::flash("toast", "Registration question added.")?;

    Ok(redirect!(dashboard::show, &event))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    event: Event,
    input: ValidRequest<QuestionInput>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let (form, request) = input.into_parts();
    let mut question: EventQuestion = request.model("question").await?;
    if question.event_id != event.id {
        return Err(laravel::abort(404));
    }

    let (label, options_json) = validate_question_fields(&form)?;
    let sort_order = form.sort_order.unwrap_or(question.sort_order);

    update!(question {
        label,
        field_type: form.field_type,
        options_json,
        is_required: form.is_required,
        sort_order,
    })
    .await?;

    inertia::flash("toast", "Registration question updated.")?;

    Ok(redirect!(dashboard::show, &event))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    event: Event,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let question: EventQuestion = request.model("question").await?;
    if question.event_id != event.id {
        return Err(laravel::abort(404));
    }

    question.delete().await?;

    inertia::flash(
        "toast",
        "Registration question removed. Existing order answers remain in exports.",
    )?;

    Ok(redirect!(dashboard::show, &event))
}

fn validate_question_fields(form: &QuestionInput) -> laravel::Result<(String, Option<String>)> {
    let mut errors = InvalidInput::new();

    let label = form.label.trim().to_owned();
    if label.is_empty() {
        errors.add("label", "Question label is required.");
    } else if label.chars().count() > MAX_LABEL_CHARS {
        errors.add(
            "label",
            format!("Question label must be {MAX_LABEL_CHARS} characters or fewer."),
        );
    }

    let options_json = match form.field_type {
        QuestionFieldType::Select => {
            let mut normalized = Vec::with_capacity(form.options.len());
            let mut seen = HashSet::new();

            for raw in &form.options {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    errors.add("options", "Select options cannot be empty.");
                    continue;
                }

                if trimmed.chars().count() > MAX_OPTION_CHARS {
                    errors.add(
                        "options",
                        format!("Each option must be {MAX_OPTION_CHARS} characters or fewer."),
                    );
                    continue;
                }

                let key = trimmed.to_lowercase();
                if !seen.insert(key) {
                    errors.add("options", format!("Duplicate option '{trimmed}' is not allowed."));
                    continue;
                }

                normalized.push(trimmed.to_owned());
            }

            if !(MIN_SELECT_OPTIONS..=MAX_SELECT_OPTIONS).contains(&normalized.len()) {
                errors.add(
                    "options",
                    format!(
                        "Select questions require between {MIN_SELECT_OPTIONS} and {MAX_SELECT_OPTIONS} unique options."
                    ),
                );
            }

            if errors.is_empty() {
                Some(serde_json::to_string(&normalized)?)
            } else {
                None
            }
        }
        QuestionFieldType::Text | QuestionFieldType::Checkbox => None,
    };

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok((label, options_json))
}
