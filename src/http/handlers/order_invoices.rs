use laravel::auth::Auth;
use laravel::http::header;
use laravel::prelude::*;

use crate::models::{Event, EventPolicy, Order, OrderAddon, TicketTier, User};
use crate::services::invoice_pdf;

pub async fn show(auth: Auth<User>, order: Order, request: Request) -> laravel::Result<impl IntoResponse> {
    let event = Event::find_or_fail(order.event_id).await?;

    if !request.has_valid_signature() {
        match auth.user().await? {
            Some(user) => user.authorize(EventPolicy::manage, &event).await?,
            None => return Err(laravel::abort(403)),
        }
    }

    if !order.is_paid() {
        return Err(laravel::abort(404));
    }

    let tier = TicketTier::find_or_fail(order.ticket_tier_id).await?;
    let addons = OrderAddon::query()
        .filter(OrderAddon::order_id.eq(order.id))
        .order_by(OrderAddon::id.asc())
        .get()
        .await?;
    let owner = match event.user_id {
        Some(owner_id) => User::find(owner_id).await?,
        None => None,
    };

    let pdf_bytes = invoice_pdf::render_order_invoice(&order, &event, &tier, &addons, owner.as_ref());
    let filename = invoice_pdf::invoice_filename(&order, owner.as_ref());
    let disposition = format!("attachment; filename=\"{filename}\"");

    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_owned()),
            (header::CONTENT_DISPOSITION, disposition),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
            (header::CACHE_CONTROL, "private, no-store".to_owned()),
        ],
        pdf_bytes,
    ))
}
