use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{
    api_events, api_reservations, billplz_webhooks, check_in_reversals, check_in_syncs, check_ins, hitpay_webhooks,
    scanner_manifests, stripe_webhooks, tier_unlocks, toyyibpay_webhooks, webhook_events,
};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.get("/events/{event}", api_events::show);
    route
        .post("/events/{event}/tier-unlocks", tier_unlocks::store)
        .middleware(Throttle::per_minute(20).bucket("tier_unlock"));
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
        .get("/events/{event}/scanner-manifest", scanner_manifests::show)
        .middleware(Throttle::per_minute(60).bucket("scanner_manifest"));
    route
        .post("/events/{event}/check-ins/sync", check_in_syncs::store)
        .middleware(Throttle::per_minute(60).bucket("check_in_sync"));
    route
        .post("/events/{event}/check-ins/undo", check_in_reversals::store)
        .middleware(Throttle::per_minute(60).bucket("check_in_undo"));
    route
        .post("/webhooks/stripe/checkout", stripe_webhooks::store)
        .middleware(Throttle::per_minute(60).bucket("webhooks"));
    route
        .post("/webhooks/toyyibpay/checkout", toyyibpay_webhooks::store)
        .middleware(Throttle::per_minute(60).bucket("webhooks"));
    route
        .post("/webhooks/billplz/checkout", billplz_webhooks::store)
        .middleware(Throttle::per_minute(60).bucket("webhooks"));
    route
        .post("/webhooks/hitpay/checkout", hitpay_webhooks::store)
        .middleware(Throttle::per_minute(60).bucket("webhooks"));
    route
        .post("/webhooks/{provider}", webhook_events::store)
        .middleware(Throttle::per_minute(60).bucket("webhooks"));
}
