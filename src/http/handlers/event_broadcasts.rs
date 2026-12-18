use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{InvalidInput, invalid};

use crate::http::handlers::dashboard;
use crate::jobs::SendEventBroadcastJob;
use crate::models::{Event, EventBroadcast, EventPolicy, User};

const MAX_SUBJECT_CHARS: usize = 160;
const MAX_BODY_CHARS: usize = 4000;

#[laravel::input]
#[validate(authorize(EventPolicy::manage, route))]
pub struct StoreEventBroadcast {
    #[validate(required, max_length(160))]
    pub subject: String,
    #[validate(required, max_length(4000))]
    pub body: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Valid(form): Valid<StoreEventBroadcast>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let mut errors = InvalidInput::new();

    // Strip CR/LF so subjects cannot inject mail headers.
    let subject: String = form
        .subject
        .chars()
        .map(|ch| if ch == '\r' || ch == '\n' { ' ' } else { ch })
        .collect::<String>()
        .trim()
        .to_owned();
    if subject.is_empty() {
        errors.add("subject", "Subject is required.");
    } else if subject.chars().count() > MAX_SUBJECT_CHARS {
        errors.add(
            "subject",
            format!("Subject must be {MAX_SUBJECT_CHARS} characters or fewer."),
        );
    }

    let body = form.body.trim().to_owned();
    if body.is_empty() {
        errors.add("body", "Message body is required.");
    } else if body.chars().count() > MAX_BODY_CHARS {
        errors.add(
            "body",
            format!("Message body must be {MAX_BODY_CHARS} characters or fewer."),
        );
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    let recipients = EventBroadcast::recipient_emails(event.id).await?;
    if recipients.is_empty() {
        invalid!(body => "There are no paid attendees to message for this event yet.");
    }

    let recipient_count = recipients.len() as i32;

    let broadcast = create!(EventBroadcast {
        event_id: event.id,
        sender_user_id: Some(user.id),
        subject,
        body,
        recipient_count,
        sent_at: None::<Timestamp>,
    })
    .await?;

    SendEventBroadcastJob {
        broadcast_id: broadcast.id,
    }
    .dispatch()
    .await?;

    inertia::flash(
        "toast",
        format!("Attendee update queued for {recipient_count} paid recipient(s)."),
    )?;

    Ok(redirect!(dashboard::show, &event))
}
