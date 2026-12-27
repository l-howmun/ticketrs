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
pub struct HitPay {
    #[env("HITPAY_API_KEY")]
    pub api_key: Option<String>,

    #[env("HITPAY_WEBHOOK_SALT")]
    pub webhook_salt: Option<String>,

    #[env("HITPAY_SANDBOX", default = false)]
    pub sandbox: bool,
}

impl HitPay {
    pub fn api_key(&self) -> Option<&str> {
        self.api_key.as_deref().map(str::trim).filter(|v| !v.is_empty())
    }

    pub fn webhook_salt(&self) -> Option<&str> {
        self.webhook_salt.as_deref().map(str::trim).filter(|v| !v.is_empty())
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

#[derive(Debug, Clone, Section)]
pub struct AppleWallet {
    #[env("APPLE_WALLET_PASS_TYPE_ID")]
    pub pass_type_id: Option<String>,

    #[env("APPLE_WALLET_TEAM_ID")]
    pub team_id: Option<String>,

    #[env("APPLE_WALLET_ORGANIZATION_NAME")]
    pub organization_name: Option<String>,

    #[env("APPLE_WALLET_CERT_PEM")]
    pub cert_pem: Option<String>,

    #[env("APPLE_WALLET_CERT_PATH")]
    pub cert_path: Option<String>,

    #[env("APPLE_WALLET_KEY_PEM")]
    pub key_pem: Option<String>,

    #[env("APPLE_WALLET_KEY_PATH")]
    pub key_path: Option<String>,

    #[env("APPLE_WALLET_WWDR_CERT_PEM")]
    pub wwdr_cert_pem: Option<String>,

    #[env("APPLE_WALLET_WWDR_CERT_PATH")]
    pub wwdr_cert_path: Option<String>,
}

impl AppleWallet {
    pub fn pass_type_id(&self) -> Option<&str> {
        non_empty(self.pass_type_id.as_deref())
    }

    pub fn team_id(&self) -> Option<&str> {
        non_empty(self.team_id.as_deref())
    }

    pub fn organization_name(&self) -> Option<&str> {
        non_empty(self.organization_name.as_deref())
    }

    pub fn has_cert_source(&self) -> bool {
        non_empty(self.cert_pem.as_deref()).is_some() || non_empty(self.cert_path.as_deref()).is_some()
    }

    pub fn has_key_source(&self) -> bool {
        non_empty(self.key_pem.as_deref()).is_some() || non_empty(self.key_path.as_deref()).is_some()
    }

    pub fn has_wwdr_source(&self) -> bool {
        non_empty(self.wwdr_cert_pem.as_deref()).is_some() || non_empty(self.wwdr_cert_path.as_deref()).is_some()
    }

    pub fn is_configured(&self) -> bool {
        self.pass_type_id().is_some()
            && self.team_id().is_some()
            && self.has_cert_source()
            && self.has_key_source()
            && self.has_wwdr_source()
    }

    pub fn is_partially_configured(&self) -> bool {
        let any_set = self.pass_type_id().is_some()
            || self.team_id().is_some()
            || self.has_cert_source()
            || self.has_key_source()
            || self.has_wwdr_source();
        any_set && !self.is_configured()
    }

    pub fn load_cert_pem(&self) -> std::io::Result<Option<String>> {
        load_pem_source(self.cert_pem.as_deref(), self.cert_path.as_deref())
    }

    pub fn load_key_pem(&self) -> std::io::Result<Option<String>> {
        load_pem_source(self.key_pem.as_deref(), self.key_path.as_deref())
    }

    pub fn load_wwdr_cert_pem(&self) -> std::io::Result<Option<String>> {
        load_pem_source(self.wwdr_cert_pem.as_deref(), self.wwdr_cert_path.as_deref())
    }
}

#[derive(Debug, Clone, Section)]
pub struct GoogleWallet {
    #[env("GOOGLE_WALLET_ISSUER_ID")]
    pub issuer_id: Option<String>,

    #[env("GOOGLE_WALLET_SERVICE_ACCOUNT_EMAIL")]
    pub service_account_email: Option<String>,

    #[env("GOOGLE_WALLET_PRIVATE_KEY")]
    pub private_key: Option<String>,

    #[env("GOOGLE_WALLET_SERVICE_ACCOUNT_JSON_PATH")]
    pub service_account_json_path: Option<String>,

    #[env("GOOGLE_WALLET_CLASS_SUFFIX")]
    pub class_suffix: Option<String>,
}

impl GoogleWallet {
    pub fn issuer_id(&self) -> Option<&str> {
        non_empty(self.issuer_id.as_deref())
    }

    pub fn class_suffix(&self) -> Option<&str> {
        non_empty(self.class_suffix.as_deref())
    }

    pub fn has_credentials_source(&self) -> bool {
        (non_empty(self.service_account_email.as_deref()).is_some() && non_empty(self.private_key.as_deref()).is_some())
            || non_empty(self.service_account_json_path.as_deref()).is_some()
    }

    pub fn is_configured(&self) -> bool {
        self.issuer_id().is_some() && self.has_credentials_source()
    }

    pub fn is_partially_configured(&self) -> bool {
        let any_set = self.issuer_id().is_some()
            || non_empty(self.service_account_email.as_deref()).is_some()
            || non_empty(self.private_key.as_deref()).is_some()
            || non_empty(self.service_account_json_path.as_deref()).is_some();
        any_set && !self.is_configured()
    }

    pub fn load_service_account(&self) -> Result<Option<(String, String)>, String> {
        if let (Some(email), Some(key)) = (
            non_empty(self.service_account_email.as_deref()),
            non_empty(self.private_key.as_deref()),
        ) {
            return Ok(Some((email.to_owned(), normalize_inline_pem(key))));
        }

        if let Some(path) = non_empty(self.service_account_json_path.as_deref()) {
            let contents = std::fs::read_to_string(path)
                .map_err(|err| format!("Failed to read GOOGLE_WALLET_SERVICE_ACCOUNT_JSON_PATH `{path}`: {err}"))?;
            let parsed: serde_json::Value = serde_json::from_str(&contents)
                .map_err(|err| format!("Invalid JSON in GOOGLE_WALLET_SERVICE_ACCOUNT_JSON_PATH: {err}"))?;
            let email = parsed
                .get("client_email")
                .and_then(|value| value.as_str())
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| "Google service account JSON is missing `client_email`.".to_owned())?;
            let private_key = parsed
                .get("private_key")
                .and_then(|value| value.as_str())
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| "Google service account JSON is missing `private_key`.".to_owned())?;
            return Ok(Some((email.to_owned(), normalize_inline_pem(private_key))));
        }

        Ok(None)
    }
}

fn non_empty(raw: Option<&str>) -> Option<&str> {
    raw.map(str::trim).filter(|value| !value.is_empty())
}

fn normalize_inline_pem(raw: &str) -> String {
    raw.trim().replace("\\n", "\n")
}

fn load_pem_source(inline: Option<&str>, path: Option<&str>) -> std::io::Result<Option<String>> {
    if let Some(value) = non_empty(inline) {
        return Ok(Some(normalize_inline_pem(value)));
    }
    if let Some(file_path) = non_empty(path) {
        let contents = std::fs::read_to_string(file_path)?;
        return Ok(Some(normalize_inline_pem(&contents)));
    }
    Ok(None)
}
