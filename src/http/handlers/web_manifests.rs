use laravel::config::Section;
use laravel::http::header;
use laravel::prelude::*;
use serde_json::json;

use crate::config::ticketing::Ticketing;

pub async fn show(ticketing: Section<Ticketing>) -> impl IntoResponse {
    let config = laravel::config();
    let name = config.app.name.clone();
    let short_name: String = name.chars().take(12).collect();
    let description = ticketing.tagline.clone();
    let theme_color = ticketing
        .normalized_brand_color()
        .unwrap_or_else(|| "#09090b".to_owned());

    (
        [
            (
                header::CONTENT_TYPE,
                "application/manifest+json; charset=utf-8".to_owned(),
            ),
            (header::CACHE_CONTROL, "public, max-age=3600".to_owned()),
        ],
        serde_json::to_string(&json!({
            "name": name,
            "short_name": short_name,
            "description": description,
            "start_url": "/",
            "scope": "/",
            "display": "standalone",
            "background_color": "#09090b",
            "theme_color": theme_color,
            "icons": [
                {
                    "src": "/favicon.svg",
                    "sizes": "any",
                    "type": "image/svg+xml",
                    "purpose": "any"
                },
                {
                    "src": "/brand/logo-mark.svg",
                    "sizes": "any",
                    "type": "image/svg+xml",
                    "purpose": "maskable"
                }
            ]
        }))
        .expect("manifest JSON serializes cleanly"),
    )
}
