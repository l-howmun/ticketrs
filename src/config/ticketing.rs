use laravel::config::Section;

pub const DEV_SIGNING_SECRET: &str = "ticketrs-dev-signing-secret-change-in-production";

#[derive(Clone, Section)]
pub struct Ticketing {
    #[env("TICKET_TAGLINE", default = "Fast, self-hosted event ticketing with zero oversells.")]
    pub tagline: String,

    #[env("TICKET_DEFAULT_CURRENCY", default = "MYR")]
    pub default_currency: String,

    #[env("TICKET_DEFAULT_LOCALE", default = "en-MY")]
    pub default_locale: String,

    #[env("TICKET_DEFAULT_TIMEZONE", default = "Asia/Kuala_Lumpur")]
    pub default_timezone: String,

    #[env("TICKET_DEFAULT_CITY", default = "")]
    pub default_city: String,

    #[env("TICKET_BRAND_COLOR")]
    pub brand_color: Option<String>,

    #[env("TICKET_SHOW_POWERED_BY", default = true)]
    pub show_powered_by: bool,

    /// Colon-separated TrueType font path(s) used for Unicode PDF receipts and invoices.
    #[env("TICKET_PDF_FONT_PATH")]
    pub pdf_font_path: Option<String>,

    #[env("TICKET_ALLOW_REGISTRATION", default = true)]
    pub allow_registration: bool,

    /// When true, newly registered non-admin organizers must be approved before publishing events or appearing on `/o/{handle}`.
    #[env("TICKET_REQUIRE_ORGANIZER_APPROVAL", default = false)]
    pub require_organizer_approval: bool,

    #[env("TICKET_ENABLE_SANDBOX_PAYMENTS", default = false)]
    pub enable_sandbox_payments: bool,

    #[env(
        "TICKET_SIGNING_SECRET",
        default = "ticketrs-dev-signing-secret-change-in-production"
    )]
    pub signing_secret: String,

    #[env("TICKET_HOLD_SECONDS", default = 600)]
    pub hold_seconds: i64,

    #[env("TICKET_WEBHOOK_SECRET")]
    pub webhook_secret: Option<String>,

    #[env("TICKET_SCANNER_API_KEY")]
    pub scanner_api_key: Option<String>,

    /// Accept only HMAC-signed webhooks (`X-Webhook-Signature`), never the plain `X-Webhook-Secret` header.
    #[env("TICKET_WEBHOOK_REQUIRE_SIGNATURE", default = false)]
    pub webhook_require_signature: bool,

    /// Promote the very first account to admin. Prefer `users:make-admin` on public instances.
    #[env("TICKET_FIRST_USER_IS_ADMIN", default = false)]
    pub first_user_is_admin: bool,

    /// Unpaid holds one IP address may keep open per event at once (0 disables the cap).
    #[env("TICKET_MAX_ACTIVE_HOLDS_PER_IP", default = 4)]
    pub max_active_holds_per_ip: u64,

    /// Free orders one email address may claim per event (0 disables the cap).
    #[env("TICKET_MAX_FREE_ORDERS_PER_EMAIL", default = 1)]
    pub max_free_orders_per_email: u64,

    /// Free orders one IP address may claim per event (0 disables the cap).
    #[env("TICKET_MAX_FREE_ORDERS_PER_IP", default = 5)]
    pub max_free_orders_per_ip: u64,

    /// Reverse proxies or load balancers allowed to set `X-Forwarded-*` (IPs, CIDRs, or `*`).
    #[env("TRUSTED_PROXIES", separator = ",")]
    pub trusted_proxies: Vec<String>,

    /// Supervise an embedded `queue:work` process inside `serve` for zero-config single-container hosting.
    /// Set to `false` when running dedicated worker replicas or multiple web instances.
    #[env("TICKET_EMBEDDED_WORKER", default = true)]
    pub embedded_worker: bool,

    /// Supervise `schedule:work` alongside the embedded worker (only active when `embedded_worker` is `true`).
    /// Set to `false` when an external cron invokes `schedule:run`.
    #[env("TICKET_EMBEDDED_SCHEDULER", default = true)]
    pub embedded_scheduler: bool,

    /// Seconds the embedded queue worker sleeps when the queue is empty (`queue:work --sleep`).
    #[env("TICKET_WORKER_SLEEP", default = 3)]
    pub worker_sleep: u64,

    /// Concurrent jobs processed by the embedded queue worker (`queue:work --concurrency`, minimum 1).
    #[env("TICKET_WORKER_CONCURRENCY", default = 1)]
    pub worker_concurrency: u16,
}

/// Shortest webhook secret accepted, so secrets can't be guessed through the webhook endpoint.
pub const MIN_WEBHOOK_SECRET_LENGTH: usize = 32;

impl Ticketing {
    /// Sandbox payments are only permitted outside production when explicitly enabled.
    pub fn sandbox_enabled(&self) -> bool {
        self.enable_sandbox_payments && !laravel::config().app.env.is_production()
    }

    pub fn has_production_safe_signing_secret(&self) -> bool {
        let secret = self.signing_secret.trim();
        !secret.is_empty() && secret != DEV_SIGNING_SECRET && secret.len() >= 32
    }

    pub fn embedded_scheduler_enabled(&self) -> bool {
        self.embedded_worker && self.embedded_scheduler
    }

    pub fn effective_worker_concurrency(&self) -> u16 {
        self.worker_concurrency.max(1)
    }

    pub fn normalized_brand_color(&self) -> Option<String> {
        self.brand_color.as_deref().and_then(normalize_hex_color)
    }
}

pub fn normalize_hex_color(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(format!("#{}", hex.to_ascii_lowercase()))
    } else {
        None
    }
}

#[derive(Clone, Section)]
pub struct SocialProviders {
    #[env("GOOGLE_CLIENT_ID")]
    pub google_client_id: Option<String>,
    #[env("GOOGLE_CLIENT_SECRET")]
    pub google_client_secret: Option<String>,

    #[env("GITHUB_CLIENT_ID")]
    pub github_client_id: Option<String>,
    #[env("GITHUB_CLIENT_SECRET")]
    pub github_client_secret: Option<String>,

    #[env("MICROSOFT_CLIENT_ID")]
    pub microsoft_client_id: Option<String>,
    #[env("MICROSOFT_CLIENT_SECRET")]
    pub microsoft_client_secret: Option<String>,
}

impl SocialProviders {
    pub fn enabled(&self) -> Vec<&'static str> {
        let mut providers = Vec::new();

        if has_pair(&self.google_client_id, &self.google_client_secret) {
            providers.push("google");
        }
        if has_pair(&self.github_client_id, &self.github_client_secret) {
            providers.push("github");
        }
        if has_pair(&self.microsoft_client_id, &self.microsoft_client_secret) {
            providers.push("microsoft");
        }

        providers
    }
}

fn has_pair(id: &Option<String>, secret: &Option<String>) -> bool {
    id.as_deref().is_some_and(|v| !v.trim().is_empty()) && secret.as_deref().is_some_and(|v| !v.trim().is_empty())
}
