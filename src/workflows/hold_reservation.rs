use laravel::queue::Queueable;
use laravel::time::ToSpan;
use laravel::workflow::{Run, Token, workflow};
use serde::{Deserialize, Serialize};

use crate::actions::orders;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PaymentSignal {
    Paid { provider: String, provider_ref: String },
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldOutcome {
    Paid,
    Cancelled,
    Expired,
}

pub fn payment_token(order_id: i64) -> Token<PaymentSignal> {
    Token::new(format!("orders.{order_id}.payment"))
}

#[derive(Queueable)]
pub struct HoldReservation {
    pub order_id: i64,
    pub hold_seconds: i64,
}

#[workflow(name = "ticketrs.hold_reservation")]
impl HoldReservation {
    async fn handle(self, run: &Run) -> laravel::Result<HoldOutcome> {
        let signal = run
            .wait_for(payment_token(self.order_id))
            .timeout(self.hold_seconds.seconds())
            .await?;

        match signal {
            Some(PaymentSignal::Paid { provider, provider_ref }) => {
                run.step(
                    "confirm order and issue tickets",
                    orders::confirm_paid(self.order_id, provider, provider_ref),
                )
                .await?;

                Ok(HoldOutcome::Paid)
            }
            Some(PaymentSignal::Cancelled) => {
                run.step("release cancelled hold", orders::cancel_and_release(self.order_id))
                    .await?;

                Ok(HoldOutcome::Cancelled)
            }
            None => {
                run.step("release expired hold", orders::expire_and_release(self.order_id))
                    .await?;

                Ok(HoldOutcome::Expired)
            }
        }
    }
}
