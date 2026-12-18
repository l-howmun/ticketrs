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

    #[env("TICKET_ALLOW_REGISTRATION", default = true)]
    pub allow_registration: bool,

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
}

impl Ticketing {
    /// Sandbox payments are only permitted outside production when explicitly enabled.
    pub fn sandbox_enabled(&self) -> bool {
        self.enable_sandbox_payments && !laravel::config().app.env.is_production()
    }

    pub fn has_production_safe_signing_secret(&self) -> bool {
        let secret = self.signing_secret.trim();
        !secret.is_empty() && secret != DEV_SIGNING_SECRET && secret.len() >= 32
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
