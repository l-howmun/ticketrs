use laravel::http::Request;

use crate::config::ticketing::Ticketing;
use crate::models::{Event, User};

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

pub async fn resolve_organizer(request: &Request, ticketing: &Ticketing) -> laravel::Result<Option<User>> {
    let host = request_host(request);
    if host.is_empty() || host.eq_ignore_ascii_case(&app_host()) {
        return Ok(None);
    }

    let Some(organizer) = User::first_where(User::organizer_custom_domain.eq(host.as_str())).await? else {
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
    if let Some(domain_owner) = resolve_organizer(request, ticketing).await?
        && event.user_id != Some(domain_owner.id)
    {
        return Err(laravel::abort(404));
    }

    Ok(())
}
