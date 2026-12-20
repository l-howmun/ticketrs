use std::collections::HashSet;
use std::time::Duration;

use laravel::mail::{Email, SentMessage, Transport};
use lettre::address::{Address, Envelope};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::extension::ClientId;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

use crate::config::services::Smtp;

pub struct SmtpTransport {
    transport: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpTransport {
    pub fn new(config: Smtp) -> laravel::Result<Self> {
        let host = config.host.trim();
        if host.is_empty() {
            return Err(laravel::Error::new(
                500,
                std::io::Error::new(std::io::ErrorKind::InvalidInput, "MAIL_HOST cannot be empty"),
            ));
        }

        let encryption = config.encryption.trim().to_ascii_lowercase();
        let mut builder = match encryption.as_str() {
            "starttls" => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
                .map_err(|error| laravel::Error::new(500, error))?,
            "tls" | "smtps" => {
                AsyncSmtpTransport::<Tokio1Executor>::relay(host).map_err(|error| laravel::Error::new(500, error))?
            }
            "none" | "plain" | "" => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host),
            other => {
                return Err(laravel::Error::new(
                    500,
                    std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        format!("Unsupported MAIL_ENCRYPTION `{other}` (expected starttls, tls, or none)"),
                    ),
                ));
            }
        }
        .port(config.port)
        .timeout(Some(Duration::from_secs(config.timeout_seconds.max(1))));

        if let Some(domain) = config
            .ehlo_domain
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            builder = builder.hello_name(ClientId::Domain(domain.to_owned()));
        }

        let username = config.username.as_deref().map(str::trim).unwrap_or_default();
        // Preserve intentional leading/trailing whitespace in SMTP passwords.
        let password = config.password.as_deref().unwrap_or_default();
        if !username.is_empty() || !password.is_empty() {
            builder = builder.credentials(Credentials::new(username.to_owned(), password.to_owned()));
        }

        Ok(Self {
            transport: builder.build(),
        })
    }
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let from: Address = email
            .from()
            .email()
            .parse()
            .map_err(|error| laravel::Error::new(500, error))?;

        let mut seen = HashSet::new();
        let mut recipients = Vec::with_capacity(email.to().len() + email.cc().len() + email.bcc().len());
        for addr in email.to().iter().chain(email.cc()).chain(email.bcc()) {
            let key = addr.email().to_ascii_lowercase();
            if !seen.insert(key) {
                continue;
            }
            let parsed: Address = addr.email().parse().map_err(|error| laravel::Error::new(500, error))?;
            recipients.push(parsed);
        }

        let envelope = Envelope::new(Some(from), recipients).map_err(|error| laravel::Error::new(500, error))?;
        let raw = email.to_mime().await?;

        self.transport
            .send_raw(&envelope, &raw)
            .await
            .map_err(|error| laravel::Error::new(500, error))?;

        Ok(SentMessage::new(email.id()))
    }
}
