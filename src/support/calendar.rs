use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{Event, Order, Ticket};

const DEFAULT_DURATION_HOURS: i64 = 2;

pub fn build_event_invite(event: &Event, order: &Order, pass_url: &str) -> String {
    let uid = format!("order-{}@ticketrs", sanitize_identifier(&order.reference));
    let description = format!(
        "Order Reference: {}\nAttendee: {}\nTickets: {}\nView your QR pass: {}",
        order.reference, order.buyer_name, order.quantity, pass_url
    );
    build_calendar_ics(event, &uid, &description, pass_url)
}

pub fn build_ticket_invite(event: &Event, ticket: &Ticket, pass_url: &str) -> String {
    let uid = format!("ticket-{}@ticketrs", sanitize_identifier(&ticket.code));
    let description = format!(
        "Ticket Code: {}\nAttendee: {}\nView your QR pass: {}",
        ticket.code, ticket.attendee_name, pass_url
    );
    build_calendar_ics(event, &uid, &description, pass_url)
}

fn build_calendar_ics(event: &Event, uid: &str, description_raw: &str, pass_url: &str) -> String {
    let dtstamp = format_utc(laravel::now().timestamp());
    let dtstart = format_utc(event.starts_at);
    let ends_at = event
        .ends_at
        .filter(|end| *end > event.starts_at)
        .unwrap_or_else(|| event.starts_at.plus(DEFAULT_DURATION_HOURS.hours()));
    let dtend = format_utc(ends_at);

    let summary = escape_text(&event.title);
    let location = escape_text(&format_location(&event.venue, &event.city));
    let description = escape_text(description_raw);

    let lines = [
        "BEGIN:VCALENDAR".to_owned(),
        "VERSION:2.0".to_owned(),
        "PRODID:-//TicketRS//Ticketing//EN".to_owned(),
        "CALSCALE:GREGORIAN".to_owned(),
        "METHOD:PUBLISH".to_owned(),
        "BEGIN:VEVENT".to_owned(),
        format!("UID:{uid}"),
        format!("DTSTAMP:{dtstamp}"),
        format!("DTSTART:{dtstart}"),
        format!("DTEND:{dtend}"),
        format!("SUMMARY:{summary}"),
        format!("LOCATION:{location}"),
        format!("DESCRIPTION:{description}"),
        format!("URL:{pass_url}"),
        "END:VEVENT".to_owned(),
        "END:VCALENDAR".to_owned(),
    ];

    let mut ics = lines.join("\r\n");
    ics.push_str("\r\n");
    ics
}

pub fn invite_filename(event: &Event, order: &Order) -> String {
    let slug = sanitize_identifier(&event.slug);
    let reference = sanitize_identifier(&order.reference);

    match (slug.is_empty(), reference.is_empty()) {
        (false, false) => format!("{slug}-{reference}.ics"),
        (false, true) => format!("{slug}.ics"),
        (true, false) => format!("ticket-{reference}.ics"),
        (true, true) => "ticket.ics".to_owned(),
    }
}

pub fn ticket_invite_filename(event: &Event, ticket: &Ticket) -> String {
    let slug = sanitize_identifier(&event.slug);
    let code = sanitize_identifier(&ticket.code);

    match (slug.is_empty(), code.is_empty()) {
        (false, false) => format!("{slug}-{code}.ics"),
        (false, true) => format!("{slug}.ics"),
        (true, false) => format!("ticket-{code}.ics"),
        (true, true) => "ticket.ics".to_owned(),
    }
}

pub fn format_location(venue: &str, city: &str) -> String {
    match (venue.trim(), city.trim()) {
        ("", "") => String::new(),
        (venue, "") => venue.to_owned(),
        ("", city) => city.to_owned(),
        (venue, city) => format!("{venue}, {city}"),
    }
}

pub fn format_event_schedule(event: &Event) -> String {
    let tz_name = if event.timezone.trim().is_empty() {
        "UTC"
    } else {
        event.timezone.trim()
    };

    let (start_local, display_tz) = match event.starts_at.in_tz(tz_name) {
        Ok(zoned) => (zoned, tz_name),
        Err(_) => (
            event.starts_at.in_tz("UTC").expect("UTC timezone is always valid"),
            "UTC",
        ),
    };

    let start_str = start_local.format("%a, %b %-d, %Y at %-I:%M %p");

    if let Some(ends_at) = event.ends_at.filter(|end| *end > event.starts_at)
        && let Ok(end_local) = ends_at.in_tz(display_tz)
    {
        if start_local.date() == end_local.date() {
            return format!("{} – {} ({display_tz})", start_str, end_local.format("%-I:%M %p"));
        }

        return format!(
            "{} – {} ({display_tz})",
            start_str,
            end_local.format("%a, %b %-d, %Y at %-I:%M %p")
        );
    }

    format!("{start_str} ({display_tz})")
}

pub fn format_timestamp_in_timezone(ts: Timestamp, timezone: &str) -> String {
    let tz_name = if timezone.trim().is_empty() {
        "UTC"
    } else {
        timezone.trim()
    };

    let (local, display_tz) = match ts.in_tz(tz_name) {
        Ok(zoned) => (zoned, tz_name),
        Err(_) => (ts.in_tz("UTC").expect("UTC timezone is always valid"), "UTC"),
    };

    format!("{} ({display_tz})", local.format("%Y-%m-%d %H:%M"))
}

pub fn is_zero_decimal_currency(currency: &str) -> bool {
    matches!(currency.trim().to_ascii_uppercase().as_str(), "JPY" | "KRW" | "VND")
}

pub fn format_money(amount_sen: i64, currency: &str) -> String {
    if amount_sen <= 0 {
        return "Free RSVP".to_owned();
    }

    let code = currency.trim().to_uppercase();
    let code = if code.is_empty() { "MYR" } else { code.as_str() };

    if is_zero_decimal_currency(code) {
        return format!("{code} {amount_sen}");
    }

    let major = amount_sen / 100;
    let minor = (amount_sen % 100).abs();

    format!("{code} {major}.{minor:02}")
}

fn format_utc(ts: Timestamp) -> String {
    ts.format("%Y%m%dT%H%M%SZ")
}

fn escape_text(value: &str) -> String {
    let normalized = value.replace("\r\n", "\n").replace('\r', "\n");
    let mut escaped = String::with_capacity(normalized.len());

    for ch in normalized.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            ';' => escaped.push_str("\\;"),
            ',' => escaped.push_str("\\,"),
            '\n' => escaped.push_str("\\n"),
            c if c.is_control() => {}
            c => escaped.push(c),
        }
    }

    escaped
}

fn sanitize_identifier(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}
