use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{self, RsaKeyPair};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use laravel::time::Timestamp;
use serde_json::{Map, Value, json};
use sha1::Sha1;
use sha2::{Digest, Sha256};

use crate::config::services::{AppleWallet, GoogleWallet};
use crate::config::ticketing::normalize_hex_color;
use crate::models::{Event, Ticket, TicketTier};

const DEFAULT_BRAND_HEX: &str = "#10b981";

const OID_DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x01];
const OID_SIGNED_DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02];
const OID_CONTENT_TYPE: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x03];
const OID_MESSAGE_DIGEST: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x04];
const OID_SIGNING_TIME: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x05];
const OID_SHA256: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
const OID_RSA_ENCRYPTION: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];

#[derive(Debug, thiserror::Error)]
pub enum WalletError {
    #[error("wallet pass signing is not configured")]
    NotConfigured,
    #[error("failed to read wallet credential file: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid wallet configuration: {0}")]
    Config(String),
    #[error("invalid PEM block: {0}")]
    Pem(String),
    #[error("invalid X.509 certificate: {0}")]
    Certificate(String),
    #[error("invalid RSA private key: {0}")]
    Key(String),
    #[error("RSA signing failed")]
    Signing,
    #[error("JSON serialization failed: {0}")]
    Json(#[from] serde_json::Error),
}

pub fn validate_apple_config(config: &AppleWallet) -> Result<(), WalletError> {
    if !config.is_configured() {
        return Err(WalletError::NotConfigured);
    }

    let cert_pem = config.load_cert_pem()?.ok_or(WalletError::NotConfigured)?;
    let key_pem = config.load_key_pem()?.ok_or(WalletError::NotConfigured)?;
    let wwdr_pem = config.load_wwdr_cert_pem()?.ok_or(WalletError::NotConfigured)?;

    let cert_der = decode_pem_block(&cert_pem, &["CERTIFICATE"])?;
    extract_x509_issuer_and_serial(&cert_der)?;
    let wwdr_ders = decode_pem_blocks(&wwdr_pem, &["CERTIFICATE"])?;
    if wwdr_ders.is_empty() {
        return Err(WalletError::Certificate(
            "WWDR certificate bundle contained no certificates.".to_owned(),
        ));
    }
    let _ = parse_rsa_key_pair(&key_pem)?;

    Ok(())
}

pub fn validate_google_config(config: &GoogleWallet) -> Result<(), WalletError> {
    if !config.is_configured() {
        return Err(WalletError::NotConfigured);
    }

    let (_, private_key_pem) = config
        .load_service_account()
        .map_err(WalletError::Config)?
        .ok_or(WalletError::NotConfigured)?;
    let _ = parse_rsa_key_pair(&private_key_pem)?;

    Ok(())
}

pub fn apple_pass_filename(event: &Event, ticket: &Ticket) -> String {
    let event_stem: String = event
        .slug
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(40)
        .collect();
    let code_stem: String = ticket
        .code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    if event_stem.is_empty() {
        format!("{code_stem}.pkpass")
    } else {
        format!("{event_stem}-{code_stem}.pkpass")
    }
}

pub fn build_google_wallet_save_url(
    config: &GoogleWallet,
    event: &Event,
    tier: &TicketTier,
    ticket: &Ticket,
    app_url: &str,
    brand_color: Option<&str>,
    now: Timestamp,
) -> Result<String, WalletError> {
    let issuer_id = config.issuer_id().ok_or(WalletError::NotConfigured)?;
    let (client_email, private_key_pem) = config
        .load_service_account()
        .map_err(WalletError::Config)?
        .ok_or(WalletError::NotConfigured)?;
    let key_pair = parse_rsa_key_pair(&private_key_pem)?;

    let class_suffix = config
        .class_suffix()
        .map(sanitize_wallet_id)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| format!("ticketrs_event_{}", event.id));
    let class_id = format!("{issuer_id}.{class_suffix}");
    let object_id = format!("{issuer_id}.ticket_{}_{}", event.id, sanitize_wallet_id(&ticket.code));
    let brand_hex = resolve_brand_hex(brand_color);

    let mut date_time = Map::new();
    date_time.insert("start".to_owned(), Value::String(event.starts_at.to_string()));
    if let Some(ends_at) = event.ends_at {
        date_time.insert("end".to_owned(), Value::String(ends_at.to_string()));
    }

    let origins: Vec<String> = extract_origin(app_url).into_iter().collect();

    let header = json!({
        "alg": "RS256",
        "typ": "JWT",
    });

    let claims = json!({
        "iss": client_email,
        "aud": "google",
        "typ": "savetowallet",
        "iat": now.as_second(),
        "origins": origins,
        "payload": {
            "eventTicketClasses": [
                {
                    "id": class_id,
                    "issuerName": event.organizer_name,
                    "eventName": {
                        "defaultValue": {
                            "language": "en",
                            "value": event.title,
                        }
                    },
                    "venue": {
                        "name": {
                            "defaultValue": {
                                "language": "en",
                                "value": event.venue,
                            }
                        },
                        "address": {
                            "defaultValue": {
                                "language": "en",
                                "value": format!("{}, {}", event.venue, event.city),
                            }
                        }
                    },
                    "dateTime": Value::Object(date_time),
                    "hexBackgroundColor": brand_hex,
                    "reviewStatus": "UNDER_REVIEW",
                }
            ],
            "eventTicketObjects": [
                {
                    "id": object_id,
                    "classId": class_id,
                    "state": "ACTIVE",
                    "ticketHolderName": ticket.attendee_name,
                    "ticketNumber": ticket.code,
                    "ticketType": {
                        "defaultValue": {
                            "language": "en",
                            "value": tier.name,
                        }
                    },
                    "barcode": {
                        "type": "QR_CODE",
                        "value": ticket.qr_payload,
                        "alternateText": ticket.code,
                    }
                }
            ]
        }
    });

    let header_b64 = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header)?);
    let claims_b64 = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims)?);
    let signing_input = format!("{header_b64}.{claims_b64}");
    let signature_bytes = rsa_sha256_sign(&key_pair, signing_input.as_bytes())?;
    let sig_b64 = URL_SAFE_NO_PAD.encode(signature_bytes);

    Ok(format!("https://pay.google.com/gp/v/save/{signing_input}.{sig_b64}"))
}

pub fn build_apple_pkpass(
    config: &AppleWallet,
    event: &Event,
    tier: &TicketTier,
    ticket: &Ticket,
    brand_color: Option<&str>,
    default_org_name: &str,
    now: Timestamp,
) -> Result<Vec<u8>, WalletError> {
    let pass_type_id = config.pass_type_id().ok_or(WalletError::NotConfigured)?;
    let team_id = config.team_id().ok_or(WalletError::NotConfigured)?;
    let cert_pem = config.load_cert_pem()?.ok_or(WalletError::NotConfigured)?;
    let key_pem = config.load_key_pem()?.ok_or(WalletError::NotConfigured)?;
    let wwdr_pem = config.load_wwdr_cert_pem()?.ok_or(WalletError::NotConfigured)?;

    let cert_der = decode_pem_block(&cert_pem, &["CERTIFICATE"])?;
    let wwdr_ders = decode_pem_blocks(&wwdr_pem, &["CERTIFICATE"])?;
    if wwdr_ders.is_empty() {
        return Err(WalletError::Certificate(
            "WWDR certificate bundle contained no certificates.".to_owned(),
        ));
    }
    let key_pair = parse_rsa_key_pair(&key_pem)?;

    let org_name = config
        .organization_name()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| {
            if event.organizer_name.trim().is_empty() {
                default_org_name
            } else {
                event.organizer_name.as_str()
            }
        });
    let brand_hex = resolve_brand_hex(brand_color);
    let brand_rgb = parse_hex_rgb(&brand_hex);
    let label_color = format!("rgb({}, {}, {})", brand_rgb.0, brand_rgb.1, brand_rgb.2);

    let expiration_ts = event
        .ends_at
        .map(|ts| ts.as_second() + 86_400)
        .unwrap_or(event.starts_at.as_second() + 2 * 86_400);
    let expiration_iso = Timestamp::from_second(expiration_ts)
        .map(|ts| ts.to_string())
        .unwrap_or_else(|_| event.starts_at.to_string());

    let pass_json = json!({
        "formatVersion": 1,
        "passTypeIdentifier": pass_type_id,
        "serialNumber": ticket.code,
        "teamIdentifier": team_id,
        "organizationName": org_name,
        "description": event.title,
        "foregroundColor": "rgb(250, 250, 250)",
        "backgroundColor": "rgb(18, 18, 21)",
        "labelColor": label_color,
        "relevantDate": event.starts_at.to_string(),
        "expirationDate": expiration_iso,
        "barcode": {
            "format": "PKBarcodeFormatQR",
            "message": ticket.qr_payload,
            "messageEncoding": "iso-8859-1",
            "altText": ticket.code,
        },
        "barcodes": [
            {
                "format": "PKBarcodeFormatQR",
                "message": ticket.qr_payload,
                "messageEncoding": "iso-8859-1",
                "altText": ticket.code,
            }
        ],
        "eventTicket": {
            "headerFields": [
                {
                    "key": "tier",
                    "label": "TIER",
                    "value": tier.name,
                }
            ],
            "primaryFields": [
                {
                    "key": "event",
                    "label": "EVENT",
                    "value": event.title,
                }
            ],
            "secondaryFields": [
                {
                    "key": "date",
                    "label": "DATE",
                    "value": event.starts_at.to_string(),
                    "dateStyle": "PKDateStyleMedium",
                    "timeStyle": "PKDateStyleShort",
                },
                {
                    "key": "venue",
                    "label": "VENUE",
                    "value": event.venue,
                }
            ],
            "auxiliaryFields": [
                {
                    "key": "attendee",
                    "label": "ATTENDEE",
                    "value": ticket.attendee_name,
                },
                {
                    "key": "code",
                    "label": "CODE",
                    "value": ticket.code,
                }
            ],
            "backFields": [
                {
                    "key": "city",
                    "label": "LOCATION",
                    "value": format!("{}, {}", event.venue, event.city),
                },
                {
                    "key": "email",
                    "label": "ATTENDEE EMAIL",
                    "value": ticket.attendee_email,
                },
                {
                    "key": "organizer",
                    "label": "ORGANIZER",
                    "value": event.organizer_name,
                },
                {
                    "key": "timezone",
                    "label": "TIMEZONE",
                    "value": event.timezone,
                }
            ]
        }
    });

    let pass_bytes = serde_json::to_vec_pretty(&pass_json)?;
    let icon_bytes = build_icon_png(29, brand_rgb);
    let icon_2x_bytes = build_icon_png(58, brand_rgb);

    let manifest = json!({
        "pass.json": sha1_hex(&pass_bytes),
        "icon.png": sha1_hex(&icon_bytes),
        "icon@2x.png": sha1_hex(&icon_2x_bytes),
    });
    let manifest_bytes = serde_json::to_vec(&manifest)?;

    let mut cert_chain = Vec::with_capacity(1 + wwdr_ders.len());
    cert_chain.push(cert_der.as_slice());
    for cert in &wwdr_ders {
        cert_chain.push(cert.as_slice());
    }

    let signature_bytes = build_cms_detached_signature(&manifest_bytes, &cert_der, &cert_chain, &key_pair, now)?;

    Ok(build_zip(&[
        ("pass.json", &pass_bytes),
        ("icon.png", &icon_bytes),
        ("icon@2x.png", &icon_2x_bytes),
        ("manifest.json", &manifest_bytes),
        ("signature", &signature_bytes),
    ]))
}

fn resolve_brand_hex(brand_color: Option<&str>) -> String {
    brand_color
        .and_then(normalize_hex_color)
        .unwrap_or_else(|| DEFAULT_BRAND_HEX.to_owned())
}

fn parse_hex_rgb(hex: &str) -> (u8, u8, u8) {
    let trimmed = hex.trim_start_matches('#');
    if trimmed.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&trimmed[0..2], 16),
            u8::from_str_radix(&trimmed[2..4], 16),
            u8::from_str_radix(&trimmed[4..6], 16),
        )
    {
        return (r, g, b);
    }
    (0x10, 0xb9, 0x81)
}

fn sanitize_wallet_id(raw: &str) -> String {
    raw.trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn extract_origin(app_url: &str) -> Option<String> {
    let parsed = laravel::http::client::reqwest::Url::parse(app_url.trim()).ok()?;
    let host = parsed.host_str()?;
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    match parsed.port() {
        Some(port) => Some(format!("{scheme}://{host}:{port}")),
        None => Some(format!("{scheme}://{host}")),
    }
}

fn sha1_hex(bytes: &[u8]) -> String {
    hex::encode(Sha1::digest(bytes))
}

fn decode_pem_block(pem: &str, expected_labels: &[&str]) -> Result<Vec<u8>, WalletError> {
    decode_pem_blocks(pem, expected_labels)?
        .into_iter()
        .next()
        .ok_or_else(|| {
            WalletError::Pem(format!(
                "No matching PEM block found ({})",
                expected_labels.join(" or ")
            ))
        })
}

fn decode_pem_blocks(pem: &str, expected_labels: &[&str]) -> Result<Vec<Vec<u8>>, WalletError> {
    let mut blocks = Vec::new();
    let mut rest = pem;

    while let Some(begin_pos) = rest.find("-----BEGIN ") {
        let after_prefix = &rest[begin_pos + 11..];
        let Some(label_end) = after_prefix.find("-----") else {
            return Err(WalletError::Pem("Malformed PEM BEGIN header.".to_owned()));
        };
        let label = after_prefix[..label_end].trim();
        let body_start = &after_prefix[label_end + 5..];
        let end_marker = format!("-----END {label}-----");
        let Some(end_pos) = body_start.find(&end_marker) else {
            return Err(WalletError::Pem(format!("Missing PEM END footer for `{label}`.")));
        };

        if expected_labels.contains(&label) {
            let b64: String = body_start[..end_pos].chars().filter(|c| !c.is_whitespace()).collect();
            let der = STANDARD
                .decode(&b64)
                .map_err(|err| WalletError::Pem(format!("Invalid base64 in `{label}` block: {err}")))?;
            blocks.push(der);
        }

        rest = &body_start[end_pos + end_marker.len()..];
    }

    Ok(blocks)
}

fn parse_rsa_key_pair(pem: &str) -> Result<RsaKeyPair, WalletError> {
    if let Ok(pkcs8_der) = decode_pem_block(pem, &["PRIVATE KEY"]) {
        return RsaKeyPair::from_pkcs8(&pkcs8_der)
            .map_err(|err| WalletError::Key(format!("PKCS#8 RSA key rejected: {err}")));
    }

    if let Ok(pkcs1_der) = decode_pem_block(pem, &["RSA PRIVATE KEY"]) {
        return RsaKeyPair::from_der(&pkcs1_der)
            .map_err(|err| WalletError::Key(format!("PKCS#1 RSA key rejected: {err}")));
    }

    Err(WalletError::Key(
        "Expected a PEM-encoded PRIVATE KEY (PKCS#8) or RSA PRIVATE KEY (PKCS#1).".to_owned(),
    ))
}

fn rsa_sha256_sign(key_pair: &RsaKeyPair, message: &[u8]) -> Result<Vec<u8>, WalletError> {
    let rng = SystemRandom::new();
    let mut sig = vec![0_u8; key_pair.public_modulus_len()];
    key_pair
        .sign(&signature::RSA_PKCS1_SHA256, &rng, message, &mut sig)
        .map_err(|_| WalletError::Signing)?;
    Ok(sig)
}

fn build_cms_detached_signature(
    content: &[u8],
    signer_cert_der: &[u8],
    cert_chain: &[&[u8]],
    key_pair: &RsaKeyPair,
    now: Timestamp,
) -> Result<Vec<u8>, WalletError> {
    let (issuer_tlv, serial_tlv) = extract_x509_issuer_and_serial(signer_cert_der)?;
    let content_digest = Sha256::digest(content);

    let mut attr_content_type = der_seq(&[der_oid(OID_CONTENT_TYPE), der_set(&[der_oid(OID_DATA)])]);
    let mut attr_signing_time = der_seq(&[der_oid(OID_SIGNING_TIME), der_set(&[der_cms_time(now)])]);
    let mut attr_message_digest = der_seq(&[
        der_oid(OID_MESSAGE_DIGEST),
        der_set(&[der_octet_string(&content_digest)]),
    ]);

    // X.690 DER requires SET OF elements to be sorted lexicographically by encoded TLV bytes.
    let mut attrs: [&mut Vec<u8>; 3] = [&mut attr_content_type, &mut attr_signing_time, &mut attr_message_digest];
    attrs.sort_by(|a, b| a.as_slice().cmp(b.as_slice()));

    let mut signed_attrs_body = Vec::new();
    for attr in attrs {
        signed_attrs_body.extend_from_slice(attr);
    }

    let signed_attrs_for_signing = der_tlv(0x31, &signed_attrs_body);
    let signature_bytes = rsa_sha256_sign(key_pair, &signed_attrs_for_signing)?;
    let signed_attrs_implicit = der_tlv(0xa0, &signed_attrs_body);

    let sha256_alg_id = der_seq(&[der_oid(OID_SHA256), der_null()]);
    let rsa_alg_id = der_seq(&[der_oid(OID_RSA_ENCRYPTION), der_null()]);
    let issuer_and_serial = der_seq(&[issuer_tlv, serial_tlv]);

    let signer_info = der_seq(&[
        der_integer_u8(1),
        issuer_and_serial,
        sha256_alg_id.clone(),
        signed_attrs_implicit,
        rsa_alg_id,
        der_octet_string(&signature_bytes),
    ]);

    let mut certs_body = Vec::new();
    for cert in cert_chain {
        certs_body.extend_from_slice(cert);
    }

    let signed_data = der_seq(&[
        der_integer_u8(1),
        der_set(&[sha256_alg_id]),
        der_seq(&[der_oid(OID_DATA)]),
        der_tlv(0xa0, &certs_body),
        der_set(&[signer_info]),
    ]);

    Ok(der_seq(&[der_oid(OID_SIGNED_DATA), der_tlv(0xa0, &signed_data)]))
}

fn extract_x509_issuer_and_serial(cert_der: &[u8]) -> Result<(Vec<u8>, Vec<u8>), WalletError> {
    let (cert_tag, cert_val, cert_end) = parse_der_tlv(cert_der, 0)?;
    if cert_tag != 0x30 || cert_end != cert_der.len() {
        return Err(WalletError::Certificate(
            "Certificate must be a single DER SEQUENCE.".to_owned(),
        ));
    }

    let (tbs_tag, tbs_val, _) = parse_der_tlv(cert_val, 0)?;
    if tbs_tag != 0x30 {
        return Err(WalletError::Certificate(
            "TBSCertificate must be a DER SEQUENCE.".to_owned(),
        ));
    }

    let mut cursor = 0;
    let (first_tag, _, first_next) = parse_der_tlv(tbs_val, cursor)?;
    if first_tag == 0xa0 {
        cursor = first_next;
    }

    let (serial_tag, _, serial_next) = parse_der_tlv(tbs_val, cursor)?;
    if serial_tag != 0x02 {
        return Err(WalletError::Certificate(
            "Expected INTEGER serialNumber in TBSCertificate.".to_owned(),
        ));
    }
    let serial_tlv = tbs_val[cursor..serial_next].to_vec();
    cursor = serial_next;

    let (sig_alg_tag, _, sig_alg_next) = parse_der_tlv(tbs_val, cursor)?;
    if sig_alg_tag != 0x30 {
        return Err(WalletError::Certificate(
            "Expected AlgorithmIdentifier SEQUENCE in TBSCertificate.".to_owned(),
        ));
    }
    cursor = sig_alg_next;

    let (issuer_tag, _, issuer_next) = parse_der_tlv(tbs_val, cursor)?;
    if issuer_tag != 0x30 {
        return Err(WalletError::Certificate(
            "Expected issuer Name SEQUENCE in TBSCertificate.".to_owned(),
        ));
    }
    let issuer_tlv = tbs_val[cursor..issuer_next].to_vec();

    Ok((issuer_tlv, serial_tlv))
}

fn parse_der_tlv(data: &[u8], offset: usize) -> Result<(u8, &[u8], usize), WalletError> {
    let tag = *data
        .get(offset)
        .ok_or_else(|| WalletError::Certificate("Unexpected end of DER data (tag).".to_owned()))?;
    let len_byte = *data
        .get(offset + 1)
        .ok_or_else(|| WalletError::Certificate("Unexpected end of DER data (length).".to_owned()))?;

    let (len, value_start) = if len_byte & 0x80 == 0 {
        (usize::from(len_byte), offset + 2)
    } else {
        let count = usize::from(len_byte & 0x7f);
        if count == 0 || count > std::mem::size_of::<usize>() {
            return Err(WalletError::Certificate("Unsupported DER length encoding.".to_owned()));
        }
        let len_end = offset + 2 + count;
        let len_bytes = data
            .get(offset + 2..len_end)
            .ok_or_else(|| WalletError::Certificate("Unexpected end of DER data (long length).".to_owned()))?;
        let mut len = 0_usize;
        for &byte in len_bytes {
            len = (len << 8) | usize::from(byte);
        }
        (len, len_end)
    };

    let value_end = value_start
        .checked_add(len)
        .ok_or_else(|| WalletError::Certificate("DER length overflow.".to_owned()))?;
    let value = data
        .get(value_start..value_end)
        .ok_or_else(|| WalletError::Certificate("Unexpected end of DER data (value).".to_owned()))?;

    Ok((tag, value, value_end))
}

fn der_tlv(tag: u8, value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 + 5 + value.len());
    out.push(tag);
    if value.len() < 128 {
        out.push(value.len() as u8);
    } else {
        let mut len_bytes = value.len().to_be_bytes().to_vec();
        while len_bytes.first() == Some(&0) && len_bytes.len() > 1 {
            len_bytes.remove(0);
        }
        out.push(0x80 | (len_bytes.len() as u8));
        out.extend_from_slice(&len_bytes);
    }
    out.extend_from_slice(value);
    out
}

fn der_seq(items: &[Vec<u8>]) -> Vec<u8> {
    let mut body = Vec::new();
    for item in items {
        body.extend_from_slice(item);
    }
    der_tlv(0x30, &body)
}

fn der_set(items: &[Vec<u8>]) -> Vec<u8> {
    let mut body = Vec::new();
    for item in items {
        body.extend_from_slice(item);
    }
    der_tlv(0x31, &body)
}

fn der_oid(encoded: &[u8]) -> Vec<u8> {
    der_tlv(0x06, encoded)
}

fn der_octet_string(bytes: &[u8]) -> Vec<u8> {
    der_tlv(0x04, bytes)
}

fn der_integer_u8(value: u8) -> Vec<u8> {
    der_tlv(0x02, &[value])
}

fn der_null() -> Vec<u8> {
    vec![0x05, 0x00]
}

fn der_cms_time(now: Timestamp) -> Vec<u8> {
    let utc = now.in_tz("UTC").expect("UTC timezone always exists");
    let year = utc.year();
    if (1950..=2049).contains(&year) {
        let formatted = utc.strftime("%y%m%d%H%M%SZ").to_string();
        der_tlv(0x17, formatted.as_bytes())
    } else {
        let formatted = utc.strftime("%Y%m%d%H%M%SZ").to_string();
        der_tlv(0x18, formatted.as_bytes())
    }
}

fn build_icon_png(size: u32, brand_rgb: (u8, u8, u8)) -> Vec<u8> {
    let luminance = 0.2126 * f32::from(brand_rgb.0) / 255.0
        + 0.7152 * f32::from(brand_rgb.1) / 255.0
        + 0.0722 * f32::from(brand_rgb.2) / 255.0;
    let glyph_rgb: (u8, u8, u8) = if luminance > 0.179 {
        (0x09, 0x09, 0x0b)
    } else {
        (0xfa, 0xfa, 0xfa)
    };

    let row_bytes = 1 + (size as usize) * 4;
    let mut raw = Vec::with_capacity(row_bytes * (size as usize));
    let corner = (size as f32) * 0.22;
    let half = (size as f32) / 2.0;

    for y in 0..size {
        raw.push(0); // filter type: None
        for x in 0..size {
            let px = (x as f32) + 0.5;
            let py = (y as f32) + 0.5;

            let dx = (px - half).abs() - (half - corner);
            let dy = (py - half).abs() - (half - corner);
            let inside_rounded = dx <= 0.0 || dy <= 0.0 || (dx * dx + dy * dy <= corner * corner);

            if !inside_rounded {
                raw.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }

            // Simple centered ticket-stub notch silhouette inside the rounded icon badge.
            let nx = px / (size as f32);
            let ny = py / (size as f32);
            let in_ticket = (0.20..=0.80).contains(&nx) && (0.31..=0.69).contains(&ny);
            let left_notch = ((nx - 0.20).powi(2) + (ny - 0.50).powi(2)).sqrt() < 0.065;
            let right_notch = ((nx - 0.80).powi(2) + (ny - 0.50).powi(2)).sqrt() < 0.065;

            if in_ticket && !left_notch && !right_notch {
                raw.extend_from_slice(&[glyph_rgb.0, glyph_rgb.1, glyph_rgb.2, 255]);
            } else {
                raw.extend_from_slice(&[brand_rgb.0, brand_rgb.1, brand_rgb.2, 255]);
            }
        }
    }

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA, non-interlaced

    let zlib = zlib_stored(&raw);

    let mut png = Vec::with_capacity(8 + 25 + zlib.len() + 24);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    write_png_chunk(&mut png, *b"IHDR", &ihdr);
    write_png_chunk(&mut png, *b"IDAT", &zlib);
    write_png_chunk(&mut png, *b"IEND", &[]);
    png
}

fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + 16);
    out.extend_from_slice(&[0x78, 0x01]);

    if raw.is_empty() {
        out.push(0x01);
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&(!0_u16).to_le_bytes());
    } else {
        let mut offset = 0;
        while offset < raw.len() {
            let chunk_len = (raw.len() - offset).min(u16::MAX as usize);
            let is_final = offset + chunk_len == raw.len();
            out.push(if is_final { 0x01 } else { 0x00 });
            let len_u16 = chunk_len as u16;
            out.extend_from_slice(&len_u16.to_le_bytes());
            out.extend_from_slice(&(!len_u16).to_le_bytes());
            out.extend_from_slice(&raw[offset..offset + chunk_len]);
            offset += chunk_len;
        }
    }

    let mut s1 = 1_u32;
    let mut s2 = 0_u32;
    for &byte in raw {
        s1 = (s1 + u32::from(byte)) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    let adler32 = (s2 << 16) | s1;
    out.extend_from_slice(&adler32.to_be_bytes());
    out
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&chunk_type);
    out.extend_from_slice(data);

    let mut hasher = crc32fast::Hasher::new();
    hasher.update(&chunk_type);
    hasher.update(data);
    out.extend_from_slice(&hasher.finalize().to_be_bytes());
}

fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central_dir = Vec::new();
    let mod_time: u16 = 0;
    let mod_date: u16 = 0x559a; // 2022-12-26

    for &(name, data) in entries {
        let name_bytes = name.as_bytes();
        let crc = crc32fast::hash(data);
        let size = data.len() as u32;
        let local_offset = out.len() as u32;

        // Local file header
        out.extend_from_slice(&0x04034b50_u32.to_le_bytes());
        out.extend_from_slice(&20_u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800_u16.to_le_bytes()); // UTF-8 filename flag
        out.extend_from_slice(&0_u16.to_le_bytes()); // method: store
        out.extend_from_slice(&mod_time.to_le_bytes());
        out.extend_from_slice(&mod_date.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes()); // compressed size
        out.extend_from_slice(&size.to_le_bytes()); // uncompressed size
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central directory header
        central_dir.extend_from_slice(&0x02014b50_u32.to_le_bytes());
        central_dir.extend_from_slice(&20_u16.to_le_bytes()); // version made by
        central_dir.extend_from_slice(&20_u16.to_le_bytes()); // version needed
        central_dir.extend_from_slice(&0x0800_u16.to_le_bytes()); // UTF-8 flag
        central_dir.extend_from_slice(&0_u16.to_le_bytes()); // method: store
        central_dir.extend_from_slice(&mod_time.to_le_bytes());
        central_dir.extend_from_slice(&mod_date.to_le_bytes());
        central_dir.extend_from_slice(&crc.to_le_bytes());
        central_dir.extend_from_slice(&size.to_le_bytes());
        central_dir.extend_from_slice(&size.to_le_bytes());
        central_dir.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central_dir.extend_from_slice(&0_u16.to_le_bytes()); // extra len
        central_dir.extend_from_slice(&0_u16.to_le_bytes()); // comment len
        central_dir.extend_from_slice(&0_u16.to_le_bytes()); // disk start
        central_dir.extend_from_slice(&0_u16.to_le_bytes()); // internal attrs
        central_dir.extend_from_slice(&0_u32.to_le_bytes()); // external attrs
        central_dir.extend_from_slice(&local_offset.to_le_bytes());
        central_dir.extend_from_slice(name_bytes);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central_dir.len() as u32;
    out.extend_from_slice(&central_dir);

    let count = entries.len() as u16;
    out.extend_from_slice(&0x06054b50_u32.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes()); // disk number
    out.extend_from_slice(&0_u16.to_le_bytes()); // cd start disk
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes()); // comment len

    out
}
