use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Stripe {
    #[env("STRIPE_SECRET_KEY")]
    pub secret_key: Option<String>,

    #[env("STRIPE_WEBHOOK_SECRET")]
    pub webhook_secret: Option<String>,
}

impl Stripe {
    pub fn secret_key(&self) -> Option<&str> {
        self.secret_key.as_deref().map(str::trim).filter(|v| !v.is_empty())
    }

    pub fn webhook_secret(&self) -> Option<&str> {
        self.webhook_secret.as_deref().map(str::trim).filter(|v| !v.is_empty())
    }
}

#[derive(Debug, Clone, Section)]
pub struct Smtp {
    #[env("MAIL_HOST", default = "127.0.0.1")]
    pub host: String,

    #[env("MAIL_PORT", default = 587)]
    pub port: u16,

    #[env("MAIL_USERNAME")]
    pub username: Option<String>,

    #[env("MAIL_PASSWORD")]
    pub password: Option<String>,

    #[env("MAIL_ENCRYPTION", default = "starttls")]
    pub encryption: String,

    #[env("MAIL_TIMEOUT", default = 30)]
    pub timeout_seconds: u64,

    #[env("MAIL_EHLO_DOMAIN")]
    pub ehlo_domain: Option<String>,
}
