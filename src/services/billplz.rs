use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client::{self, reqwest};
use serde::Deserialize;
use sha2::Sha256;

use crate::config::services::Billplz;
use crate::models::{Event, Order, TicketTier, User};
use crate::services::ticket_signer::constant_time_eq;

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone, Debug)]
pub struct BillplzCredentials {
    pub api_key: String,
    pub collection_id: String,
    pub x_signature_key: String,
    pub sandbox: bool,
}

#[derive(Debug)]
pub struct CreatedBill {
    pub id: String,
    pub url: String,
}

#[derive(Debug, thiserror::Error)]
pub enum GatewayError {
    #[error("Billplz only supports MYR events.")]
    UnsupportedCurrency,
    #[error("Billplz HTTP request failed: {0}")]
    Transport(#[from] client::Error),
    #[error("Billplz returned HTTP {status}: {body}")]
    Api { status: u16, body: String },
    #[error("Billplz returned an unexpected response payload")]
    InvalidResponse,
}

#[derive(Deserialize)]
struct CreateBillResponse {
    id: String,
    url: String,
}

pub fn base_url(sandbox: bool) -> &'static str {
    if sandbox {
        "https://www.billplz-sandbox.com/api/v3"
    } else {
        "https://www.billplz.com/api/v3"
    }
}

pub async fn resolve_credentials(event: &Event, config: &Billplz) -> laravel::Result<Option<BillplzCredentials>> {
    if let Some(owner_id) = event.user_id
        && let Some(owner) = User::find(owner_id).await?
        && let (Some(api_key), Some(collection_id), Some(x_sig)) = (
            owner
                .billplz_api_key
                .as_deref()
                .map(|v| v.trim())
                .filter(|v| !v.is_empty()),
            owner
                .billplz_collection_id
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty()),
            owner
                .billplz_x_signature_key
                .as_deref()
                .map(|v| v.trim())
                .filter(|v| !v.is_empty()),
        )
    {
        return Ok(Some(BillplzCredentials {
            api_key: api_key.to_owned(),
            collection_id: collection_id.to_owned(),
            x_signature_key: x_sig.to_owned(),
            sandbox: owner.billplz_sandbox,
        }));
    }

    if let (Some(api_key), Some(collection_id), Some(x_sig)) =
        (config.api_key(), config.collection_id(), config.x_signature_key())
    {
        return Ok(Some(BillplzCredentials {
            api_key: api_key.to_owned(),
            collection_id: collection_id.to_owned(),
            x_signature_key: x_sig.to_owned(),
            sandbox: config.sandbox,
        }));
    }

    Ok(None)
}

pub async fn create_bill(
    creds: &BillplzCredentials,
    event: &Event,
    tier: &TicketTier,
    order: &Order,
    signed_order_url: &str,
    callback_url: &str,
) -> Result<CreatedBill, GatewayError> {
    if !event.currency.eq_ignore_ascii_case("MYR") {
        return Err(GatewayError::UnsupportedCurrency);
    }

    let endpoint = format!("{}/bills", base_url(creds.sandbox));
    let amount_sen = order.total_sen.to_string();
    let description: String = format!("{} - {} x{}", event.title, tier.name, order.quantity)
        .chars()
        .take(200)
        .collect();

    let response = client::post(&endpoint)
        .basic_auth(&creds.api_key, "")
        .accept_json()
        .form([
            ("collection_id", creds.collection_id.as_str()),
            ("email", order.buyer_email.as_str()),
            ("name", order.buyer_name.as_str()),
            ("amount", amount_sen.as_str()),
            ("callback_url", callback_url),
            ("redirect_url", signed_order_url),
            ("description", description.as_str()),
            ("reference_1_label", "Order"),
            ("reference_1", order.reference.as_str()),
        ])
        .await?;

    if !response.successful() {
        return Err(GatewayError::Api {
            status: response.status().as_u16(),
            body: response.text().chars().take(500).collect(),
        });
    }

    let bill: CreateBillResponse = response.json().map_err(|_| GatewayError::InvalidResponse)?;
    let id = bill.id.trim().to_owned();
    let url = bill.url.trim().to_owned();
    if id.is_empty() || !url.starts_with("https://") {
        return Err(GatewayError::InvalidResponse);
    }

    Ok(CreatedBill { id, url })
}

pub fn sign_x_signature(x_signature_key: &str, fields: &[(String, String)]) -> Option<String> {
    let key = x_signature_key.trim();
    if key.is_empty() {
        return None;
    }

    let mut filtered: Vec<(String, &str, &str)> = fields
        .iter()
        .filter(|(k, _)| k != "x_signature")
        .map(|(k, v)| (k.to_ascii_lowercase(), k.as_str(), v.as_str()))
        .collect();
    filtered.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)).then_with(|| a.2.cmp(b.2)));

    let source = filtered
        .into_iter()
        .map(|(_, k, v)| format!("{k}{v}"))
        .collect::<Vec<_>>()
        .join("|");

    let mut mac = HmacSha256::new_from_slice(key.as_bytes()).ok()?;
    mac.update(source.as_bytes());
    Some(hex::encode(mac.finalize().into_bytes()))
}

pub fn verify_x_signature(x_signature_key: &str, fields: &[(String, String)], provided_hex: &str) -> bool {
    let Ok(provided) = hex::decode(provided_hex.trim()) else {
        return false;
    };
    if provided.len() != 32 {
        return false;
    }

    let Some(expected_hex) = sign_x_signature(x_signature_key, fields) else {
        return false;
    };
    let Ok(expected) = hex::decode(expected_hex) else {
        return false;
    };

    constant_time_eq(&expected, &provided)
}

pub fn parse_form_pairs(raw_body: &[u8]) -> Option<Vec<(String, String)>> {
    let body = std::str::from_utf8(raw_body).ok()?;
    let parsed = reqwest::Url::parse(&format!("https://example.invalid/?{body}")).ok()?;
    Some(
        parsed
            .query_pairs()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect(),
    )
}
