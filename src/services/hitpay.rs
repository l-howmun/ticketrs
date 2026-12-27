use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client;
use serde::Deserialize;
use sha2::Sha256;

use crate::config::services::HitPay;
use crate::models::{Event, Order, TicketTier, User};
use crate::services::ticket_signer::constant_time_eq;
use crate::support::csv::format_minor_units;

type HmacSha256 = Hmac<Sha256>;

const ZERO_DECIMAL_CURRENCIES: &[&str] = &[
    "BIF", "CLP", "DJF", "GNF", "JPY", "KMF", "KRW", "MGA", "PYG", "RWF", "UGX", "VND", "VUV", "XAF", "XOF", "XPF",
];

#[derive(Clone, Debug)]
pub struct HitPayCredentials {
    pub api_key: String,
    pub webhook_salt: String,
    pub sandbox: bool,
}

#[derive(Debug)]
pub struct CreatedPaymentRequest {
    pub id: String,
    pub url: String,
}

#[derive(Debug, thiserror::Error)]
pub enum GatewayError {
    #[error("HitPay HTTP request failed: {0}")]
    Transport(#[from] client::Error),
    #[error("HitPay returned HTTP {status}: {body}")]
    Api { status: u16, body: String },
    #[error("HitPay returned an unexpected response payload")]
    InvalidResponse,
}

#[derive(Deserialize)]
struct CreatePaymentRequestResponse {
    id: String,
    url: String,
}

pub fn base_url(sandbox: bool) -> &'static str {
    if sandbox {
        "https://api.sandbox.hit-pay.com/v1"
    } else {
        "https://api.hit-pay.com/v1"
    }
}

pub async fn resolve_credentials(event: &Event, config: &HitPay) -> laravel::Result<Option<HitPayCredentials>> {
    if let Some(owner_id) = event.user_id
        && let Some(owner) = User::find(owner_id).await?
        && let (Some(api_key), Some(webhook_salt)) = (
            owner
                .hitpay_api_key
                .as_deref()
                .map(|v| v.trim())
                .filter(|v| !v.is_empty()),
            owner
                .hitpay_webhook_salt
                .as_deref()
                .map(|v| v.trim())
                .filter(|v| !v.is_empty()),
        )
    {
        return Ok(Some(HitPayCredentials {
            api_key: api_key.to_owned(),
            webhook_salt: webhook_salt.to_owned(),
            sandbox: owner.hitpay_sandbox,
        }));
    }

    if let (Some(api_key), Some(webhook_salt)) = (config.api_key(), config.webhook_salt()) {
        return Ok(Some(HitPayCredentials {
            api_key: api_key.to_owned(),
            webhook_salt: webhook_salt.to_owned(),
            sandbox: config.sandbox,
        }));
    }

    Ok(None)
}

pub async fn create_payment_request(
    creds: &HitPayCredentials,
    event: &Event,
    tier: &TicketTier,
    order: &Order,
    signed_order_url: &str,
) -> Result<CreatedPaymentRequest, GatewayError> {
    let endpoint = format!("{}/payment-requests", base_url(creds.sandbox));
    let currency = event.currency.trim().to_ascii_uppercase();
    let amount = format_minor_units(order.total_sen, &currency);
    let purpose: String = format!("{} - {} x{}", event.title, tier.name, order.quantity)
        .chars()
        .take(200)
        .collect();

    let response = client::post(&endpoint)
        .header("X-BUSINESS-API-KEY", &creds.api_key)
        .header("X-Requested-With", "XMLHttpRequest")
        .accept_json()
        .form([
            ("amount", amount.as_str()),
            ("currency", currency.as_str()),
            ("email", order.buyer_email.as_str()),
            ("name", order.buyer_name.as_str()),
            ("purpose", purpose.as_str()),
            ("reference_number", order.reference.as_str()),
            ("redirect_url", signed_order_url),
            ("allow_repeated_payments", "false"),
        ])
        .await?;

    if !response.successful() {
        return Err(GatewayError::Api {
            status: response.status().as_u16(),
            body: response.text().chars().take(500).collect(),
        });
    }

    let created: CreatePaymentRequestResponse = response.json().map_err(|_| GatewayError::InvalidResponse)?;
    let id = created.id.trim().to_owned();
    let url = created.url.trim().to_owned();
    if id.is_empty() || !url.starts_with("https://") {
        return Err(GatewayError::InvalidResponse);
    }

    Ok(CreatedPaymentRequest { id, url })
}

pub fn sign_webhook_payload(webhook_salt: &str, raw_body: &[u8]) -> Option<String> {
    let key = webhook_salt.trim();
    if key.is_empty() {
        return None;
    }

    let mut mac = HmacSha256::new_from_slice(key.as_bytes()).ok()?;
    mac.update(raw_body);
    Some(hex::encode(mac.finalize().into_bytes()))
}

pub fn verify_webhook_signature(webhook_salt: &str, raw_body: &[u8], provided_hex: &str) -> bool {
    let Ok(provided) = hex::decode(provided_hex.trim()) else {
        return false;
    };
    if provided.len() != 32 {
        return false;
    }

    let Some(expected_hex) = sign_webhook_payload(webhook_salt, raw_body) else {
        return false;
    };
    let Ok(expected) = hex::decode(expected_hex) else {
        return false;
    };

    constant_time_eq(&expected, &provided)
}

/// Parses a non-negative decimal amount string (e.g. `"599.50"`, `"599.5"`, `"599"`)
/// into exact integer minor units without floating-point rounding.
pub fn parse_decimal_to_minor_units(raw: &str, currency: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.starts_with('+') {
        return None;
    }

    let upper = currency.trim().to_ascii_uppercase();
    let is_zero_decimal = ZERO_DECIMAL_CURRENCIES.contains(&upper.as_str());

    let (whole_part, frac_part) = match trimmed.split_once('.') {
        Some((w, f)) => {
            if f.contains('.') || f.is_empty() {
                return None;
            }
            (w, f)
        }
        None => (trimmed, ""),
    };

    if whole_part.is_empty() || !whole_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if !frac_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    let whole = whole_part.parse::<i64>().ok()?;

    if is_zero_decimal {
        if !frac_part.bytes().all(|b| b == b'0') {
            return None;
        }
        return Some(whole);
    }

    let minor = match frac_part.len() {
        0 => 0_i64,
        1 => frac_part.parse::<i64>().ok()?.checked_mul(10)?,
        2 => frac_part.parse::<i64>().ok()?,
        _ => return None,
    };

    whole.checked_mul(100)?.checked_add(minor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_decimal_and_zero_decimal_amounts_exactly() {
        assert_eq!(parse_decimal_to_minor_units("599.00", "MYR"), Some(59900));
        assert_eq!(parse_decimal_to_minor_units("599.5", "SGD"), Some(59950));
        assert_eq!(parse_decimal_to_minor_units("42", "USD"), Some(4200));
        assert_eq!(parse_decimal_to_minor_units("0.05", "MYR"), Some(5));
        assert_eq!(parse_decimal_to_minor_units("1500", "JPY"), Some(1500));
        assert_eq!(parse_decimal_to_minor_units("1500.00", "JPY"), Some(1500));

        assert_eq!(parse_decimal_to_minor_units("-10.00", "MYR"), None);
        assert_eq!(parse_decimal_to_minor_units("10.123", "MYR"), None);
        assert_eq!(parse_decimal_to_minor_units("10.", "MYR"), None);
        assert_eq!(parse_decimal_to_minor_units(".50", "MYR"), None);
        assert_eq!(parse_decimal_to_minor_units("1500.50", "JPY"), None);
        assert_eq!(parse_decimal_to_minor_units("abc", "SGD"), None);
    }

    #[test]
    fn verifies_hmac_sha256_raw_body_signatures() {
        let body = br#"{"id":"pr_123","status":"completed"}"#;
        let salt = "wh_salt_example_secret";
        let sig = sign_webhook_payload(salt, body).expect("signature generated");
        assert!(verify_webhook_signature(salt, body, &sig));
        assert!(!verify_webhook_signature(
            salt,
            br#"{"id":"pr_123","status":"pending"}"#,
            &sig
        ));
        assert!(!verify_webhook_signature("other_salt", body, &sig));
        assert!(!verify_webhook_signature(salt, body, "not-hex"));
    }
}
