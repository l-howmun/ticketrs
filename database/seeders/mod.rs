use laravel::db::seeder;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{Event, TicketTier, User};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    if laravel::config().app.env.is_production() {
        return Err(std::io::Error::other("Refusing to seed default demo admin credentials in production.").into());
    }

    let organizer = match User::first_where(User::email.eq("organizer@ticketrs.my")).await? {
        Some(mut user) => {
            if !user.is_admin {
                update!(user { is_admin: true }).await?;
            }
            user
        }
        None => {
            create!(User::factory().admin() {
                name: "TicketRS Organizer",
                email: "organizer@ticketrs.my",
                default_payment_provider: "manual_qr",
                payment_instructions: Some(
                    "Scan DuitNow QR or transfer to Maybank 5140-0000-1234 (KL Smash Collective) with your TK-XXXXXX order reference.".to_owned(),
                ),
            })
            .await?
        }
    };

    seed_demo_events(organizer.id).await
}

pub async fn seed_demo_events(owner_id: i64) -> laravel::Result<()> {
    if Event::query().exists().await? {
        // Assign any legacy unowned seeded events to the default organizer.
        let unowned = Event::query().filter(Event::user_id.is_null()).get().await?;
        for mut event in unowned {
            update!(event {
                user_id: Some(owner_id),
            })
            .await?;
        }
        return Ok(());
    }

    let now = laravel::now();

    let pickleball = create!(Event {
        user_id: Some(owner_id),
        title: "KL Pickleball Open Social & Mini-Tournament".to_owned(),
        slug: "kl-pickleball-open-social".to_owned(),
        description: "Evening social ladder + doubles mini-tournament under the lights in Mont Kiara. Courts, tournament balls, and isotonic drinks included — scan your signed QR pass at Court 1.".to_owned(),
        venue: "Pickle Social Club, Mont Kiara".to_owned(),
        city: "Kuala Lumpur".to_owned(),
        starts_at: now.plus(10.days()).timestamp(),
        ends_at: Some(now.plus(10.days()).plus(3.hours()).timestamp()),
        timezone: "Asia/Kuala_Lumpur".to_owned(),
        currency: "MYR".to_owned(),
        organizer_name: "KL Smash Collective".to_owned(),
        is_free: false,
        payment_provider: "manual_qr".to_owned(),
        payment_reference: Some("DUITNOW-KLSMASH-01".to_owned()),
        payment_instructions: Some("Transfer via DuitNow QR using your order code (TK-XXXXXX) as reference, optionally attach a receipt note or image, and approve in 1 tap from the organizer dashboard.".to_owned()),
        published: true,
    })
    .await?;

    create!(TicketTier {
        event_id: pickleball.id,
        name: "Early Bird Social Pass".to_owned(),
        description: Some("3 hours open play + welcome drink".to_owned()),
        price_sen: 3500_i64,
        capacity: 40_i32,
        remaining: 40_i32,
        max_per_order: 4_i32,
        sort_order: 0_i32,
    })
    .await?;

    create!(TicketTier {
        event_id: pickleball.id,
        name: "Tournament Doubles Pair".to_owned(),
        description: Some("Guaranteed 4 bracket matches + medal contention".to_owned()),
        price_sen: 9000_i64,
        capacity: 24_i32,
        remaining: 24_i32,
        max_per_order: 2_i32,
        sort_order: 1_i32,
    })
    .await?;

    let meetup = create!(Event {
        user_id: Some(owner_id),
        title: "Rust & Laravel Malaysia Meetup #1".to_owned(),
        slug: "rust-laravel-malaysia-meetup".to_owned(),
        description: "Lightning talks on Laravel Rust, SQLite WAL at scale, zero-oversell transactions, and self-hosting on a RM25/mo VPS. Free community entry with instant signed QR pass!".to_owned(),
        venue: "Bangsar South Tech Hub, Level 12".to_owned(),
        city: "Kuala Lumpur".to_owned(),
        starts_at: now.plus(18.days()).timestamp(),
        ends_at: Some(now.plus(18.days()).plus(3.hours()).timestamp()),
        timezone: "Asia/Kuala_Lumpur".to_owned(),
        currency: "MYR".to_owned(),
        organizer_name: "MY Systems & Web Devs".to_owned(),
        is_free: true,
        payment_provider: "free".to_owned(),
        payment_reference: None::<String>,
        payment_instructions: None::<String>,
        published: true,
    })
    .await?;

    create!(TicketTier {
        event_id: meetup.id,
        name: "Community RSVP Pass (Free)".to_owned(),
        description: Some("Instant signed QR pass — no payment step".to_owned()),
        price_sen: 0_i64,
        capacity: 120_i32,
        remaining: 120_i32,
        max_per_order: 2_i32,
        sort_order: 0_i32,
    })
    .await?;

    let coffee = create!(Event {
        user_id: Some(owner_id),
        title: "Penang Specialty Coffee & Matcha Cupping".to_owned(),
        slug: "penang-coffee-matcha-cupping".to_owned(),
        description: "Guided single-origin pour-over & ceremonial Uji matcha tasting session in a heritage George Town shophouse. Intimate 20-seat cap.".to_owned(),
        venue: "Lebuh Armenian Roastery Loft".to_owned(),
        city: "George Town, Penang".to_owned(),
        starts_at: now.plus(25.days()).timestamp(),
        ends_at: Some(now.plus(25.days()).plus(2.hours()).timestamp()),
        timezone: "Asia/Kuala_Lumpur".to_owned(),
        currency: "MYR".to_owned(),
        organizer_name: "Island Brew Lab".to_owned(),
        is_free: false,
        payment_provider: "sandbox".to_owned(),
        payment_reference: Some("SANDBOX-ISLANDBREW".to_owned()),
        payment_instructions: Some("Use a 1-click Sandbox Pay button below to simulate instant payment and unlock your signed QR pass.".to_owned()),
        published: true,
    })
    .await?;

    create!(TicketTier {
        event_id: coffee.id,
        name: "Standard Tasting Seat".to_owned(),
        description: Some("5 single-origin pours + Uji matcha whisking demo".to_owned()),
        price_sen: 8500_i64,
        capacity: 14_i32,
        remaining: 14_i32,
        max_per_order: 4_i32,
        sort_order: 0_i32,
    })
    .await?;

    create!(TicketTier {
        event_id: coffee.id,
        name: "VIP Home Barista Kit".to_owned(),
        description: Some("Tasting seat + 200g roast bag + bamboo chasen".to_owned()),
        price_sen: 14000_i64,
        capacity: 6_i32,
        remaining: 6_i32,
        max_per_order: 2_i32,
        sort_order: 1_i32,
    })
    .await?;

    Ok(())
}
