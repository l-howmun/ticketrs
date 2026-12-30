use laravel::http::{Next, Request, Response, middleware};

#[middleware]
pub async fn web_security_headers(request: Request, next: Next) -> Response {
    let is_embed = request.path().starts_with("/embed/");
    let response = next.run(request).await;

    let mut response = response.with_headers([
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "strict-origin-when-cross-origin"),
        ("cross-origin-opener-policy", "same-origin-allow-popups"),
        ("permissions-policy", "camera=(self), geolocation=(), microphone=()"),
    ]);

    if is_embed {
        response = response.with_headers([("content-security-policy", "object-src 'none'; base-uri 'none'")]);
    } else {
        response = response.with_headers([
            ("x-frame-options", "SAMEORIGIN"),
            (
                "content-security-policy",
                "frame-ancestors 'self'; object-src 'none'; base-uri 'none'",
            ),
        ]);
    }

    response
}
