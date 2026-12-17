use laravel::auth::Authenticated;
use laravel::http::header;
use laravel::prelude::*;

use crate::models::{Event, EventPolicy, Ticket, TicketTier, User};

pub async fn show(Authenticated(user): Authenticated<User>, event: Event) -> laravel::Result<impl IntoResponse> {
    user.authorize(EventPolicy::manage, &event).await?;

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .get()
        .await?;
    let tier_names: std::collections::HashMap<i64, String> = tiers.into_iter().map(|t| (t.id, t.name)).collect();

    let tickets = Ticket::query()
        .filter(Ticket::event_id.eq(event.id))
        .order_by(Ticket::id.asc())
        .get()
        .await?;

    let mut csv = String::from("code,attendee_name,attendee_email,tier,checked_in_at\n");

    for ticket in tickets {
        let tier = tier_names
            .get(&ticket.ticket_tier_id)
            .map(String::as_str)
            .unwrap_or("General");
        let checked_in = ticket.checked_in_at.map(|ts| ts.to_string()).unwrap_or_default();

        csv.push_str(&format!(
            "{},{},{},{},{}\n",
            escape_csv(&ticket.code),
            escape_csv(&ticket.attendee_name),
            escape_csv(&ticket.attendee_email),
            escape_csv(tier),
            escape_csv(&checked_in),
        ));
    }

    let disposition = format!("attachment; filename=\"{}-attendees.csv\"", event.slug);

    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_owned()),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        csv,
    ))
}

fn escape_csv(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}
