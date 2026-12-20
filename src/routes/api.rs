use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{api_events, api_reservations, check_ins, stripe_webhooks, webhook_events};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.get("/events/{event}", api_events::show);
    route
        .post("/events/{event}/reserve", api_reservations::store)
        .middleware(Throttle::per_minute(15).bucket("reserve"));
    route
        .post("/events/{event}/check-in", check_ins::store)
        .middleware(Throttle::per_minute(120).bucket("check_in"));
    route
        .post("/events/{event}/attendees/lookup", check_ins::lookup)
        .middleware(Throttle::per_minute(120).bucket("check_in_lookup"));
    route
        .post("/webhooks/stripe/checkout", stripe_webhooks::store)
        .middleware(Throttle::per_minute(60).bucket("webhooks"));
    route
        .post("/webhooks/{provider}", webhook_events::store)
        .middleware(Throttle::per_minute(60).bucket("webhooks"));
}
