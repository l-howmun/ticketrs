use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::workflow;

use crate::actions::orders::{self, Confirmation};
use crate::http::handlers::dashboard;
use crate::models::{Event, EventPolicy, Order, User};
use crate::workflows::{PaymentSignal, payment_token};

pub async fn store(Authenticated(user): Authenticated<User>, order: Order) -> laravel::Result<Redirect> {
    let event = Event::find_or_fail(order.event_id).await?;
    user.authorize(EventPolicy::manage_finance, &event).await?;

    if order.is_bulk_invoice {
        inertia::flash(
            "toast",
            "Bulk sponsor invoices must be marked paid from the Sponsor & Bulk Tickets panel.",
        )?;
        return Ok(redirect!(dashboard::show, &event));
    }

    let provider_ref = format!("MANUAL-{}", laravel::str::ulid().to_string().to_uppercase());
    let confirmation = orders::confirm_paid(order.id, "manual_qr".to_owned(), provider_ref.clone()).await?;

    let message = match confirmation {
        Confirmation::Issued => {
            let _ = workflow::resume(
                payment_token(order.id),
                PaymentSignal::Paid {
                    provider: "manual_qr".to_owned(),
                    provider_ref,
                },
            )
            .await;

            format!("Approved order {} — signed QR tickets issued!", order.reference)
        }
        Confirmation::AlreadyPaid => format!("Order {} was already paid.", order.reference),
        Confirmation::Voided => format!("Order {} has been voided and cannot be approved.", order.reference),
        Confirmation::SoldOut => format!(
            "Order {}'s hold lapsed and the tier has sold out since — refund the buyer instead.",
            order.reference
        ),
    };

    inertia::flash("toast", message)?;

    Ok(redirect!(dashboard::show, &event))
}
