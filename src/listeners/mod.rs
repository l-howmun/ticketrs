use laravel::event::{Event as DispatchedEvent, listener};
use laravel::mail;

use crate::events::OrderPaid;
use crate::mail::OrderConfirmation;
use crate::models::{Event, Order, Ticket, TicketTier};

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
