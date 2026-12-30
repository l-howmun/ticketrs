use laravel::cache;
use laravel::http::Request;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::config::ticketing::Ticketing;
use crate::models::{Event, User};

const DOMAIN_CACHE_PREFIX: &str = "custom_domain:";
const POSITIVE_TTL_MINUTES: i64 = 5;
const NEGATIVE_TTL_MINUTES: i64 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CachedDomainOwner {
    pub id: i64,
    pub organizer_handle: Option<String>,
    pub is_admin: bool,
    pub is_approved_organizer: bool,
}

impl CachedDomainOwner {
    pub fn can_publish(&self, ticketing: &Ticketing) -> bool {
        self.is_admin || !ticketing.require_organizer_approval || self.is_approved_organizer
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
enum CachedDomainEntry {
    Found(CachedDomainOwner),
    Missing,
}

pub fn cache_key(host: &str) -> String {
    format!(
        "{DOMAIN_CACHE_PREFIX}{}",
        host.trim().trim_end_matches('.').to_ascii_lowercase()
    )
}

pub async fn forget_domain(host: Option<&str>) {
    let Some(raw) = host.map(str::trim).filter(|value| !value.is_empty()) else {
        return;
    };
    let key = cache_key(raw);
    if let Err(error) = cache::forget(&key).await {
        tracing::warn!(host = %raw, error = %error, "Failed to invalidate custom domain cache entry");
    }
}

pub fn host_of_url(raw: &str) -> String {
    let trimmed = raw.trim();
    let authority = trimmed.split_once("://").map_or(trimmed, |(_, rest)| rest);
    let authority = authority.split(['/', '?', '#']).next().unwrap_or_default();

    let host = authority.strip_prefix('[').map_or_else(
        || authority.split(':').next().unwrap_or_default(),
        |rest| {
            rest.split_once(']')
                .map_or(authority, |(ip, _)| &authority[..ip.len() + 2])
        },
    );

    host.trim().trim_end_matches('.').to_ascii_lowercase()
}

pub fn app_host() -> String {
    host_of_url(&laravel::config().app.url)
}

pub fn request_host(request: &Request) -> String {
    request.host().trim().trim_end_matches('.').to_ascii_lowercase()
}

pub fn is_app_host_or_subdomain(host: &str, app_url: &str) -> bool {
    let parent = host_of_url(app_url);
    if parent.is_empty() || host.is_empty() {
        return false;
    }

    host.eq_ignore_ascii_case(&parent) || is_subdomain(host, &parent)
}

fn is_subdomain(host: &str, parent: &str) -> bool {
    let Some(prefix_len) = host.len().checked_sub(parent.len()) else {
        return false;
    };
    let bytes = host.as_bytes();
    prefix_len >= 2 && bytes[prefix_len - 1] == b'.' && bytes[prefix_len..].eq_ignore_ascii_case(parent.as_bytes())
}

pub async fn resolve_domain_owner(
    request: &Request,
    ticketing: &Ticketing,
) -> laravel::Result<Option<CachedDomainOwner>> {
    let host = request_host(request);
    if host.is_empty() || host.eq_ignore_ascii_case(&app_host()) {
        return Ok(None);
    }

    let key = cache_key(&host);
    let memo = cache::memo()?;
    let entry = match memo.get::<CachedDomainEntry>(&key).await? {
        Some(cached) => cached,
        None => {
            let loaded = match User::first_where(User::organizer_custom_domain.eq(host.as_str())).await? {
                Some(user) => CachedDomainEntry::Found(CachedDomainOwner {
                    id: user.id,
                    organizer_handle: user.organizer_handle,
                    is_admin: user.is_admin,
                    is_approved_organizer: user.is_approved_organizer,
                }),
                None => CachedDomainEntry::Missing,
            };
            let ttl = match loaded {
                CachedDomainEntry::Found(_) => POSITIVE_TTL_MINUTES.minutes(),
                CachedDomainEntry::Missing => NEGATIVE_TTL_MINUTES.minutes(),
            };
            cache::put(&key, &loaded, ttl).await?;
            loaded
        }
    };

    let CachedDomainEntry::Found(owner) = entry else {
        return Ok(None);
    };
    if owner.organizer_handle.is_none() || !owner.can_publish(ticketing) {
        return Ok(None);
    }

    Ok(Some(owner))
}

pub async fn resolve_organizer(request: &Request, ticketing: &Ticketing) -> laravel::Result<Option<User>> {
    let Some(owner) = resolve_domain_owner(request, ticketing).await? else {
        return Ok(None);
    };

    let Some(organizer) = User::find(owner.id).await? else {
        forget_domain(Some(&request_host(request))).await;
        return Ok(None);
    };
    if organizer.organizer_handle.is_none() || !organizer.can_publish_events(ticketing) {
        return Ok(None);
    }

    Ok(Some(organizer))
}

pub async fn ensure_event_matches_request_host(
    request: &Request,
    event: &Event,
    ticketing: &Ticketing,
) -> laravel::Result<()> {
    if let Some(domain_owner) = resolve_domain_owner(request, ticketing).await?
        && event.user_id != Some(domain_owner.id)
    {
        return Err(laravel::abort(404));
    }

    Ok(())
}
