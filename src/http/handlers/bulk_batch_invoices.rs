use laravel::auth::Auth;
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::ticketing::Ticketing;
use crate::models::{BulkBatch, Event, EventPolicy, Order, TicketTier, User};
use crate::support::{custom_domains, media};

pub async fn show(
    auth: Auth<User>,
    batch: BulkBatch,
    ticketing: Section<Ticketing>,
    request: Request,
) -> laravel::Result<Page> {
    let event = Event::find_or_fail(batch.event_id).await?;
    custom_domains::ensure_event_matches_request_host(&request, &event, &ticketing).await?;

    if !request.has_valid_signature() {
        match auth.user().await? {
            Some(user) => user.authorize(EventPolicy::manage, &event).await?,
            None => return Err(laravel::abort(403)),
        }
    }

    let tier = TicketTier::find_or_fail(batch.ticket_tier_id).await?;
    let order = Order::find_or_fail(batch.order_id).await?;
    let owner = match event.user_id {
        Some(owner_id) => User::find(owner_id).await?,
        None => None,
    };
    let brand_color = owner.as_ref().and_then(User::normalized_brand_color);
    let payment_instructions = event
        .payment_instructions
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| owner.as_ref().and_then(|o| o.payment_instructions.as_deref()))
        .map(str::to_owned);
    let payment_qr_url = media::public_url(event.payment_qr_path.as_deref()).or_else(|| {
        owner
            .as_ref()
            .and_then(|o| media::public_url(o.payment_qr_path.as_deref()))
    });
    let issuer_name = owner
        .as_ref()
        .and_then(|o| o.billing_entity_name.as_deref())
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or(&event.organizer_name);
    let issuer_tax_id = owner
        .as_ref()
        .and_then(|o| o.billing_tax_id.as_deref())
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let issuer_address = owner
        .as_ref()
        .and_then(|o| o.billing_address.as_deref())
        .map(str::trim)
        .filter(|v| !v.is_empty());

    Ok(inertia::render(
        "BulkBatches/Invoice",
        props! {
            batch => json!({
                "code": batch.code,
                "status": batch.status,
                "company_name": batch.company_name,
                "contact_name": batch.contact_name,
                "contact_email": batch.contact_email,
                "billing_tax_id": batch.billing_tax_id,
                "billing_address": batch.billing_address,
                "purchase_order_ref": batch.purchase_order_ref,
                "notes": batch.notes,
                "quantity": batch.quantity,
                "claimed_count": batch.claimed_count,
                "unit_price_sen": batch.unit_price_sen,
                "total_sen": batch.total_sen,
                "due_at": batch.due_at.map(|ts| ts.to_string()),
                "paid_at": batch.paid_at.map(|ts| ts.to_string()),
                "created_at": batch.created_at.to_string(),
            }),
            event,
            tier,
            orderReference => order.reference,
            paymentRef => order.payment_ref,
            paymentInstructions => payment_instructions,
            paymentQrUrl => payment_qr_url,
            issuer => json!({
                "name": issuer_name,
                "email": owner.as_ref().map(|u| u.email.as_str()),
                "taxId": issuer_tax_id,
                "address": issuer_address,
            }),
            brandColor => brand_color,
        },
    ))
}
