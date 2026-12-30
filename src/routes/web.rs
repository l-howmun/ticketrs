use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequirePassword};
use laravel::http::middleware::{Throttle, ValidateSignature};
use laravel::prelude::*;
use laravel::rate_limit::Limit;

use crate::http::handlers::{
    account, analytics_exports, attendee_exports, auth, billplz_checkouts, bulk_batch_imports, bulk_batch_invoices,
    bulk_batch_payments, bulk_batch_voids, bulk_batches, bulk_claims, check_ins, comp_orders, confirm_passwords,
    dashboard, dashboard_ticket_transfers, dashboard_tickets, email_verifications, event_addons, event_broadcasts,
    event_cover_images, event_duplications, event_embeds, event_members, event_payment_qrs, event_questions,
    event_series, event_sessions, events, hitpay_checkouts, locales, media, order_approvals, order_calendars,
    order_cancellations, order_invoices, order_payments, order_receipts, order_refund_resolutions,
    order_ticket_transfers, order_tickets, order_voids, orders, organizer_approvals, organizer_profiles, passwords,
    payment_qr_images, payment_settings, promo_codes, social, stripe_checkouts, ticket_calendars, ticket_check_ins,
    ticket_passes, ticket_recoveries, ticket_transfers, tier_unlocks, toyyibpay_checkouts, two_factor, waitlists,
    wallet_passes, web_manifests, webhook_deliveries, webhook_endpoints, webhook_tests,
};

pub fn routes(route: &mut Router) {
    // Public event browsing & frictionless guest ticket checkout
    route.get("/", events::index);
    route
        .post("/locale", locales::update)
        .middleware(Throttle::per_minute(30).bucket("locale"));
    route.get("/manifest.webmanifest", web_manifests::show);
    route.get("/o/{handle}", organizer_profiles::show);
    route.get("/events/{event}", events::show);
    route.get("/embed/events/{event}", event_embeds::show);
    route.get("/media/{folder}/{filename}", media::show);
    route.get("/claim/{token}", bulk_claims::show);
    route
        .post("/claim/{token}", bulk_claims::store)
        .middleware(Throttle::per_minute(15).bucket("bulk_claim"));
    route.get("/bulk-invoices/{bulk_batch:code}", bulk_batch_invoices::show);
    route.get("/bulk-invoices/{bulk_batch:code}/invoice.pdf", bulk_batch_invoices::pdf);
    route
        .post("/events/{event}/orders", orders::store)
        .middleware(Throttle::per_minute(15).bucket("reserve"));
    route
        .post("/events/{event}/waitlist", waitlists::store)
        .middleware(Throttle::per_minute(5).and(Limit::per_hour(15)).bucket("waitlist"));
    route
        .post("/events/{event}/promo-codes/preview", promo_codes::preview)
        .middleware(Throttle::per_minute(20).bucket("promo_preview"));
    route
        .post("/events/{event}/tier-unlocks", tier_unlocks::store)
        .middleware(Throttle::per_minute(20).bucket("tier_unlock"));
    route.get("/orders/{order}", orders::show);
    route.get("/orders/{order}/calendar.ics", order_calendars::show);
    route.get("/orders/{order}/invoice.pdf", order_invoices::show);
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
        .post("/orders/{order}/toyyibpay-checkout", toyyibpay_checkouts::store)
        .middleware(ValidateSignature)
        .middleware(Throttle::per_minute(10).bucket("toyyibpay_checkout"));
    route
        .post("/orders/{order}/billplz-checkout", billplz_checkouts::store)
        .middleware(ValidateSignature)
        .middleware(Throttle::per_minute(10).bucket("billplz_checkout"));
    route
        .post("/orders/{order}/hitpay-checkout", hitpay_checkouts::store)
        .middleware(ValidateSignature)
        .middleware(Throttle::per_minute(10).bucket("hitpay_checkout"));
    route
        .post("/orders/{order}/cancellations", order_cancellations::store)
        .middleware(ValidateSignature)
        .middleware(Throttle::per_minute(15).bucket("order_cancellations"));
    route
        .post("/orders/{order}/receipt", order_receipts::store)
        .middleware(ValidateSignature)
        .middleware(Throttle::per_minute(10).bucket("order_receipts"));
    route.get("/orders/{order}/receipt-image", order_receipts::show);
    route
        .put("/orders/{order}/tickets/{ticket:code}", order_tickets::update)
        .middleware(ValidateSignature)
        .middleware(Throttle::per_minute(15).bucket("ticket_update"));
    route
        .post(
            "/orders/{order}/tickets/{ticket:code}/transfers",
            order_ticket_transfers::store,
        )
        .middleware(ValidateSignature)
        .middleware(
            Throttle::per_minute(5)
                .and(Limit::per_hour(20))
                .bucket("ticket_transfer"),
        );

    route.get("/passes/{ticket:code}", ticket_passes::show);
    route.get("/passes/{ticket:code}/calendar.ics", ticket_calendars::show);
    route
        .get("/passes/{ticket:code}/apple-wallet.pkpass", wallet_passes::apple)
        .middleware(Throttle::per_minute(20).bucket("wallet_pass"));
    route
        .get("/passes/{ticket:code}/google-wallet", wallet_passes::google)
        .middleware(Throttle::per_minute(20).bucket("wallet_pass"));
    route
        .put("/passes/{ticket:code}", ticket_passes::update)
        .middleware(ValidateSignature)
        .middleware(Throttle::per_minute(15).bucket("ticket_update"));
    route
        .post("/passes/{ticket:code}/transfers", ticket_transfers::store)
        .middleware(ValidateSignature)
        .middleware(
            Throttle::per_minute(5)
                .and(Limit::per_hour(20))
                .bucket("ticket_transfer"),
        );

    // Door QR scanner page (accessible by organizer via EventPolicy OR volunteer via signed URL)
    route.get("/events/{event}/scanner", check_ins::index);

    // Guest-only auth & OAuth social login routes
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
        route.get("/two-factor-challenge", two_factor::show_challenge);
        route.post("/two-factor-challenge", two_factor::challenge);
        route.get("/register", auth::show_register);
        route
            .post("/register", auth::register)
            .middleware(Throttle::per_minute(5).and(Limit::per_hour(20)).bucket("register"));
        route.get("/forgot-password", passwords::show_forgot_password);
        route.post("/forgot-password", passwords::send_reset_link).middleware(
            Throttle::per_minute(5)
                .and(Limit::per_hour(20))
                .bucket("forgot_password"),
        );
        route.get("/reset-password/{token}", passwords::show_reset_password);
        route.post("/reset-password", passwords::reset_password).middleware(
            Throttle::per_minute(5)
                .and(Limit::per_hour(20))
                .bucket("reset_password"),
        );
        route.get("/auth/{provider}/redirect", social::redirect);
        route.get("/auth/{provider}/callback", social::callback);
    });

    // Authenticated organizer routes
    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);
        route.get("/confirm-password", confirm_passwords::show);
        route
            .post("/confirm-password", confirm_passwords::store)
            .middleware(Throttle::per_minute(5).bucket("confirm_password"));
        route.get("/verify-email", email_verifications::notice);
        route
            .post("/verify-email", email_verifications::resend)
            .middleware(Throttle::per_minute(6).bucket("verification-resend"));
        route
            .get("/verify-email/{id}/{hash}", email_verifications::verify)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));
        route.middleware(RequirePassword::default()).group(|route| {
            route.get("/dashboard/account/two-factor", two_factor::show);
            route.post("/dashboard/account/two-factor", two_factor::enable);
            route.post("/dashboard/account/two-factor/confirm", two_factor::confirm);
            route.post(
                "/dashboard/account/two-factor/recovery-codes",
                two_factor::regenerate_recovery_codes,
            );
            route.delete("/dashboard/account/two-factor", two_factor::disable);
        });
        route.get("/dashboard", dashboard::index);
        route
            .post(
                "/dashboard/admin/organizers/{organizer}/approval",
                organizer_approvals::store,
            )
            .middleware(Throttle::per_minute(30).bucket("organizer_approval"));
        route.get("/dashboard/account", account::edit);
        route
            .put("/dashboard/account/profile", account::update_profile)
            .middleware(Throttle::per_minute(15).bucket("account_profile"));
        route
            .put("/dashboard/account/password", account::update_password)
            .middleware(Throttle::per_minute(10).bucket("account_password"));
        route.get("/dashboard/events/{event}", dashboard::show);
        route.get("/dashboard/events/{event}/edit", events::edit);
        route.put("/dashboard/events/{event}", events::update);
        route.delete("/dashboard/events/{event}", events::destroy);
        route.post("/dashboard/events/{event}/members", event_members::store);
        route.patch(
            "/dashboard/events/{event}/members/{event_member}",
            event_members::update,
        );
        route.delete(
            "/dashboard/events/{event}/members/{event_member}",
            event_members::destroy,
        );
        route.post("/dashboard/events/{event}/cover-image", event_cover_images::store);
        route.delete("/dashboard/events/{event}/cover-image", event_cover_images::destroy);
        route.post("/dashboard/events/{event}/payment-qr", event_payment_qrs::store);
        route.delete("/dashboard/events/{event}/payment-qr", event_payment_qrs::destroy);
        route.put("/dashboard/payment-settings", payment_settings::update);
        route.post("/dashboard/payment-settings/qr", payment_qr_images::store);
        route.delete("/dashboard/payment-settings/qr", payment_qr_images::destroy);
        route.post("/dashboard/events/{event}/duplicate", event_duplications::store);
        route
            .post("/dashboard/events/{event}/series", event_series::store)
            .middleware(Throttle::per_minute(10).bucket("event_series"));
        route.post("/dashboard/events/{event}/questions", event_questions::store);
        route.put(
            "/dashboard/events/{event}/questions/{question}",
            event_questions::update,
        );
        route.delete(
            "/dashboard/events/{event}/questions/{question}",
            event_questions::destroy,
        );
        route.post("/dashboard/events/{event}/addons", event_addons::store);
        route.put("/dashboard/events/{event}/addons/{event_addon}", event_addons::update);
        route.delete("/dashboard/events/{event}/addons/{event_addon}", event_addons::destroy);
        route.post("/dashboard/events/{event}/sessions", event_sessions::store);
        route.put(
            "/dashboard/events/{event}/sessions/{event_session}",
            event_sessions::update,
        );
        route.delete(
            "/dashboard/events/{event}/sessions/{event_session}",
            event_sessions::destroy,
        );
        route.post("/dashboard/events/{event}/promo-codes", promo_codes::store);
        route.put(
            "/dashboard/events/{event}/promo-codes/{promo_code}",
            promo_codes::update,
        );
        route.delete(
            "/dashboard/events/{event}/promo-codes/{promo_code}",
            promo_codes::destroy,
        );
        route.post("/dashboard/orders/{order}/approve", order_approvals::store);
        route.post("/dashboard/orders/{order}/void", order_voids::store);
        route.post(
            "/dashboard/orders/{order}/refund-resolved",
            order_refund_resolutions::store,
        );
        route.post("/dashboard/events/{event}/comp-orders", comp_orders::store);
        route.post("/dashboard/events/{event}/bulk-batches", bulk_batches::store);
        route.put(
            "/dashboard/events/{event}/bulk-batches/{bulk_batch}",
            bulk_batches::update,
        );
        route.post(
            "/dashboard/events/{event}/bulk-batches/{bulk_batch}/mark-paid",
            bulk_batch_payments::store,
        );
        route.post(
            "/dashboard/events/{event}/bulk-batches/{bulk_batch}/void",
            bulk_batch_voids::store,
        );
        route.post(
            "/dashboard/events/{event}/bulk-batches/{bulk_batch}/import",
            bulk_batch_imports::store,
        );
        route
            .post("/dashboard/events/{event}/waitlist/notify", waitlists::notify)
            .middleware(Throttle::per_minute(5).bucket("waitlist_notify"));
        route
            .post("/dashboard/events/{event}/broadcasts", event_broadcasts::store)
            .middleware(Throttle::per_hour(5).bucket("event_broadcasts"));
        route.post("/dashboard/events/{event}/webhooks", webhook_endpoints::store);
        route.put(
            "/dashboard/events/{event}/webhooks/{endpoint}",
            webhook_endpoints::update,
        );
        route.delete(
            "/dashboard/events/{event}/webhooks/{endpoint}",
            webhook_endpoints::destroy,
        );
        route
            .post(
                "/dashboard/events/{event}/webhooks/{endpoint}/test",
                webhook_tests::store,
            )
            .middleware(Throttle::per_minute(10).bucket("webhook_test"));
        route
            .post(
                "/dashboard/events/{event}/webhook-deliveries/{delivery}/redeliver",
                webhook_deliveries::store,
            )
            .middleware(Throttle::per_minute(15).bucket("webhook_redeliver"));
        route.put("/dashboard/events/{event}/tickets/{ticket}", dashboard_tickets::update);
        route.post(
            "/dashboard/events/{event}/tickets/{ticket}/transfers",
            dashboard_ticket_transfers::store,
        );
        route.delete(
            "/dashboard/events/{event}/tickets/{ticket}/check-in",
            ticket_check_ins::destroy,
        );
        route.get("/dashboard/events/{event}/attendees.csv", attendee_exports::show);
        route.get("/dashboard/events/{event}/orders.csv", analytics_exports::orders);
        route.get("/dashboard/events/{event}/check-ins.csv", analytics_exports::check_ins);
        route.get("/dashboard/reports/events.csv", analytics_exports::portfolio);

        route.get("/events/create", events::create);
        route.post("/events", events::store);
    });

    route.fallback(async || laravel::abort(404));
}
