use laravel::inertia;
use laravel::lang;
use laravel::prelude::*;
use laravel::url;
use laravel::workflow;

use crate::actions::orders;
use crate::http::handlers::orders as order_handlers;
use crate::models::Order;
use crate::workflows::{PaymentSignal, payment_token};

pub async fn store(order: Order) -> laravel::Result<Redirect> {
    laravel::abort_unless(!order.is_bulk_invoice, 404)?;
    let released = orders::cancel_and_release(order.id).await?;
    let _ = workflow::resume(payment_token(order.id), PaymentSignal::Cancelled).await;

    if released {
        inertia::flash(
            "toast",
            lang::get!("Reservation cancelled and tickets returned to the pool."),
        )?;
    }

    Ok(Redirect::to(url::signed_route(order_handlers::show, &order)?))
}
