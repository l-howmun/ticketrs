use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

use hmac::{Hmac, KeyInit, Mac};
use laravel::config::app::Environment;
use laravel::http::client::{Client, reqwest};
use laravel::time::ToSpan;
use sha2::Sha256;

use crate::services::ticket_signer::constant_time_eq;

pub const MAX_WEBHOOKS_PER_EVENT: u64 = 5;
pub const HEADER_EVENT: &str = "x-ticketrs-event";
pub const HEADER_DELIVERY: &str = "x-ticketrs-delivery";
pub const HEADER_TIMESTAMP: &str = "x-ticketrs-timestamp";
pub const HEADER_SIGNATURE: &str = "x-ticketrs-signature";

type HmacSha256 = Hmac<Sha256>;

pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_ipv4(v4),
        IpAddr::V6(v6) => is_public_ipv6(v6),
    }
}

fn is_public_ipv4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _d] = ip.octets();
    if ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
    {
        return false;
    }

    // CGNAT (100.64.0.0/10)
    if a == 100 && (64..=127).contains(&b) {
        return false;
    }
    // IETF protocol assignments (192.0.0.0/24)
    if a == 192 && b == 0 && c == 0 {
        return false;
    }
    // TEST-NET-1, TEST-NET-2, TEST-NET-3 documentation ranges
    if (a == 192 && b == 0 && c == 2) || (a == 198 && b == 51 && c == 100) || (a == 203 && b == 0 && c == 113) {
        return false;
    }
    // Benchmarking (198.18.0.0/15)
    if a == 198 && (b == 18 || b == 19) {
        return false;
    }
    // Reserved future use (240.0.0.0/4)
    if a >= 240 {
        return false;
    }

    true
}

fn is_public_ipv6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_public_ipv4(v4);
    }

    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
        return false;
    }

    let segments = ip.segments();
    // Unique local addresses (fc00::/7)
    if (segments[0] & 0xfe00) == 0xfc00 {
        return false;
    }
    // Link-local unicast (fe80::/10)
    if (segments[0] & 0xffc0) == 0xfe80 {
        return false;
    }
    // Documentation range (2001:db8::/32)
    if segments[0] == 0x2001 && segments[1] == 0x0db8 {
        return false;
    }

    true
}

pub fn validate_webhook_url(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Webhook URL is required.");
    }
    if trimmed.len() > 500 {
        return Err("Webhook URL must be 500 characters or fewer.");
    }

    let parsed = reqwest::Url::parse(trimmed).map_err(|_| "Enter a valid HTTPS webhook URL.")?;

    if parsed.scheme() != "https" {
        return Err("Webhook URLs must use HTTPS.");
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Webhook URLs must not include embedded credentials.");
    }
    if !matches!(parsed.port(), None | Some(443) | Some(8443)) {
        return Err("Webhook URLs may only use port 443 or 8443.");
    }

    let Some(host_raw) = parsed.host_str() else {
        return Err("Enter a valid public webhook hostname.");
    };

    let unbracketed = host_raw
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(host_raw);

    if let Ok(ip) = unbracketed.parse::<IpAddr>() {
        if !is_public_ip(ip) {
            return Err("Webhook URLs must point to a public IP address.");
        }
        return Ok(parsed.to_string());
    }

    let domain = unbracketed.trim_end_matches('.').to_ascii_lowercase();
    if domain.is_empty()
        || !domain.contains('.')
        || domain == "localhost"
        || domain == "ip6-localhost"
        || domain.ends_with(".localhost")
        || domain.ends_with(".local")
        || domain.ends_with(".internal")
        || domain.ends_with(".home.arpa")
        || domain.ends_with(".lan")
    {
        return Err("Webhook URLs must point to a public domain name.");
    }

    Ok(parsed.to_string())
}

pub async fn verify_dns_public(url_str: &str) -> Result<(), String> {
    let validated = validate_webhook_url(url_str).map_err(str::to_owned)?;

    if matches!(laravel::config().app.env, Environment::Testing) {
        return Ok(());
    }

    let parsed = reqwest::Url::parse(&validated).map_err(|_| "Invalid webhook URL.".to_owned())?;
    let host_raw = parsed
        .host_str()
        .ok_or_else(|| "Webhook URL is missing a hostname.".to_owned())?;
    let host = host_raw
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(host_raw)
        .to_owned();
    let port = parsed.port().unwrap_or(443);

    if let Ok(ip) = host.parse::<IpAddr>() {
        return if is_public_ip(ip) {
            Ok(())
        } else {
            Err("Webhook URLs must point to a public IP address.".to_owned())
        };
    }

    let addrs = tokio::time::timeout(Duration::from_secs(5), tokio::net::lookup_host((host.as_str(), port)))
        .await
        .map_err(|_| "Timed out resolving webhook hostname.".to_owned())?
        .map_err(|err| format!("Failed to resolve webhook hostname: {err}"))?;

    let mut found_any = false;
    for addr in addrs {
        found_any = true;
        if !is_public_ip(addr.ip()) {
            return Err("Webhook hostname resolved to a private or reserved IP address.".to_owned());
        }
    }

    if !found_any {
        return Err("Webhook hostname did not resolve to any IP address.".to_owned());
    }

    Ok(())
}

pub fn sign_payload(secret: &str, timestamp: i64, raw_body: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key length");
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(raw_body.as_bytes());
    let sig = hex::encode(mac.finalize().into_bytes());
    format!("t={timestamp},v1={sig}")
}

pub fn verify_signature(secret: &str, header: &str, raw_body: &[u8]) -> bool {
    let secret = secret.trim();
    if secret.is_empty() {
        return false;
    }

    let mut timestamp: Option<i64> = None;
    let mut signatures = Vec::new();

    for part in header.split(',') {
        let Some((key, value)) = part.trim().split_once('=') else {
            continue;
        };
        match key.trim() {
            "t" => {
                let Ok(parsed) = value.trim().parse::<i64>() else {
                    return false;
                };
                if let Some(existing) = timestamp
                    && existing != parsed
                {
                    return false;
                }
                timestamp = Some(parsed);
            }
            "v1" => {
                if let Ok(decoded) = hex::decode(value.trim())
                    && decoded.len() == 32
                {
                    signatures.push(decoded);
                }
            }
            _ => {}
        }
    }

    let Some(timestamp) = timestamp else {
        return false;
    };
    if signatures.is_empty() {
        return false;
    }

    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(raw_body);
    let expected = mac.finalize().into_bytes();

    let mut matched = false;
    for candidate in &signatures {
        if constant_time_eq(&expected, candidate) {
            matched = true;
        }
    }
    matched
}

pub async fn post_signed_webhook(
    url: &str,
    secret: &str,
    event_type: &str,
    delivery_id: &str,
    raw_body: &str,
) -> Result<(u16, String), String> {
    verify_dns_public(url).await?;

    let timestamp = laravel::now().timestamp().as_second();
    let signature = sign_payload(secret, timestamp, raw_body);

    let http = Client::new()
        .timeout(10.seconds())
        .connect_timeout(5.seconds())
        .user_agent("TicketRS-Webhooks/1.0")
        .configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none()));

    let response = http
        .post(url)
        .header(HEADER_EVENT, event_type)
        .header(HEADER_DELIVERY, delivery_id)
        .header(HEADER_TIMESTAMP, timestamp.to_string())
        .header(HEADER_SIGNATURE, signature)
        .body(raw_body.to_owned(), "application/json")
        .await
        .map_err(|err| truncate_chars(&err.to_string(), 480))?;

    let status = response.status().as_u16();
    let excerpt = truncate_chars(&response.text(), 480);

    Ok((status, excerpt))
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}
