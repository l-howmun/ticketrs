use laravel::http::{Next, Request, Response, middleware};
use laravel::lang;

use crate::support::i18n;

#[middleware]
pub async fn localize(request: Request, next: Next) -> Response {
    lang::set_locale(i18n::resolve_request_locale(&request));

    next.run(request).await
}
