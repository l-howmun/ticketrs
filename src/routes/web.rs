use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{Throttle, ValidateSignature};
use laravel::prelude::*;
use laravel::rate_limit::Limit;

use crate::http::handlers::{
    attendee_exports, auth, check_ins, dashboard, event_cover_images, event_duplications, event_payment_qrs, events,
    media, order_approvals, order_calendars, order_cancellations, order_payments, orders, payment_qr_images,
    payment_settings, social, stripe_checkouts, ticket_recoveries,
};

pub fn routes(route: &mut Router) {
    // Public event browsing & frictionless guest ticket checkout
    route.get("/", events::index);
    route.get("/events/{event}", events::show);
    route.get("/media/{folder}/{filename}", media::show);
    route
        .post("/events/{event}/orders", orders::store)
        .middleware(Throttle::per_minute(15).bucket("reserve"));
    route.get("/orders/{order}", orders::show);
    route.get("/orders/{order}/calendar.ics", order_calendars::show);
    route.get("/tickets/recover", ticket_recoveries::create);
    route.post("/tickets/recover", ticket_recoveries::store).middleware(
        Throttle::per_minute(3)
            .and(Limit::per_hour(15))
            .bucket("ticket_recovery"),
    );
    route
        .post("/orders/{order}/payments", order_payments::store)
        .middleware(ValidateSignature)
        .middleware(Throttle::per_minute(10).bucket("order_payments"));
    route
        .post("/orders/{order}/stripe-checkout", stripe_checkouts::store)
        .middleware(ValidateSignature)
        .middleware(Throttle::per_minute(10).bucket("stripe_checkout"));
    route
        .post("/orders/{order}/cancellations", order_cancellations::store)
        .middleware(ValidateSignature)
        .middleware(Throttle::per_minute(15).bucket("order_cancellations"));

    // Door QR scanner page (accessible by organizer via EventPolicy OR volunteer via signed URL)
    route.get("/events/{event}/scanner", check_ins::index);

    // Guest-only auth & OAuth social login routes
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
        route.get("/register", auth::show_register);
        route
            .post("/register", auth::register)
            .middleware(Throttle::per_minute(5).and(Limit::per_hour(20)).bucket("register"));
        route.get("/auth/{provider}/redirect", social::redirect);
        route.get("/auth/{provider}/callback", social::callback);
    });

    // Authenticated organizer routes
    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);
        route.get("/dashboard", dashboard::index);
        route.get("/dashboard/events/{event}", dashboard::show);
        route.get("/dashboard/events/{event}/edit", events::edit);
        route.put("/dashboard/events/{event}", events::update);
        route.delete("/dashboard/events/{event}", events::destroy);
        route.post("/dashboard/events/{event}/cover-image", event_cover_images::store);
        route.delete("/dashboard/events/{event}/cover-image", event_cover_images::destroy);
        route.post("/dashboard/events/{event}/payment-qr", event_payment_qrs::store);
        route.delete("/dashboard/events/{event}/payment-qr", event_payment_qrs::destroy);
        route.put("/dashboard/payment-settings", payment_settings::update);
        route.post("/dashboard/payment-settings/qr", payment_qr_images::store);
        route.delete("/dashboard/payment-settings/qr", payment_qr_images::destroy);
        route.post("/dashboard/events/{event}/duplicate", event_duplications::store);
        route.post("/dashboard/orders/{order}/approve", order_approvals::store);
        route.get("/dashboard/events/{event}/attendees.csv", attendee_exports::show);

        route.get("/events/create", events::create);
        route.post("/events", events::store);
    });

    route.fallback(async || laravel::abort(404));
}
