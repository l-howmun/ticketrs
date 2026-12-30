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

fn id_app() -> Application {
    app::testing::configure().with_env("APP_LOCALE", "id").create()
}

fn zh_app() -> Application {
    app::testing::configure().with_env("APP_LOCALE", "zh").create()
}

fn th_app() -> Application {
    app::testing::configure().with_env("APP_LOCALE", "th").create()
}

fn vi_app() -> Application {
    app::testing::configure().with_env("APP_LOCALE", "vi").create()
}

fn extract_placeholders(text: &str) -> std::collections::BTreeSet<String> {
    let mut found = std::collections::BTreeSet::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '{'
            && let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == '}')
        {
            let name: String = chars[i + 1..i + 1 + rel_end].iter().collect();
            if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                found.insert(format!("{{{name}}}"));
                i += rel_end + 2;
                continue;
            }
        }

        if chars[i] == ':' && i + 1 < chars.len() && chars[i + 1].is_ascii_alphabetic() {
            let prev_is_word = i > 0 && (chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '_');
            if !prev_is_word {
                let mut end = i + 1;
                while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '_') {
                    end += 1;
                }
                let name: String = chars[i + 1..end].iter().collect();
                found.insert(format!(":{name}"));
                i = end;
                continue;
            }
        }

        i += 1;
    }

    found
}

#[laravel::test]
async fn community_locales_order_labels_header_negotiation_and_cookie_switching(
    app: Application,
) -> laravel::Result<()> {
    let en_res = app.get("/").await;
    en_res.assert_ok();
    let available = en_res
        .assert_inertia()
        .prop("i18n")
        .and_then(|v| v.get("availableLocales"))
        .and_then(Value::as_array)
        .cloned()
        .expect("availableLocales array");

    let pairs: Vec<(String, String)> = available
        .iter()
        .map(|item| {
            (
                item["code"].as_str().unwrap_or("").to_owned(),
                item["label"].as_str().unwrap_or("").to_owned(),
            )
        })
        .collect();
    assert_eq!(
        pairs,
        vec![
            ("en".to_owned(), "English".to_owned()),
            ("ms".to_owned(), "Bahasa Melayu".to_owned()),
            ("id".to_owned(), "Bahasa Indonesia".to_owned()),
            ("zh".to_owned(), "中文".to_owned()),
            ("th".to_owned(), "ไทย".to_owned()),
            ("vi".to_owned(), "Tiếng Việt".to_owned()),
        ]
    );

    for (accept_lang, expected_code, expected_upcoming) in [
        ("id-ID,id;q=0.9,en;q=0.8", "id", "Acara Mendatang"),
        ("zh-CN,zh;q=0.9,en;q=0.8", "zh", "近期活动"),
        ("th-TH,th;q=0.9,en;q=0.8", "th", "งานที่กำลังจะมาถึง"),
        ("vi-VN,vi;q=0.9,en;q=0.8", "vi", "Sự kiện sắp tới"),
    ] {
        let res = app.get("/").header("accept-language", accept_lang).await;
        res.assert_ok();
        assert!(res.text().contains(&format!("<html lang=\"{expected_code}\"")));
        let i18n = res.assert_inertia().prop("i18n").cloned().expect("i18n prop");
        assert_eq!(i18n["locale"], json!(expected_code));
        assert_eq!(i18n["htmlLang"], json!(expected_code));
        assert_eq!(i18n["messages"]["Upcoming Events"], json!(expected_upcoming));

        let switched = app.post("/locale").form([("locale", expected_code)]).await;
        switched.assert_redirect();
        switched.assert_cookie(LOCALE_COOKIE, expected_code);
    }

    Ok(())
}

async fn assert_locale_mail(
    app: Application,
    expected_confirmation_prefix: &str,
    expected_reminder_subject: &str,
    expected_button_label: &str,
) -> laravel::Result<()> {
    let _workflows = workflow::fake();
    let mail = mail::fake();

    let event = create!(Event::factory() {
        title: "SEA Rust Conf".to_owned(),
        is_free: true,
        payment_provider: "free".to_owned(),
        published: true,
    })
    .await?;
    let tier = create!(TicketTier::factory().for_(TicketTier::event, &event) {
        name: "RSVP".to_owned(),
        price_sen: 0,
        capacity: 10,
        remaining: 10,
    })
    .await?;

    app.post(format!("/events/{}/orders", event.slug))
        .json(json!({
            "ticket_tier_id": tier.id,
            "buyer_name": "Guest",
            "buyer_email": "guest@example.org",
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
    let tickets = Ticket::query().filter(Ticket::order_id.eq(order.id)).get().await?;

    let sent = mail.sent::<OrderConfirmation>().into_iter().next().expect("sent mail");
    assert!(
        sent.subject().contains(expected_confirmation_prefix),
        "unexpected subject: {}",
        sent.subject()
    );
    let html = sent.html().expect("confirmation html");
    assert!(
        html.contains(expected_button_label),
        "confirmation html missing `{expected_button_label}`"
    );

    let mut orders_by_id = std::collections::HashMap::new();
    orders_by_id.insert(order.id, order);
    let reminder = mail::render(EventReminderMail::for_recipient(
        &event,
        &tickets,
        &orders_by_id,
        "guest@example.org",
    )?)?;
    assert_eq!(reminder.subject(), expected_reminder_subject);
    assert!(reminder.html().is_some_and(|h| h.contains(expected_reminder_subject)));

    Ok(())
}

#[laravel::test(app = id_app)]
async fn app_locale_id_localizes_emails(app: Application) -> laravel::Result<()> {
    assert_locale_mail(
        app,
        "Tiket Anda untuk SEA Rust Conf",
        "Pengingat: SEA Rust Conf akan segera dimulai",
        "Buka Tiket QR Anda",
    )
    .await
}

#[laravel::test(app = zh_app)]
async fn app_locale_zh_localizes_emails(app: Application) -> laravel::Result<()> {
    assert_locale_mail(
        app,
        "您预订的 SEA Rust Conf 门票",
        "提醒：SEA Rust Conf 即将开始",
        "查看您的二维码电子票",
    )
    .await
}

#[laravel::test(app = th_app)]
async fn app_locale_th_localizes_emails(app: Application) -> laravel::Result<()> {
    assert_locale_mail(
        app,
        "บัตรเข้างานของคุณสำหรับ SEA Rust Conf",
        "แจ้งเตือน: SEA Rust Conf กำลังจะเริ่มขึ้นเร็วๆ นี้",
        "เปิดบัตรผ่าน QR ของคุณ",
    )
    .await
}

#[laravel::test(app = vi_app)]
async fn app_locale_vi_localizes_emails(app: Application) -> laravel::Result<()> {
    assert_locale_mail(
        app,
        "Vé của bạn cho SEA Rust Conf",
        "Nhắc nhở: SEA Rust Conf sắp bắt đầu",
        "Mở vé QR của bạn",
    )
    .await
}

#[test]
fn community_translation_packs_have_full_key_and_placeholder_parity_with_ms() {
    let ms_raw = fs::read_to_string("lang/ms.json").expect("read lang/ms.json");
    let ms: Value = serde_json::from_str(&ms_raw).expect("valid lang/ms.json");
    let ms_map = ms.as_object().expect("ms.json object");

    for locale in ["id", "zh", "th", "vi"] {
        let path = format!("lang/{locale}.json");
        let raw = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path}: {e}"));
        let parsed: Value = serde_json::from_str(&raw).unwrap_or_else(|e| panic!("valid {path}: {e}"));
        let map = parsed.as_object().unwrap_or_else(|| panic!("{path} object"));

        for key in ms_map.keys() {
            let value = map
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or_else(|| panic!("{path} missing key: {key}"));
            assert!(!value.trim().is_empty(), "{path} has empty translation for: {key}");

            let expected_placeholders = extract_placeholders(key);
            let actual_placeholders = extract_placeholders(value);
            assert_eq!(
                expected_placeholders, actual_placeholders,
                "{path} placeholder mismatch for key `{key}` -> `{value}`"
            );
        }

        assert_eq!(
            map.len(),
            ms_map.len(),
            "{path} has {} keys, expected {}",
            map.len(),
            ms_map.len()
        );
    }
}
