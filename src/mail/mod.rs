pub mod smtp;

use laravel::mail::{Attachment, Mailable};
use laravel::url;
use serde::Serialize;

use crate::http::handlers::{order_calendars, order_invoices, orders, ticket_calendars, ticket_passes};
use crate::models::{BulkBatch, Event, EventBroadcast, Order, Ticket, TicketTier, TicketTransfer, WaitlistEntry};
use crate::support::calendar;

#[derive(Mailable)]
#[mail(
    subject = "Your tickets for {event_title} ({order_reference})",
    view = "mail.order-confirmation"
)]
pub struct OrderConfirmation {
    pub event_title: String,
    pub order_reference: String,
    pub buyer_name: String,
    pub event_date: String,
    pub venue_location: String,
    pub tier_name: String,
    pub quantity: i32,
    pub total_display: String,
    pub pass_url: String,
    pub calendar_url: String,
    pub invoice_url: String,
    pub ticket_codes: Vec<String>,
    #[mail(attach)]
    pub calendar_invite: Attachment,
}

impl OrderConfirmation {
    pub fn for_order(order: &Order, event: &Event, tier: &TicketTier, tickets: &[Ticket]) -> laravel::Result<Self> {
        let pass_url = url::signed_route(orders::show, order)?;
        let calendar_url = url::signed_route(order_calendars::show, order)?;
        let invoice_url = url::signed_route(order_invoices::show, order)?;
        let ics = calendar::build_event_invite(event, order, &pass_url);
        let filename = calendar::invite_filename(event, order);
        let calendar_invite = Attachment::from_bytes(ics, filename).content_type("text/calendar");

        Ok(Self {
            event_title: event.title.clone(),
            order_reference: order.reference.clone(),
            buyer_name: order.buyer_name.clone(),
            event_date: calendar::format_event_schedule(event),
            venue_location: calendar::format_location(&event.venue, &event.city),
            tier_name: tier.name.clone(),
            quantity: order.quantity,
            total_display: calendar::format_money(order.total_sen, &event.currency),
            pass_url,
            calendar_url,
            invoice_url,
            ticket_codes: tickets.iter().map(|t| t.code.clone()).collect(),
            calendar_invite,
        })
    }
}

#[derive(Mailable)]
#[mail(
    subject = "Your pass for {event_title} ({ticket_code})",
    view = "mail.ticket-transferred"
)]
pub struct TicketTransferredMail {
    pub event_title: String,
    pub ticket_code: String,
    pub attendee_name: String,
    pub from_name: String,
    pub tier_name: String,
    pub event_date: String,
    pub venue_location: String,
    pub pass_url: String,
    pub calendar_url: String,
    #[mail(attach)]
    pub calendar_invite: Attachment,
}

impl TicketTransferredMail {
    pub fn for_transfer(
        ticket: &Ticket,
        transfer: &TicketTransfer,
        event: &Event,
        tier: &TicketTier,
    ) -> laravel::Result<Self> {
        let pass_url = url::signed_route(ticket_passes::show, &ticket.code)?;
        let calendar_url = url::signed_route(ticket_calendars::show, &ticket.code)?;
        let ics = calendar::build_ticket_invite(event, ticket, &pass_url);
        let filename = calendar::ticket_invite_filename(event, ticket);
        let calendar_invite = Attachment::from_bytes(ics, filename).content_type("text/calendar");

        Ok(Self {
            event_title: event.title.clone(),
            ticket_code: ticket.code.clone(),
            attendee_name: ticket.attendee_name.clone(),
            from_name: transfer.from_name.clone(),
            tier_name: tier.name.clone(),
            event_date: calendar::format_event_schedule(event),
            venue_location: calendar::format_location(&event.venue, &event.city),
            pass_url,
            calendar_url,
            calendar_invite,
        })
    }
}

#[derive(Mailable)]
#[mail(
    subject = "Your pass for {event_title} ({ticket_code})",
    view = "mail.bulk-ticket-claimed"
)]
pub struct BulkTicketClaimedMail {
    pub event_title: String,
    pub ticket_code: String,
    pub attendee_name: String,
    pub company_name: String,
    pub tier_name: String,
    pub event_date: String,
    pub venue_location: String,
    pub pass_url: String,
    pub calendar_url: String,
    #[mail(attach)]
    pub calendar_invite: Attachment,
}

impl BulkTicketClaimedMail {
    pub fn for_claim(ticket: &Ticket, batch: &BulkBatch, event: &Event, tier: &TicketTier) -> laravel::Result<Self> {
        let pass_url = url::signed_route(ticket_passes::show, &ticket.code)?;
        let calendar_url = url::signed_route(ticket_calendars::show, &ticket.code)?;
        let ics = calendar::build_ticket_invite(event, ticket, &pass_url);
        let filename = calendar::ticket_invite_filename(event, ticket);
        let calendar_invite = Attachment::from_bytes(ics, filename).content_type("text/calendar");

        Ok(Self {
            event_title: event.title.clone(),
            ticket_code: ticket.code.clone(),
            attendee_name: ticket.attendee_name.clone(),
            company_name: batch.company_name.clone(),
            tier_name: tier.name.clone(),
            event_date: calendar::format_event_schedule(event),
            venue_location: calendar::format_location(&event.venue, &event.city),
            pass_url,
            calendar_url,
            calendar_invite,
        })
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct RecoveredOrderItem {
    pub order_reference: String,
    pub event_title: String,
    pub venue_location: String,
    pub event_date: String,
    pub quantity: i32,
    pub total_display: String,
    pub pass_url: String,
}

#[derive(Mailable)]
#[mail(subject = "Your {app_name} passes", view = "mail.ticket-recovery")]
pub struct TicketRecovery {
    pub app_name: String,
    pub email: String,
    pub orders: Vec<RecoveredOrderItem>,
}

impl TicketRecovery {
    pub fn for_orders(email: String, orders: &[Order]) -> laravel::Result<Self> {
        Self::for_orders_and_tickets(email, orders, &[])
    }

    pub fn for_orders_and_tickets(email: String, orders: &[Order], tickets: &[Ticket]) -> laravel::Result<Self> {
        let mut items = Vec::with_capacity(orders.len() + tickets.len());

        for order in orders {
            let event = &order.event;
            let pass_url = url::signed_route(orders::show, order)?;

            items.push(RecoveredOrderItem {
                order_reference: order.reference.clone(),
                event_title: event.title.clone(),
                venue_location: calendar::format_location(&event.venue, &event.city),
                event_date: calendar::format_event_schedule(event),
                quantity: order.quantity,
                total_display: calendar::format_money(order.total_sen, &event.currency),
                pass_url,
            });
        }

        for ticket in tickets {
            let event = &ticket.event;
            let pass_url = url::signed_route(ticket_passes::show, &ticket.code)?;

            items.push(RecoveredOrderItem {
                order_reference: ticket.code.clone(),
                event_title: event.title.clone(),
                venue_location: calendar::format_location(&event.venue, &event.city),
                event_date: calendar::format_event_schedule(event),
                quantity: 1,
                total_display: "Transferred Pass".to_owned(),
                pass_url,
            });
        }

        let app_name = laravel::config().app.name.clone();
        Ok(Self {
            app_name,
            email,
            orders: items,
        })
    }
}

#[derive(Mailable)]
#[mail(
    subject = "Tickets are available again for {event_title}",
    view = "mail.waitlist-available"
)]
pub struct WaitlistAvailableMail {
    pub event_title: String,
    pub recipient_name: String,
    pub event_date: String,
    pub venue_location: String,
    pub event_url: String,
}

impl WaitlistAvailableMail {
    pub fn for_entry(entry: &WaitlistEntry, event: &Event) -> laravel::Result<Self> {
        Ok(Self {
            event_title: event.title.clone(),
            recipient_name: entry.name.clone(),
            event_date: calendar::format_event_schedule(event),
            venue_location: calendar::format_location(&event.venue, &event.city),
            event_url: url::to(&format!("/events/{}", event.slug)),
        })
    }
}

#[derive(Mailable)]
#[mail(subject = "{subject}", view = "mail.event-broadcast")]
pub struct EventBroadcastMail {
    pub event_title: String,
    pub subject: String,
    pub body_lines: Vec<String>,
    pub organizer_name: String,
    pub event_date: String,
    pub venue_location: String,
    pub event_url: String,
}

impl EventBroadcastMail {
    pub fn for_broadcast(broadcast: &EventBroadcast, event: &Event) -> laravel::Result<Self> {
        let subject = broadcast
            .subject
            .chars()
            .map(|ch| if ch == '\r' || ch == '\n' { ' ' } else { ch })
            .collect::<String>()
            .trim()
            .to_owned();
        let body_lines: Vec<String> = broadcast
            .body
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .split('\n')
            .map(ToOwned::to_owned)
            .collect();

        Ok(Self {
            event_title: event.title.clone(),
            subject,
            body_lines,
            organizer_name: event.organizer_name.clone(),
            event_date: calendar::format_event_schedule(event),
            venue_location: calendar::format_location(&event.venue, &event.city),
            event_url: url::to(&format!("/events/{}", event.slug)),
        })
    }
}

#[derive(Mailable)]
#[mail(subject = "Reminder: {event_title} starts soon", view = "mail.event-reminder")]
pub struct EventReminderMail {
    pub event_title: String,
    pub attendee_name: String,
    pub event_date: String,
    pub venue_location: String,
    pub ticket_count: usize,
    pub ticket_codes_summary: String,
    pub pass_url: String,
    pub calendar_url: String,
    #[mail(attach)]
    pub calendar_invite: Attachment,
}

impl EventReminderMail {
    pub fn for_recipient(
        event: &Event,
        tickets: &[Ticket],
        paid_orders_by_id: &std::collections::HashMap<i64, Order>,
        recipient_email: &str,
    ) -> laravel::Result<Self> {
        let first = tickets.first().expect("reminder recipient has at least one ticket");
        let single_order_id = first.order_id;
        let same_order = tickets.iter().all(|ticket| ticket.order_id == single_order_id);
        let buyer_order = if same_order {
            paid_orders_by_id
                .get(&single_order_id)
                .filter(|order| order.buyer_email.trim().eq_ignore_ascii_case(recipient_email))
        } else {
            None
        };

        let (pass_url, calendar_url, ics, filename) = if let Some(order) = buyer_order {
            let pass_url = url::signed_route(orders::show, order)?;
            let calendar_url = url::signed_route(order_calendars::show, order)?;
            let ics = calendar::build_event_invite(event, order, &pass_url);
            let filename = calendar::invite_filename(event, order);
            (pass_url, calendar_url, ics, filename)
        } else {
            let pass_url = url::signed_route(ticket_passes::show, &first.code)?;
            let calendar_url = url::signed_route(ticket_calendars::show, &first.code)?;
            let ics = calendar::build_ticket_invite(event, first, &pass_url);
            let filename = calendar::ticket_invite_filename(event, first);
            (pass_url, calendar_url, ics, filename)
        };

        let ticket_codes_summary = tickets
            .iter()
            .map(|ticket| ticket.code.as_str())
            .collect::<Vec<_>>()
            .join(", ");

        Ok(Self {
            event_title: event.title.clone(),
            attendee_name: first.attendee_name.clone(),
            event_date: calendar::format_event_schedule(event),
            venue_location: calendar::format_location(&event.venue, &event.city),
            ticket_count: tickets.len(),
            ticket_codes_summary,
            pass_url,
            calendar_url,
            calendar_invite: Attachment::from_bytes(ics, filename).content_type("text/calendar"),
        })
    }
}
