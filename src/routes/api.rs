use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{api_events, api_reservations, check_ins, webhook_events};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.get("/events/{event}", api_events::show);
    route.post("/events/{event}/reserve", api_reservations::store);
    route.post("/events/{event}/check-in", check_ins::store);
    route.post("/webhooks/{provider}", webhook_events::store);
}
