use laravel::foundation::ApplicationBuilder;
use laravel::head::{Head, Icon, ImageType, OgImage, OgType, TwitterCard};
use laravel::validation::PasswordRule;
use laravel::{Application, inertia, model};

use crate::config::ticketing::Ticketing;
use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_services(|app| {
            app.instance(PasswordRule::min(12).letters().mixed_case().numbers().symbols());
        })
        .with_head(|head, config| {
            let ticketing = config.section::<Ticketing>();
            head.defaults(
                Head::new()
                    .description(&ticketing.tagline)
                    .canonical()
                    .theme_color("#09090b")
                    .icon(Icon::new("/favicon.svg").mime(ImageType::Svg))
                    .og_type(OgType::Website)
                    .og_site_name(&config.app.name)
                    .og_image(
                        OgImage::new("/brand/social-preview.png")
                            .alt(format!("{} — {}", config.app.name, ticketing.tagline))
                            .size(1280, 640),
                    )
                    .twitter_card(TwitterCard::SummaryLargeImage),
            );
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            let proxies: Vec<&str> = config
                .section::<Ticketing>()
                .trusted_proxies
                .iter()
                .map(|proxy| proxy.trim())
                .filter(|proxy| !proxy.is_empty())
                .collect();

            if !proxies.is_empty() {
                middleware.trust_proxies(proxies);
            }

            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
