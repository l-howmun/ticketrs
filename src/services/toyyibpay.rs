use laravel::http::client;
use serde::Deserialize;

use crate::config::services::ToyyibPay;
use crate::models::{Event, Order, TicketTier, User};

#[derive(Clone, Debug)]
pub struct ToyyibPayCredentials {
    pub secret_key: String,
    pub category_code: String,
    pub sandbox: bool,
}

#[derive(Debug)]
pub struct CreatedBill {
    pub bill_code: String,
    pub payment_url: String,
}

#[derive(Debug)]
pub struct VerifiedTransaction {
    pub refno: String,
}

#[derive(Debug, thiserror::Error)]
pub enum GatewayError {
    #[error("ToyyibPay only supports MYR events.")]
    UnsupportedCurrency,
    #[error("ToyyibPay HTTP request failed: {0}")]
    Transport(#[from] client::Error),
    #[error("ToyyibPay returned HTTP {status}: {body}")]
    Api { status: u16, body: String },
    #[error("ToyyibPay returned an unexpected response payload")]
    InvalidResponse,
}

#[derive(Deserialize)]
struct CreateBillResponse {
    #[serde(rename = "BillCode")]
    bill_code: Option<String>,
}

#[derive(Deserialize)]
struct BillTransaction {
    #[serde(rename = "billpaymentStatus", default)]
    payment_status: String,
    #[serde(rename = "billpaymentInvoiceNo", default)]
    invoice_no: String,
    #[serde(rename = "billpaymentAmount", default)]
    payment_amount: String,
    #[serde(rename = "billExternalReferenceNo", default)]
    external_reference: String,
}

pub fn base_url(sandbox: bool) -> &'static str {
    if sandbox {
        "https://dev.toyyibpay.com"
    } else {
        "https://toyyibpay.com"
    }
}

pub fn bill_url(sandbox: bool, bill_code: &str) -> String {
    format!("{}/{bill_code}", base_url(sandbox))
}

pub async fn resolve_credentials(event: &Event, config: &ToyyibPay) -> laravel::Result<Option<ToyyibPayCredentials>> {
    if let Some(owner_id) = event.user_id
        && let Some(owner) = User::find(owner_id).await?
        && let (Some(secret), Some(category)) = (
            owner
                .toyyibpay_secret_key
                .as_deref()
                .map(|v| v.trim())
                .filter(|v| !v.is_empty()),
            owner
                .toyyibpay_category_code
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty()),
        )
    {
        return Ok(Some(ToyyibPayCredentials {
            secret_key: secret.to_owned(),
            category_code: category.to_owned(),
            sandbox: owner.toyyibpay_sandbox,
        }));
    }

    if let (Some(secret), Some(category)) = (config.secret_key(), config.category_code()) {
        return Ok(Some(ToyyibPayCredentials {
            secret_key: secret.to_owned(),
            category_code: category.to_owned(),
            sandbox: config.sandbox,
        }));
    }

    Ok(None)
}

pub fn parse_rm_to_sen(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return None;
    }

    let (ringgit_str, sen_str) = match trimmed.split_once('.') {
        Some((whole, frac)) => (whole, frac),
        None => (trimmed, ""),
    };

    if ringgit_str.is_empty() || !ringgit_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if sen_str.len() > 2 || !sen_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    let ringgit = ringgit_str.parse::<i64>().ok()?;
    let sen = match sen_str.len() {
        0 => 0_i64,
        1 => sen_str.parse::<i64>().ok()?.checked_mul(10)?,
        2 => sen_str.parse::<i64>().ok()?,
        _ => return None,
    };

    ringgit.checked_mul(100)?.checked_add(sen)
}

pub async fn create_bill(
    creds: &ToyyibPayCredentials,
    event: &Event,
    tier: &TicketTier,
    order: &Order,
    signed_order_url: &str,
    callback_url: &str,
) -> Result<CreatedBill, GatewayError> {
    if !event.currency.eq_ignore_ascii_case("MYR") {
        return Err(GatewayError::UnsupportedCurrency);
    }

    let bill_name = sanitize_bill_name(&event.title);
    let bill_description: String = format!("{} - {} x{}", event.title, tier.name, order.quantity)
        .chars()
        .take(100)
        .collect();
    let amount_sen = order.total_sen.to_string();
    let endpoint = format!("{}/index.php/api/createBill", base_url(creds.sandbox));

    let response = client::post(&endpoint)
        .accept_json()
        .form([
            ("userSecretKey", creds.secret_key.as_str()),
            ("categoryCode", creds.category_code.as_str()),
            ("billName", bill_name.as_str()),
            ("billDescription", bill_description.as_str()),
            ("billPriceSetting", "1"),
            ("billPayorInfo", "1"),
            ("billAmount", amount_sen.as_str()),
            ("billReturnUrl", signed_order_url),
            ("billCallbackUrl", callback_url),
            ("billExternalReferenceNo", order.reference.as_str()),
            ("billTo", order.buyer_name.as_str()),
            ("billEmail", order.buyer_email.as_str()),
            ("billPhone", "0000000000"),
        ])
        .await?;

    if !response.successful() {
        return Err(GatewayError::Api {
            status: response.status().as_u16(),
            body: response.text().chars().take(500).collect(),
        });
    }

    let rows: Vec<CreateBillResponse> = response.json().map_err(|_| GatewayError::InvalidResponse)?;
    let bill_code = rows
        .into_iter()
        .find_map(|row| row.bill_code)
        .map(|code| code.trim().to_owned())
        .filter(|code| is_valid_bill_code(code))
        .ok_or(GatewayError::InvalidResponse)?;

    let payment_url = bill_url(creds.sandbox, &bill_code);
    Ok(CreatedBill { bill_code, payment_url })
}

pub async fn verify_bill_paid(
    creds: &ToyyibPayCredentials,
    bill_code: &str,
    expected_reference: &str,
    expected_sen: i64,
) -> Result<Option<VerifiedTransaction>, GatewayError> {
    let endpoint = format!("{}/index.php/api/getBillTransactions", base_url(creds.sandbox));

    let response = client::post(&endpoint)
        .accept_json()
        .form([("billCode", bill_code), ("billpaymentStatus", "1")])
        .await?;

    if !response.successful() {
        return Err(GatewayError::Api {
            status: response.status().as_u16(),
            body: response.text().chars().take(500).collect(),
        });
    }

    let rows: Vec<BillTransaction> = response.json().map_err(|_| GatewayError::InvalidResponse)?;
    for row in rows {
        if row.payment_status.trim() == "1"
            && row.external_reference.trim() == expected_reference
            && parse_rm_to_sen(&row.payment_amount) == Some(expected_sen)
        {
            let refno = row.invoice_no.trim();
            let final_ref = if refno.is_empty() {
                bill_code.to_owned()
            } else {
                refno.to_owned()
            };
            return Ok(Some(VerifiedTransaction { refno: final_ref }));
        }
    }

    Ok(None)
}

pub fn is_valid_bill_code(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= 64
        && code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn sanitize_bill_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == ' ' {
                ch
            } else {
                ' '
            }
        })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let truncated: String = collapsed.chars().take(30).collect();
    let final_name = truncated.trim();
    if final_name.is_empty() {
        "TicketRS Order".to_owned()
    } else {
        final_name.to_owned()
    }
}
