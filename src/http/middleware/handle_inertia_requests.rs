use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::ticketing::{SocialProviders, Ticketing};
use crate::models::User;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let config = laravel::config();
        let ticketing = config.section::<Ticketing>();
        let social = config.section::<SocialProviders>();

        Ok(props! {
            name => config.app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            auth => json!({
                "user": user.map(|u| json!({
                    "id": u.id,
                    "name": u.name,
                    "email": u.email,
                    "avatar": u.avatar,
                    "is_admin": u.is_admin,
                    "provider": u.provider,
                })),
            }),
            site => json!({
                "name": config.app.name,
                "tagline": ticketing.tagline,
                "defaultCurrency": ticketing.default_currency,
                "defaultLocale": ticketing.default_locale,
                "defaultTimezone": ticketing.default_timezone,
                "allowRegistration": ticketing.allow_registration,
                "sandboxEnabled": ticketing.enable_sandbox_payments,
                "socialProviders": social.enabled(),
            }),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}
