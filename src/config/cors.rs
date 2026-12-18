use laravel::config::cors::{Allowed, Cors};
use laravel::config::{self, Env};
use laravel::time::ToSpan;

#[config::section]
fn cors(env: &Env) -> Cors {
    let app_url = env
        .get::<String>("APP_URL")
        .unwrap_or_else(|| "http://localhost:8000".to_owned());

    let origins: Vec<String> = env
        .get::<String>("CORS_ALLOWED_ORIGINS")
        .map(|raw| {
            raw.split(',')
                .map(|s| s.trim().trim_end_matches('/').to_owned())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .filter(|list: &Vec<String>| !list.is_empty())
        .unwrap_or_else(|| vec![app_url.trim_end_matches('/').to_owned()]);

    Cors {
        paths: vec!["api/*".to_owned()],
        methods: Allowed::only(["GET", "POST", "OPTIONS"]),
        origins: Allowed::only(origins),
        origin_patterns: Vec::new(),
        headers: Allowed::only(["Content-Type", "Accept", "X-Requested-With", "X-Scanner-Key"]),
        exposed_headers: Vec::new(),
        max_age: Some(0.seconds().into()),
        credentials: false,
    }
}
