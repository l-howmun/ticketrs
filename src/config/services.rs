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
pub struct ToyyibPay {
    #[env("TOYYIBPAY_SECRET_KEY")]
    pub secret_key: Option<String>,

    #[env("TOYYIBPAY_CATEGORY_CODE")]
    pub category_code: Option<String>,

    #[env("TOYYIBPAY_SANDBOX", default = false)]
    pub sandbox: bool,
}

impl ToyyibPay {
    pub fn secret_key(&self) -> Option<&str> {
        self.secret_key.as_deref().map(str::trim).filter(|v| !v.is_empty())
    }

    pub fn category_code(&self) -> Option<&str> {
        self.category_code.as_deref().map(str::trim).filter(|v| !v.is_empty())
    }
}

#[derive(Debug, Clone, Section)]
pub struct Billplz {
    #[env("BILLPLZ_API_KEY")]
    pub api_key: Option<String>,

    #[env("BILLPLZ_COLLECTION_ID")]
    pub collection_id: Option<String>,

    #[env("BILLPLZ_X_SIGNATURE_KEY")]
    pub x_signature_key: Option<String>,

    #[env("BILLPLZ_SANDBOX", default = false)]
    pub sandbox: bool,
}

impl Billplz {
    pub fn api_key(&self) -> Option<&str> {
        self.api_key.as_deref().map(str::trim).filter(|v| !v.is_empty())
    }

    pub fn collection_id(&self) -> Option<&str> {
        self.collection_id.as_deref().map(str::trim).filter(|v| !v.is_empty())
    }

    pub fn x_signature_key(&self) -> Option<&str> {
        self.x_signature_key.as_deref().map(str::trim).filter(|v| !v.is_empty())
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
