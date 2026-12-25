use std::collections::{BTreeMap, HashMap};

use laravel::time::Timestamp;
use laravel::{db, mail};

use crate::jobs::SendEventRemindersJob;
use crate::mail::EventReminderMail;
use crate::models::{Event, Order, OrderStatus, Ticket};

pub const REMINDER_LEAD_WINDOW_SECS: i64 = 24 * 60 * 60;

pub async fn dispatch_due_reminders() -> laravel::Result<usize> {
    let now_ts = laravel::now().timestamp();
    let horizon_ts = Timestamp::from_second(now_ts.as_second() + REMINDER_LEAD_WINDOW_SECS)?;

    let events = Event::query()
        .filter(
            Event::published.eq(true)
                & Event::send_reminders.eq(true)
                & Event::starts_at.gt(now_ts)
                & Event::starts_at.le(horizon_ts),
        )
        .get()
        .await?;

    let mut dispatched = 0_usize;

    for event in events {
        let pending_count = db::query!(
            "SELECT COUNT(*)
             FROM tickets
             INNER JOIN orders ON orders.id = tickets.order_id
             WHERE tickets.event_id = {event.id}
               AND orders.status = 'paid'
               AND tickets.reminder_sent_at IS NULL"
        )
        .scalar::<i64>()
        .await?
        .unwrap_or(0);

        if pending_count > 0 {
            SendEventRemindersJob { event_id: event.id }.dispatch().await?;
            dispatched += 1;
        }
    }

    Ok(dispatched)
}

pub async fn send_event_reminders(event_id: i64) -> laravel::Result<usize> {
    let Some(event) = Event::find(event_id).await? else {
        return Ok(0);
    };

    let now_ts = laravel::now().timestamp();
    let horizon_ts = Timestamp::from_second(now_ts.as_second() + REMINDER_LEAD_WINDOW_SECS)?;

    if !event.published || !event.send_reminders || event.starts_at <= now_ts || event.starts_at > horizon_ts {
        return Ok(0);
    }

    let paid_orders: Vec<Order> = Order::query()
        .filter(Order::event_id.eq(event.id) & Order::status.eq(OrderStatus::Paid))
        .get()
        .await?;

    if paid_orders.is_empty() {
        return Ok(0);
    }

    let paid_orders_by_id: HashMap<i64, Order> = paid_orders.into_iter().map(|order| (order.id, order)).collect();
    let tickets = Ticket::query()
        .filter(Ticket::event_id.eq(event.id) & Ticket::reminder_sent_at.is_null())
        .order_by(Ticket::id.asc())
        .get()
        .await?;

    let mut grouped: BTreeMap<String, Vec<Ticket>> = BTreeMap::new();
    for ticket in tickets {
        if !paid_orders_by_id.contains_key(&ticket.order_id) {
            continue;
        }
        let email = ticket.attendee_email.trim().to_lowercase();
        if email.is_empty() {
            continue;
        }
        grouped.entry(email).or_default().push(ticket);
    }

    let mut sent = 0_usize;
    let mut last_error: Option<laravel::Error> = None;

    for (email, recipient_tickets) in grouped {
        let mut claimed = Vec::new();
        for ticket in recipient_tickets {
            let affected = db::query!(
                "UPDATE tickets
                 SET reminder_sent_at = {now_ts}, updated_at = {now_ts}
                 WHERE id = {ticket.id} AND reminder_sent_at IS NULL"
            )
            .update()
            .await?;

            if affected == 1 {
                claimed.push(ticket);
            }
        }

        if claimed.is_empty() {
            continue;
        }

        let primary_name = claimed[0].attendee_name.clone();
        let mailable = EventReminderMail::for_recipient(&event, &claimed, &paid_orders_by_id, &email)?;

        match mail::to((email.as_str(), primary_name.as_str())).send(mailable).await {
            Ok(_) => sent += 1,
            Err(error) => {
                for ticket in &claimed {
                    let _ = db::query!(
                        "UPDATE tickets SET reminder_sent_at = NULL, updated_at = {now_ts} WHERE id = {ticket.id}"
                    )
                    .update()
                    .await;
                }
                tracing::error!(
                    event_id = event.id,
                    email = email.as_str(),
                    %error,
                    "Failed to send 24h event reminder email"
                );
                last_error = Some(error);
            }
        }
    }

    if sent == 0
        && let Some(error) = last_error
    {
        return Err(error);
    }

    Ok(sent)
}
