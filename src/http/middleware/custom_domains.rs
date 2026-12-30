use laravel::config::Section;
use laravel::http::{Next, Request, Response, middleware};

use crate::config::ticketing::Ticketing;
use crate::support::custom_domains;

#[middleware]
pub async fn trust_organizer_hosts(
    ticketing: Section<Ticketing>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let config = laravel::config();
    if matches!(config.app.env.as_str(), "local" | "testing") {
        return Ok(next.run(request).await);
    }

    let host = custom_domains::request_host(&request);
    if custom_domains::is_app_host_or_subdomain(&host, &config.app.url) {
        return Ok(next.run(request).await);
    }

    if custom_domains::resolve_domain_owner(&request, &ticketing)
        .await?
        .is_some()
    {
        return Ok(next.run(request).await);
    }

    Err(laravel::abort_with(400, "Bad request."))
}
