use laravel::auth::social::Provider;
use laravel::auth::{Authenticatable, MustVerifyEmail, RememberToken, TwoFactorCredentials};
use laravel::crypt::Encrypted;
use laravel::hash::PasswordHash;
use laravel::http::client::reqwest;
use laravel::mail::Address;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::config::ticketing::{Ticketing, normalize_hex_color};

const RESERVED_ORGANIZER_HANDLES: &[&str] = &[
    "admin",
    "api",
    "auth",
    "dashboard",
    "events",
    "forgot-password",
    "locale",
    "login",
    "logout",
    "manifest.webmanifest",
    "media",
    "o",
    "orders",
    "passes",
    "register",
    "reset-password",
    "settings",
    "tickets",
    "up",
    "webhooks",
];

#[model]
#[derive(Authenticatable, MustVerifyEmail)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: Option<PasswordHash>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[serde(skip)]
    pub two_factor: Option<Encrypted<TwoFactorCredentials>>,
    pub provider: Option<Provider>,
    pub provider_id: Option<String>,
    pub avatar: Option<String>,
    #[default]
    pub is_admin: bool,
    pub organizer_handle: Option<String>,
    pub organizer_bio: Option<String>,
    pub organizer_website: Option<String>,
    pub organizer_brand_color: Option<String>,
    pub organizer_custom_domain: Option<String>,
    #[default]
    pub is_approved_organizer: bool,
    #[default]
    pub default_payment_provider: String,
    pub payment_instructions: Option<String>,
    pub payment_qr_path: Option<String>,
    #[serde(skip)]
    pub payment_gateway_secret: Option<Encrypted<String>>,
    #[serde(skip)]
    pub stripe_secret_key: Option<Encrypted<String>>,
    #[serde(skip)]
    pub stripe_webhook_secret: Option<Encrypted<String>>,
    #[serde(skip)]
    pub toyyibpay_secret_key: Option<Encrypted<String>>,
    pub toyyibpay_category_code: Option<String>,
    #[default]
    pub toyyibpay_sandbox: bool,
    #[serde(skip)]
    pub billplz_api_key: Option<Encrypted<String>>,
    pub billplz_collection_id: Option<String>,
    #[serde(skip)]
    pub billplz_x_signature_key: Option<Encrypted<String>>,
    #[default]
    pub billplz_sandbox: bool,
    #[serde(skip)]
    pub hitpay_api_key: Option<Encrypted<String>>,
    #[serde(skip)]
    pub hitpay_webhook_salt: Option<Encrypted<String>>,
    #[default]
    pub hitpay_sandbox: bool,
    pub billing_entity_name: Option<String>,
    pub billing_tax_id: Option<String>,
    pub billing_address: Option<String>,
    pub invoice_prefix: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl User {
    pub fn can_publish_events(&self, ticketing: &Ticketing) -> bool {
        self.is_admin || !ticketing.require_organizer_approval || self.is_approved_organizer
    }

    pub fn normalize_handle(raw: &str) -> Result<String, &'static str> {
        let handle = raw.trim().to_ascii_lowercase();
        if !(3..=40).contains(&handle.len()) {
            return Err("Organizer handle must be between 3 and 40 characters.");
        }
        if !handle
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        {
            return Err("Organizer handle may only contain lowercase letters, numbers, and hyphens.");
        }
        if handle.starts_with('-') || handle.ends_with('-') {
            return Err("Organizer handle must start and end with a letter or number.");
        }
        if handle.contains("--") {
            return Err("Organizer handle cannot contain consecutive hyphens.");
        }
        if RESERVED_ORGANIZER_HANDLES.contains(&handle.as_str()) {
            return Err("That organizer handle is reserved. Please choose another.");
        }

        Ok(handle)
    }

    pub fn normalize_website(raw: &str) -> Result<String, &'static str> {
        let trimmed = raw.trim();
        if trimmed.len() > 255 {
            return Err("Website URL must be 255 characters or fewer.");
        }
        let parsed = reqwest::Url::parse(trimmed).map_err(|_| "Enter a valid HTTPS website URL.")?;
        if parsed.scheme() != "https" || parsed.host_str().is_none() {
            return Err("Website URL must start with https:// and include a valid host.");
        }
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return Err("Website URL must not include embedded credentials.");
        }

        Ok(parsed.to_string())
    }

    pub fn normalized_brand_color(&self) -> Option<String> {
        self.organizer_brand_color.as_deref().and_then(normalize_hex_color)
    }

    pub fn normalize_brand_color(raw: &str) -> Result<String, &'static str> {
        normalize_hex_color(raw).ok_or("Brand accent color must be a 6-digit hex color like #10b981.")
    }

    pub fn normalize_invoice_prefix(raw: &str) -> Result<String, &'static str> {
        let prefix = raw.trim().to_ascii_uppercase();
        if !(2..=12).contains(&prefix.len()) {
            return Err("Invoice prefix must be between 2 and 12 characters.");
        }
        if !prefix
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'-')
        {
            return Err("Invoice prefix may only contain letters, numbers, and hyphens.");
        }
        if prefix.starts_with('-') || prefix.ends_with('-') {
            return Err("Invoice prefix must start and end with a letter or number.");
        }
        Ok(prefix)
    }

    pub fn normalize_custom_domain(raw: &str, app_url: &str) -> Result<String, &'static str> {
        let trimmed = raw.trim();
        let domain = trimmed.strip_suffix('.').unwrap_or(trimmed).to_ascii_lowercase();

        if domain.is_empty() {
            return Err("Enter a valid domain name such as tickets.example.org.");
        }
        if !(4..=253).contains(&domain.len()) {
            return Err("Custom domain must be between 4 and 253 characters.");
        }
        if domain.contains("://")
            || domain
                .bytes()
                .any(|b| b.is_ascii_whitespace() || matches!(b, b'/' | b'?' | b'#' | b':' | b'@' | b'[' | b']'))
        {
            return Err("Enter only the hostname (no https://, path, port, or spaces).");
        }
        if domain.parse::<std::net::IpAddr>().is_ok() {
            return Err("Custom domain cannot be an IP address.");
        }
        if domain == "localhost"
            || domain.ends_with(".localhost")
            || domain.ends_with(".local")
            || domain.ends_with(".internal")
        {
            return Err("Local and internal hostnames cannot be used as custom domains.");
        }

        let labels: Vec<&str> = domain.split('.').collect();
        if labels.len() < 2 {
            return Err("Custom domain must include a valid domain and TLD (e.g. tickets.example.org).");
        }
        for label in &labels {
            if label.is_empty() || label.len() > 63 {
                return Err("Each label in the custom domain must be between 1 and 63 characters.");
            }
            if !label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            {
                return Err("Custom domain may only contain lowercase letters, numbers, hyphens, and dots.");
            }
            if label.starts_with('-') || label.ends_with('-') {
                return Err("Custom domain labels cannot start or end with a hyphen.");
            }
        }
        let tld = labels[labels.len() - 1];
        if tld.len() < 2 || !tld.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err("Custom domain must end with a valid top-level domain.");
        }

        let primary_host = crate::support::custom_domains::host_of_url(app_url);
        if !primary_host.is_empty() && domain.eq_ignore_ascii_case(&primary_host) {
            return Err("The primary hub domain cannot be assigned to an individual organizer.");
        }

        Ok(domain)
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
            two_factor: None::<Encrypted<TwoFactorCredentials>>,
            provider: None::<Provider>,
            provider_id: None::<String>,
            avatar: None::<String>,
            is_admin: false,
            organizer_handle: None::<String>,
            organizer_bio: None::<String>,
            organizer_website: None::<String>,
            organizer_brand_color: None::<String>,
            organizer_custom_domain: None::<String>,
            is_approved_organizer: true,
            default_payment_provider: "manual_qr".to_owned(),
            payment_instructions: None::<String>,
            payment_qr_path: None::<String>,
            payment_gateway_secret: None::<String>,
            stripe_secret_key: None::<String>,
            stripe_webhook_secret: None::<String>,
            toyyibpay_secret_key: None::<String>,
            toyyibpay_category_code: None::<String>,
            toyyibpay_sandbox: false,
            billplz_api_key: None::<String>,
            billplz_collection_id: None::<String>,
            billplz_x_signature_key: None::<String>,
            billplz_sandbox: false,
            hitpay_api_key: None::<String>,
            hitpay_webhook_salt: None::<String>,
            hitpay_sandbox: false,
            billing_entity_name: None::<String>,
            billing_tax_id: None::<String>,
            billing_address: None::<String>,
            invoice_prefix: None::<String>,
        })
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.is_admin(true))
    }

    pub fn pending_approval(self) -> Self {
        self.state(|user, _| user.is_approved_organizer(false))
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
