use std::fs;

use app::http::handlers::{orders, ticket_passes};
use app::mail::{EventReminderMail, OrderConfirmation, TicketRecovery};
use app::models::{Event, Order, OrderStatus, Ticket, TicketTier};
use app::support::i18n::LOCALE_COOKIE;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{mail, url, workflow};
use serde_json::Value;

fn malay_app() -> Application {
    app::testing::configure().with_env("APP_LOCALE", "ms").create()
}

#[laravel::test]
async fn accept_language_negotiates_locale_sets_html_lang_and_shares_translations(
    app: Application,
) -> laravel::Result<()> {
    {
        let en_res = app.get("/").await;
        en_res.assert_ok();
        assert!(en_res.text().contains("<html lang=\"en\""));
        let page = en_res.assert_inertia();
        let i18n = page.prop("i18n").expect("i18n prop");
        assert_eq!(i18n["locale"], json!("en"));
        assert_eq!(i18n["htmlLang"], json!("en"));
        assert_eq!(i18n["intlLocale"], json!("en-MY"));
        assert_eq!(i18n["messages"], json!({}));
        let available = i18n["availableLocales"].as_array().expect("availableLocales array");
        assert!(available.iter().any(|item| item["code"] == json!("en")));
        assert!(available.iter().any(|item| item["code"] == json!("ms")));
    }

    {
        let ms_res = app.get("/").header("accept-language", "ms-MY,ms;q=0.9,en;q=0.8").await;
        ms_res.assert_ok();
        assert!(ms_res.text().contains("<html lang=\"ms\""));
        let page = ms_res.assert_inertia();
        let i18n = page.prop("i18n").expect("i18n prop");
        assert_eq!(i18n["locale"], json!("ms"));
        assert_eq!(i18n["htmlLang"], json!("ms"));
        assert_eq!(i18n["intlLocale"], json!("ms-MY"));
        assert_eq!(i18n["messages"]["Upcoming Events"], json!("Acara Akan Datang"));
        assert_eq!(i18n["messages"]["FREE"], json!("PERCUMA"));
    }

    Ok(())
}

#[laravel::test]
async fn locale_switcher_sets_encrypted_cookie_overrides_header_and_preserves_signed_routes(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let _mail = mail::fake();

    // Unsupported locale is rejected cleanly.
    app.post("/locale")
        .json(json!({ "locale": "xx-unknown" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["locale"]);

    // Switching to ms sets the encrypted locale cookie and overrides Accept-Language: en-US.
    let switched_ms = app.post("/locale").form([("locale", "ms")]).await;
    switched_ms.assert_redirect();
    switched_ms.assert_cookie(LOCALE_COOKIE, "ms");

    {
        let res = app
            .get("/")
            .with_cookies_from(&switched_ms)
            .header("accept-language", "en-US,en;q=0.9")
            .await;
        res.assert_ok();
        assert!(res.text().contains("<html lang=\"ms\""));
        assert_eq!(
            res.assert_inertia().prop("i18n").and_then(|v| v.get("locale")),
            Some(&json!("ms"))
        );
    }

    // Switching back to en overrides Accept-Language: ms-MY.
    let switched_en = app
        .post("/locale")
        .with_cookies_from(&switched_ms)
        .form([("locale", "en")])
        .await;
    switched_en.assert_redirect();
    switched_en.assert_cookie(LOCALE_COOKIE, "en");

    {
        let res = app
            .get("/")
            .with_cookies_from(&switched_en)
            .header("accept-language", "ms-MY,ms;q=0.9")
            .await;
        res.assert_ok();
        assert!(res.text().contains("<html lang=\"en\""));
        assert_eq!(
            res.assert_inertia().prop("i18n").and_then(|v| v.get("locale")),
            Some(&json!("en"))
        );
    }

    // Signed order & pass URLs stay valid when rendered in ms via cookie.
    let event = create!(Event::factory() {
        title: "Signed Locale Event".to_owned(),
        is_free: true,
        payment_provider: "free".to_owned(),
        published: true,
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        price_sen: 0,
        capacity: 10,
        remaining: 10,
    })
    .await?;
    app.post(format!("/events/{}/orders", event.slug))
        .with_cookies_from(&switched_ms)
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Farah",
            "buyer_email": "farah@example.my",
            "quantity": 1,
        }))
        .await
        .assert_redirect();

    let order = Order::first_where(Order::event_id.eq(event.id))
        .await?
        .expect("order created");
    let ticket = Ticket::first_where(Ticket::order_id.eq(order.id))
        .await?
        .expect("ticket issued");

    {
        let order_res = app
            .get(url::signed_route(orders::show, &order)?)
            .with_cookies_from(&switched_ms)
            .await;
        order_res.assert_ok();
        assert_eq!(
            order_res.assert_inertia().prop("i18n").and_then(|v| v.get("locale")),
            Some(&json!("ms"))
        );
    }

    {
        let pass_res = app
            .get(url::signed_route(ticket_passes::show, &ticket.code)?)
            .with_cookies_from(&switched_ms)
            .await;
        pass_res.assert_ok();
        assert_eq!(
            pass_res.assert_inertia().prop("i18n").and_then(|v| v.get("locale")),
            Some(&json!("ms"))
        );
    }

    Ok(())
}

#[laravel::test(app = malay_app)]
async fn app_locale_ms_localizes_order_confirmation_recovery_and_reminder_emails(
    app: Application,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let mail = mail::fake();

    let event = create!(Event::factory() {
        title: "Simposium Rust MY".to_owned(),
        is_free: true,
        payment_provider: "free".to_owned(),
        published: true,
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "RSVP".to_owned(),
        price_sen: 0,
        capacity: 20,
        remaining: 20,
    })
    .await?;

    app.post(format!("/events/{}/orders", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Aiman",
            "buyer_email": "aiman@example.my",
            "quantity": 1,
        }))
        .await
        .assert_redirect();

    let order = Order::query()
        .with(Order::event)
        .filter(Order::event_id.eq(event.id))
        .first()
        .await?
        .expect("order created");
    assert_eq!(order.status, OrderStatus::Paid);

    let tickets = Ticket::query().filter(Ticket::order_id.eq(order.id)).get().await?;

    // Order confirmation email sent inline on free RSVP is localized in ms.
    let sent = mail.sent::<OrderConfirmation>().into_iter().next().expect("sent mail");
    assert!(sent.subject().starts_with("Tiket anda untuk Simposium Rust MY"));
    let confirmation_html = sent.html().expect("confirmation html");
    assert!(confirmation_html.contains("Anda akan menghadiri Simposium Rust MY"));
    assert!(confirmation_html.contains("Buka Pas QR Anda"));

    // Recovery email rendered under APP_LOCALE=ms.
    let recovery = mail::render(TicketRecovery::for_orders(
        "aiman@example.my".to_owned(),
        std::slice::from_ref(&order),
    )?)?;
    assert!(recovery.subject().starts_with("Pas "));
    assert!(recovery.subject().ends_with(" anda"));
    assert!(
        recovery
            .html()
            .is_some_and(|html| html.contains("Buka Pas QR") && html.contains("1 tiket"))
    );

    // Pre-event reminder email rendered under APP_LOCALE=ms.
    let mut orders_by_id = std::collections::HashMap::new();
    orders_by_id.insert(order.id, order);
    let reminder = mail::render(EventReminderMail::for_recipient(
        &event,
        &tickets,
        &orders_by_id,
        "aiman@example.my",
    )?)?;
    assert_eq!(
        reminder.subject(),
        "Peringatan: Simposium Rust MY akan bermula tidak lama lagi"
    );
    assert!(
        reminder
            .html()
            .is_some_and(|html| html.contains("Peringatan: Simposium Rust MY akan bermula tidak lama lagi"))
    );

    Ok(())
}

#[test]
fn lang_json_catalogs_are_valid_json_objects_with_non_empty_ms_translations() {
    let en_raw = fs::read_to_string("lang/en.json").expect("read lang/en.json");
    let en: Value = serde_json::from_str(&en_raw).expect("valid lang/en.json");
    assert!(en.is_object());

    let ms_raw = fs::read_to_string("lang/ms.json").expect("read lang/ms.json");
    let ms: Value = serde_json::from_str(&ms_raw).expect("valid lang/ms.json");
    let map = ms.as_object().expect("ms.json object");

    for key in [
        "Your tickets for {event_title} ({order_reference})",
        "Your pass for {event_title} ({ticket_code})",
        "Your {app_name} passes",
        "Tickets are available again for {event_title}",
        "Reminder: {event_title} starts soon",
        "Upcoming Events",
        "Get Tickets",
        "FREE",
        "Find my ticket",
        "Paid & Issued",
    ] {
        let value = map.get(key).and_then(Value::as_str).unwrap_or("");
        assert!(!value.trim().is_empty(), "missing or empty ms translation for: {key}");
    }
}
