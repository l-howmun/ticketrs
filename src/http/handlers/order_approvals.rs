use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::workflow;

use crate::actions::orders;
use crate::http::handlers::dashboard;
use crate::models::{Event, EventPolicy, Order, User};
use crate::workflows::{PaymentSignal, payment_token};

pub async fn store(Authenticated(user): Authenticated<User>, order: Order) -> laravel::Result<Redirect> {
    let event = Event::find_or_fail(order.event_id).await?;
    user.authorize(EventPolicy::manage, &event).await?;

    let provider_ref = format!("MANUAL-{}", laravel::str::ulid().to_string().to_uppercase());
    let minted = orders::confirm_paid(order.id, "manual_qr".to_owned(), provider_ref.clone()).await?;

    let _ = workflow::resume(
        payment_token(order.id),
        PaymentSignal::Paid {
            provider: "manual_qr".to_owned(),
            provider_ref,
        },
    )
    .await;

    if minted {
        inertia::flash(
            "toast",
            format!("Approved order {} — signed QR tickets issued!", order.reference),
        )?;
    } else {
        inertia::flash("toast", format!("Order {} was already finalized.", order.reference))?;
    }

    Ok(redirect!(dashboard::show, &event))
}
