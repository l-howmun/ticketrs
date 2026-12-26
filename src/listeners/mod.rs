use laravel::event::{Event as DispatchedEvent, listener};
use laravel::mail;
use serde_json::json;

use crate::actions::webhooks as webhook_actions;
use crate::events::{OrderPaid, OrderVoided, TicketCheckedIn, TicketTransferred};
use crate::mail::OrderConfirmation;
use crate::models::{Event, Order, Ticket, TicketTier, TicketTransfer, WebhookEventType};

#[listener]
pub async fn send_order_confirmation(event: DispatchedEvent<OrderPaid>) -> laravel::Result<()> {
    let Some(order) = Order::find(event.order_id).await? else {
        return Ok(());
    };

    if !order.is_paid() {
        return Ok(());
    }

    let event_record = Event::find_or_fail(order.event_id).await?;
    let tier = TicketTier::find_or_fail(order.ticket_tier_id).await?;
    let tickets = Ticket::query()
        .filter(Ticket::order_id.eq(order.id))
        .order_by(Ticket::id.asc())
        .get()
        .await?;

    let confirmation = OrderConfirmation::for_order(&order, &event_record, &tier, &tickets)?;

    mail::to((order.buyer_email.as_str(), order.buyer_name.as_str()))
        .send(confirmation)
        .await?;

    Ok(())
}

#[listener]
pub async fn dispatch_order_paid_webhooks(event: DispatchedEvent<OrderPaid>) -> laravel::Result<()> {
    let Some(order) = Order::find(event.order_id).await? else {
        return Ok(());
    };
    if !order.is_paid() {
        return Ok(());
    }
    let event_record = Event::find_or_fail(order.event_id).await?;
    let tier = TicketTier::find_or_fail(order.ticket_tier_id).await?;
    let ticket_codes: Vec<String> = Ticket::query()
        .filter(Ticket::order_id.eq(order.id))
        .order_by(Ticket::id.asc())
        .pluck(Ticket::code)
        .await?;

    webhook_actions::enqueue_event_webhooks(
        order.event_id,
        WebhookEventType::OrderPaid,
        json!({
            "event_slug": event_record.slug,
            "order_reference": order.reference,
            "buyer_name": order.buyer_name,
            "buyer_email": order.buyer_email,
            "tier_name": tier.name,
            "quantity": order.quantity,
            "currency": event_record.currency,
            "total_sen": order.total_sen,
            "discount_sen": order.discount_sen,
            "promo_code": order.promo_code,
            "is_comp": order.is_comp,
            "payment_provider": order.payment_provider,
            "paid_at": order.paid_at.map(|ts| ts.to_string()),
            "ticket_codes": ticket_codes,
        }),
    )
    .await?;

    Ok(())
}

#[listener]
pub async fn dispatch_order_voided_webhooks(event: DispatchedEvent<OrderVoided>) -> laravel::Result<()> {
    let Some(order) = Order::find(event.order_id).await? else {
        return Ok(());
    };
    let event_record = Event::find_or_fail(order.event_id).await?;

    webhook_actions::enqueue_event_webhooks(
        order.event_id,
        WebhookEventType::OrderVoided,
        json!({
            "event_slug": event_record.slug,
            "order_reference": order.reference,
            "buyer_name": order.buyer_name,
            "buyer_email": order.buyer_email,
            "quantity": order.quantity,
            "currency": event_record.currency,
            "total_sen": order.total_sen,
            "voided_at": order.voided_at.map(|ts| ts.to_string()),
            "void_reason": order.void_reason,
        }),
    )
    .await?;

    Ok(())
}

#[listener]
pub async fn dispatch_ticket_checked_in_webhooks(event: DispatchedEvent<TicketCheckedIn>) -> laravel::Result<()> {
    let Some(ticket) = Ticket::find(event.ticket_id).await? else {
        return Ok(());
    };
    let event_record = Event::find_or_fail(ticket.event_id).await?;
    let tier = TicketTier::find_or_fail(ticket.ticket_tier_id).await?;

    webhook_actions::enqueue_event_webhooks(
        ticket.event_id,
        WebhookEventType::TicketCheckedIn,
        json!({
            "event_slug": event_record.slug,
            "ticket_code": ticket.code,
            "attendee_name": ticket.attendee_name,
            "attendee_email": ticket.attendee_email,
            "tier_name": tier.name,
            "event_session_id": event.event_session_id,
            "session_name": event.session_name,
            "checked_in_at": event.checked_in_at.to_string(),
        }),
    )
    .await?;

    Ok(())
}

#[listener]
pub async fn dispatch_ticket_transferred_webhooks(event: DispatchedEvent<TicketTransferred>) -> laravel::Result<()> {
    let Some(transfer) = TicketTransfer::find(event.transfer_id).await? else {
        return Ok(());
    };
    let event_record = Event::find_or_fail(transfer.event_id).await?;

    webhook_actions::enqueue_event_webhooks(
        transfer.event_id,
        WebhookEventType::TicketTransferred,
        json!({
            "event_slug": event_record.slug,
            "previous_code": transfer.previous_code,
            "new_code": transfer.new_code,
            "from_name": transfer.from_name,
            "from_email": transfer.from_email,
            "to_name": transfer.to_name,
            "to_email": transfer.to_email,
            "actor_label": transfer.actor_label,
            "transferred_at": transfer.transferred_at.to_string(),
        }),
    )
    .await?;

    Ok(())
}
