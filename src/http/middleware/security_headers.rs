use laravel::http::{Next, Request, Response, middleware};

#[middleware]
pub async fn web_security_headers(request: Request, next: Next) -> Response {
    let response = next.run(request).await;

    response.with_headers([
        ("referrer-policy", "strict-origin-when-cross-origin"),
        ("cross-origin-opener-policy", "same-origin-allow-popups"),
        ("permissions-policy", "camera=(self), geolocation=(), microphone=()"),
        (
            "content-security-policy",
            "frame-ancestors 'self'; object-src 'none'; base-uri 'none'",
        ),
    ])
}
