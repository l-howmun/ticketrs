use laravel::inertia::{self, Props, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use crate::config::ticketing::{SocialProviders, Ticketing};
use crate::models::User;
use crate::support::{custom_domains, i18n};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let config = laravel::config();
        let ticketing = config.section::<Ticketing>();
        let social = config.section::<SocialProviders>();
        let active_locale = lang::locale();
        let html_lang = i18n::html_lang(&active_locale);
        let intl_locale = i18n::intl_locale(&active_locale, &ticketing.default_locale);
        let available_locales = i18n::available_locales();
        let messages = i18n::frontend_messages(&active_locale, &config.app.fallback_locale);
        let domain_organizer = custom_domains::resolve_organizer(request, ticketing).await?;
        let custom_domain = domain_organizer.map(|organizer| {
            let brand_color = organizer.normalized_brand_color();
            json!({
                "host": organizer.organizer_custom_domain,
                "organizerName": organizer.name,
                "organizerHandle": organizer.organizer_handle,
                "brandColor": brand_color,
            })
        });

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
                    "organizer_handle": u.organizer_handle,
                    "is_approved_organizer": u.is_approved_organizer,
                    "can_publish_events": u.can_publish_events(ticketing),
                })),
            }),
            site => json!({
                "name": config.app.name,
                "tagline": ticketing.tagline,
                "defaultCurrency": ticketing.default_currency,
                "defaultLocale": ticketing.default_locale,
                "defaultTimezone": ticketing.default_timezone,
                "defaultCity": ticketing.default_city,
                "brandColor": ticketing.normalized_brand_color(),
                "showPoweredBy": ticketing.show_powered_by,
                "allowRegistration": ticketing.allow_registration,
                "requireOrganizerApproval": ticketing.require_organizer_approval,
                "sandboxEnabled": ticketing.sandbox_enabled(),
                "socialProviders": social.enabled(),
                "customDomain": custom_domain,
            }),
            i18n => json!({
                "locale": active_locale,
                "htmlLang": html_lang,
                "intlLocale": intl_locale,
                "availableLocales": available_locales,
                "messages": messages,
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
