use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client;
use serde::Deserialize;
use sha2::Sha256;

use crate::config::services::Stripe;
use crate::models::{Event, Order, TicketTier, User};
use crate::services::ticket_signer::constant_time_eq;

pub const CHECKOUT_SESSIONS_URL: &str = "https://api.stripe.com/v1/checkout/sessions";
pub const SIGNATURE_TOLERANCE_SECONDS: u64 = 300;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug)]
pub struct CheckoutSession {
    pub id: String,
    pub url: String,
}

#[derive(Debug, thiserror::Error)]
pub enum CheckoutError {
    #[error("Stripe HTTP request failed: {0}")]
    Transport(#[from] client::Error),
    #[error("Stripe returned HTTP {status}: {body}")]
    Api { status: u16, body: String },
    #[error("Stripe checkout session response did not include a valid redirect URL")]
    InvalidResponse,
}

#[derive(Deserialize)]
struct StripeCheckoutResponse {
    id: String,
    url: Option<String>,
}

#[derive(Debug)]
pub struct StripeSignature {
    pub timestamp: i64,
    pub signatures: Vec<Vec<u8>>,
}

impl StripeSignature {
    pub fn parse(header: &str) -> Option<Self> {
        let mut timestamp: Option<i64> = None;
        let mut signatures = Vec::new();

        for part in header.split(',') {
            let Some((key, value)) = part.trim().split_once('=') else {
                continue;
            };

            let key = key.trim();
            let value = value.trim();

            match key {
                "t" => {
                    let parsed = value.parse::<i64>().ok()?;
                    if let Some(existing) = timestamp
                        && existing != parsed
                    {
                        return None;
                    }
                    timestamp = Some(parsed);
                }
                "v1" => {
                    if let Ok(decoded) = hex::decode(value)
                        && decoded.len() == 32
                    {
                        signatures.push(decoded);
                    }
                }
                _ => {}
            }
        }

        let timestamp = timestamp?;
        if signatures.is_empty() {
            return None;
        }

        Some(Self { timestamp, signatures })
    }

    pub fn is_within_tolerance(&self, now_seconds: i64) -> bool {
        now_seconds.abs_diff(self.timestamp) <= SIGNATURE_TOLERANCE_SECONDS
    }

    pub fn verify(&self, secret: &str, raw_body: &[u8]) -> bool {
        let secret = secret.trim();
        if secret.is_empty() {
            return false;
        }

        let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
            return false;
        };

        mac.update(self.timestamp.to_string().as_bytes());
        mac.update(b".");
        mac.update(raw_body);
        let expected = mac.finalize().into_bytes();

        let mut matched = false;
        for candidate in &self.signatures {
            if constant_time_eq(&expected, candidate) {
                matched = true;
            }
        }

        matched
    }
}

pub fn is_valid_secret_key(key: &str) -> bool {
    let trimmed = key.trim();
    trimmed.len() >= 12
        && (trimmed.starts_with("sk_test_") || trimmed.starts_with("sk_live_") || trimmed.starts_with("rk_"))
}

pub fn is_valid_webhook_secret(secret: &str) -> bool {
    let trimmed = secret.trim();
    trimmed.len() >= 16 && trimmed.starts_with("whsec_")
}

pub async fn resolve_secret_key(event: &Event, config: &Stripe) -> laravel::Result<Option<String>> {
    if let Some(owner_id) = event.user_id
        && let Some(owner) = User::find(owner_id).await?
        && let Some(secret) = owner
            .stripe_secret_key
            .as_deref()
            .map(|v| v.trim())
            .filter(|v| !v.is_empty())
    {
        return Ok(Some(secret.to_owned()));
    }

    Ok(config.secret_key().map(str::to_owned))
}

pub async fn resolve_webhook_secret(event: &Event, config: &Stripe) -> laravel::Result<Option<String>> {
    if let Some(owner_id) = event.user_id
        && let Some(owner) = User::find(owner_id).await?
        && let Some(secret) = owner
            .stripe_webhook_secret
            .as_deref()
            .map(|v| v.trim())
            .filter(|v| !v.is_empty())
    {
        return Ok(Some(secret.to_owned()));
    }

    Ok(config.webhook_secret().map(str::to_owned))
}

pub async fn create_checkout_session(
    secret_key: &str,
    event: &Event,
    tier: &TicketTier,
    order: &Order,
    signed_order_url: &str,
) -> Result<CheckoutSession, CheckoutError> {
    let currency = event.currency.to_lowercase();
    let (unit_amount, quantity, product_name) =
        if order.discount_sen > 0 || order.addons_total_sen > 0 || order.tax_sen > 0 {
            let mut suffix = Vec::new();
            if order.addons_total_sen > 0 {
                suffix.push("+ Add-ons".to_owned());
            }
            if order.discount_sen > 0 {
                let promo_label = order.promo_code.as_deref().unwrap_or("DISCOUNT");
                suffix.push(format!("Promo: {promo_label}"));
            }
            if order.tax_sen > 0 && !event.tax_inclusive {
                suffix.push(format!("+ {}", event.effective_tax_label()));
            }
            (
                order.total_sen.to_string(),
                "1".to_owned(),
                if suffix.is_empty() {
                    format!("{} — {} × {}", event.title, tier.name, order.quantity)
                } else {
                    format!(
                        "{} — {} × {} ({})",
                        event.title,
                        tier.name,
                        order.quantity,
                        suffix.join(", ")
                    )
                },
            )
        } else {
            (
                order.unit_price_sen.to_string(),
                order.quantity.to_string(),
                format!("{} — {}", event.title, tier.name),
            )
        };
    let idempotency_key = format!("ticketrs-checkout-{}", order.reference);
    let now_secs = laravel::now().timestamp().as_second();
    let hold_remaining = (order.hold_expires_at.as_second() - now_secs).max(0);
    // Stripe requires expires_at between 30 minutes and 24 hours from receipt; pad bounds for clock skew/RTT.
    let expires_at = (now_secs + hold_remaining.clamp(1860, 86340)).to_string();

    let response = client::post(CHECKOUT_SESSIONS_URL)
        .token(secret_key)
        .header("idempotency-key", &idempotency_key)
        .accept_json()
        .form([
            ("mode", "payment"),
            ("client_reference_id", order.reference.as_str()),
            ("metadata[order_reference]", order.reference.as_str()),
            ("customer_email", order.buyer_email.as_str()),
            ("expires_at", expires_at.as_str()),
            ("line_items[0][price_data][currency]", currency.as_str()),
            ("line_items[0][price_data][unit_amount]", unit_amount.as_str()),
            ("line_items[0][price_data][product_data][name]", product_name.as_str()),
            ("line_items[0][quantity]", quantity.as_str()),
            ("success_url", signed_order_url),
            ("cancel_url", signed_order_url),
        ])
        .await?;

    if !response.successful() {
        return Err(CheckoutError::Api {
            status: response.status().as_u16(),
            body: response.text().chars().take(500).collect(),
        });
    }

    let session: StripeCheckoutResponse = response.json()?;
    let Some(url) = session.url.filter(|u| u.starts_with("https://")) else {
        return Err(CheckoutError::InvalidResponse);
    };

    Ok(CheckoutSession { id: session.id, url })
}
