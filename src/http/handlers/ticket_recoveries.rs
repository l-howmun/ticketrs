use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::prelude::*;

use crate::mail::TicketRecovery;
use crate::models::{Order, OrderStatus};

pub const RECOVERY_TOAST: &str = "If we found paid tickets for that email, we've sent your pass links shortly.";

#[laravel::input]
#[validate(anyone)]
pub struct RecoverTickets {
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub email: String,
}

pub async fn create() -> Page {
    inertia::render("Orders/Recover", props! {})
}

pub async fn store(Valid(form): Valid<RecoverTickets>) -> laravel::Result<Redirect> {
    let email = form.email.trim().to_lowercase();

    let orders = Order::query()
        .with(Order::event)
        .filter(Order::buyer_email.eq(&email) & Order::status.eq(OrderStatus::Paid))
        .order_by(Order::paid_at.desc())
        .order_by(Order::id.desc())
        .limit(10)
        .get()
        .await?;

    if !orders.is_empty() {
        match TicketRecovery::for_orders(email.clone(), &orders) {
            Ok(recovery) => {
                if let Err(error) = mail::to(&email).send(recovery).await {
                    tracing::error!(%error, "Failed to send ticket recovery email");
                }
            }
            Err(error) => {
                tracing::error!(%error, "Failed to build ticket recovery email");
            }
        }
    }

    inertia::flash("toast", RECOVERY_TOAST)?;

    Ok(redirect!(create))
}
