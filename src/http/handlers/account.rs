use laravel::auth::social::Provider;
use laravel::auth::{Authenticated, EmailVerification, MustVerifyEmail};
use laravel::config::Section;
use laravel::db;
use laravel::hash::{self, Password};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use crate::config::ticketing::Ticketing;
use crate::models::User;
use crate::support::custom_domains;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProfileInput {
    #[validate(required, max_length(120))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(160))]
    pub email: String,
    #[validate(max_length(40))]
    pub organizer_handle: Option<String>,
    #[validate(max_length(500))]
    pub organizer_bio: Option<String>,
    #[validate(max_length(255))]
    pub organizer_website: Option<String>,
    #[validate(max_length(32))]
    pub organizer_brand_color: Option<String>,
    #[validate(max_length(160))]
    pub billing_entity_name: Option<String>,
    #[validate(max_length(80))]
    pub billing_tax_id: Option<String>,
    #[validate(max_length(500))]
    pub billing_address: Option<String>,
    #[validate(max_length(20))]
    pub invoice_prefix: Option<String>,
    #[validate(max_length(253))]
    pub organizer_custom_domain: Option<String>,
    pub current_password: Option<Password>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePasswordInput {
    pub current_password: Option<Password>,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

pub async fn edit(Authenticated(user): Authenticated<User>, ticketing: Section<Ticketing>) -> Page {
    let can_publish_events = user.can_publish_events(&ticketing);
    let organizer_brand_color = user.normalized_brand_color();
    let primary_host = custom_domains::app_host();
    inertia::render(
        "Dashboard/Account",
        props! {
            profile => json!({
                "name": user.name,
                "email": user.email,
                "emailVerified": user.has_verified_email(),
                "twoFactorEnabled": user.has_two_factor(),
                "hasPassword": user.password.is_some(),
                "provider": user.provider,
                "isAdmin": user.is_admin,
                "organizerHandle": user.organizer_handle,
                "organizerBio": user.organizer_bio,
                "organizerWebsite": user.organizer_website,
                "organizerBrandColor": organizer_brand_color,
                "billingEntityName": user.billing_entity_name,
                "billingTaxId": user.billing_tax_id,
                "billingAddress": user.billing_address,
                "invoicePrefix": user.invoice_prefix,
                "organizerCustomDomain": user.organizer_custom_domain,
                "isApprovedOrganizer": user.is_approved_organizer,
                "canPublishEvents": can_publish_events,
            }),
            primaryHost => primary_host,
        },
    )
}

pub async fn update_profile(
    Authenticated(mut user): Authenticated<User>,
    verification: EmailVerification<User>,
    Valid(form): Valid<UpdateProfileInput>,
) -> laravel::Result<Redirect> {
    let email = form.email.trim().to_lowercase();
    let email_changed = email != user.email.to_lowercase();
    let previous_domain = user.organizer_custom_domain.clone();

    let organizer_handle = match form
        .organizer_handle
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => match User::normalize_handle(raw) {
            Ok(normalized) => Some(normalized),
            Err(message) => invalid!(organizer_handle => message),
        },
        None => None,
    };

    let organizer_bio = form
        .organizer_bio
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);

    let organizer_website = match form
        .organizer_website
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => match User::normalize_website(raw) {
            Ok(normalized) => Some(normalized),
            Err(message) => invalid!(organizer_website => message),
        },
        None => None,
    };

    let organizer_brand_color = match form
        .organizer_brand_color
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => match User::normalize_brand_color(raw) {
            Ok(normalized) => Some(normalized),
            Err(message) => invalid!(organizer_brand_color => message),
        },
        None => None,
    };

    let billing_entity_name = form
        .billing_entity_name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);

    let billing_tax_id = form
        .billing_tax_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);

    let billing_address = form
        .billing_address
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);

    let invoice_prefix = match form
        .invoice_prefix
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => match User::normalize_invoice_prefix(raw) {
            Ok(normalized) => Some(normalized),
            Err(message) => invalid!(invoice_prefix => message),
        },
        None => None,
    };

    let app_url = laravel::config().app.url.clone();
    let organizer_custom_domain = match form
        .organizer_custom_domain
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => match User::normalize_custom_domain(raw, &app_url) {
            Ok(normalized) => Some(normalized),
            Err(message) => invalid!(organizer_custom_domain => message),
        },
        None => None,
    };

    if organizer_custom_domain.is_some() && organizer_handle.is_none() {
        invalid!(organizer_custom_domain => "Set a public organizer handle before connecting a custom domain.");
    }
    if let Some(ref handle) = organizer_handle {
        let taken = User::query()
            .filter(User::organizer_handle.eq(handle.as_str()) & User::id.ne(user.id))
            .exists()
            .await?;
        if taken {
            invalid!(organizer_handle => "That organizer handle is already taken.");
        }
    }

    if let Some(ref domain) = organizer_custom_domain {
        let taken = User::query()
            .filter(User::organizer_custom_domain.eq(domain.as_str()) & User::id.ne(user.id))
            .exists()
            .await?;
        if taken {
            invalid!(organizer_custom_domain => "That custom domain is already connected to another organizer.");
        }
    }

    if email_changed {
        let Some(ref existing_hash) = user.password else {
            invalid!(email => "Set a password below before changing your email address.");
        };

        let Some(ref provided) = form.current_password else {
            invalid!(current_password => "Enter your current password to change your email address.");
        };

        if !hash::check(provided, existing_hash).await {
            invalid!(current_password => "Your current password is incorrect.");
        }

        let email_taken = User::query()
            .filter(User::email.eq(&email) & User::id.ne(user.id))
            .exists()
            .await?;

        if email_taken {
            invalid!(email => "This email address is already in use.");
        }

        // Unlink OAuth identity on email change so a stale provider link cannot hijack a future verified owner.
        let result = update!(user {
            name: &form.name,
            email: &email,
            organizer_handle: organizer_handle.clone(),
            organizer_bio: organizer_bio.clone(),
            organizer_website: organizer_website.clone(),
            organizer_brand_color: organizer_brand_color.clone(),
            billing_entity_name: billing_entity_name.clone(),
            billing_tax_id: billing_tax_id.clone(),
            billing_address: billing_address.clone(),
            invoice_prefix: invoice_prefix.clone(),
            organizer_custom_domain: organizer_custom_domain.clone(),
            email_verified_at: None::<Timestamp>,
            provider: None::<Provider>,
            provider_id: None::<String>,
        })
        .await;

        if let Err(err) = result {
            if db::is_unique_violation(&err) {
                let message = err.to_string().to_lowercase();
                if message.contains("organizer_custom_domain") {
                    invalid!(organizer_custom_domain => "That custom domain is already connected to another organizer.");
                }
                if message.contains("organizer_handle") {
                    invalid!(organizer_handle => "That organizer handle is already taken.");
                }
                invalid!(email => "This email address is already in use.");
            }
            return Err(err);
        }
    } else {
        let result = update!(user {
            name: &form.name,
            organizer_handle: organizer_handle.clone(),
            organizer_bio: organizer_bio.clone(),
            organizer_website: organizer_website.clone(),
            organizer_brand_color: organizer_brand_color.clone(),
            billing_entity_name: billing_entity_name.clone(),
            billing_tax_id: billing_tax_id.clone(),
            billing_address: billing_address.clone(),
            invoice_prefix: invoice_prefix.clone(),
            organizer_custom_domain: organizer_custom_domain.clone(),
        })
        .await;

        if let Err(err) = result {
            if db::is_unique_violation(&err) {
                let message = err.to_string().to_lowercase();
                if message.contains("organizer_custom_domain") {
                    invalid!(organizer_custom_domain => "That custom domain is already connected to another organizer.");
                }
                invalid!(organizer_handle => "That organizer handle is already taken.");
            }
            return Err(err);
        }
    }

    custom_domains::forget_domain(previous_domain.as_deref()).await;
    custom_domains::forget_domain(organizer_custom_domain.as_deref()).await;

    if email_changed {
        verification.send_link(&user).await?;
        inertia::flash(
            "toast",
            "Account profile updated. Check your new email address to verify it.",
        )?;
    } else {
        inertia::flash("toast", "Account profile updated.")?;
    }

    Ok(redirect!(edit))
}

pub async fn update_password(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdatePasswordInput>,
) -> laravel::Result<Redirect> {
    if let Some(ref existing_hash) = user.password {
        let Some(ref provided) = form.current_password else {
            invalid!(current_password => "Enter your current password.");
        };

        if !hash::check(provided, existing_hash).await {
            invalid!(current_password => "Your current password is incorrect.");
        }
    }

    update!(user {
        password: &form.password,
    })
    .await?;

    inertia::flash("toast", "Password updated.")?;

    Ok(redirect!(edit))
}
