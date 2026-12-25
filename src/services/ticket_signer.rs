use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

use crate::config::ticketing::Ticketing;

type HmacSha256 = Hmac<Sha256>;

const PAYLOAD_VERSION: &str = "TK1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedTicketPayload {
    pub code: String,
    pub event_id: i64,
    pub tier_id: i64,
}

pub fn sign(code: &str, event_id: i64, tier_id: i64) -> String {
    let secret = signing_secret();
    sign_with_secret(code, event_id, tier_id, &secret)
}

pub fn verify(raw: &str) -> Option<VerifiedTicketPayload> {
    let secret = signing_secret();
    verify_with_secret(raw, &secret)
}

pub fn sign_with_secret(code: &str, event_id: i64, tier_id: i64, secret: &str) -> String {
    let message = format!("{PAYLOAD_VERSION}.{code}.{event_id}.{tier_id}");
    let sig = compute_hex_mac(&message, secret);

    format!("{message}.{sig}")
}

pub fn verify_with_secret(raw: &str, secret: &str) -> Option<VerifiedTicketPayload> {
    let parts: Vec<&str> = raw.trim().split('.').collect();
    if parts.len() != 5 || parts[0] != PAYLOAD_VERSION {
        return None;
    }

    let code = parts[1];
    let event_id: i64 = parts[2].parse().ok()?;
    let tier_id: i64 = parts[3].parse().ok()?;
    let provided_mac = hex::decode(parts[4]).ok()?;

    let message = format!("{PAYLOAD_VERSION}.{code}.{event_id}.{tier_id}");
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(message.as_bytes());

    let expected = mac.finalize().into_bytes();
    if provided_mac.len() != 16 {
        return None;
    }

    // Constant-time comparison against the 128-bit truncated MAC keeps QR codes compact and dense-safe.
    if !constant_time_eq(&expected[..16], &provided_mac) {
        return None;
    }

    Some(VerifiedTicketPayload {
        code: code.to_owned(),
        event_id,
        tier_id,
    })
}

pub fn payload_sha256(qr_payload: &str) -> String {
    hex::encode(Sha256::digest(qr_payload.trim().as_bytes()))
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }

    let diff = a.iter().zip(b.iter()).fold(0u8, |acc, (x, y)| acc | (x ^ y));
    diff == 0
}

fn compute_hex_mac(message: &str, secret: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts keys of any size");
    mac.update(message.as_bytes());
    let bytes = mac.finalize().into_bytes();

    hex::encode(&bytes[..16])
}

fn signing_secret() -> String {
    let config = laravel::config();
    let ticketing = config.section::<Ticketing>();

    assert!(
        !config.app.env.is_production() || ticketing.has_production_safe_signing_secret(),
        "TICKET_SIGNING_SECRET must be set to a unique secret of at least 32 characters in production"
    );

    ticketing.signing_secret.clone()
}
