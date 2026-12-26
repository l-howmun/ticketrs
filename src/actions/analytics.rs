use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Event, Order, OrderStatus, Ticket, TicketTier, User};
use crate::support::csv::format_minor_units;

const ARRIVAL_BUCKET_SECONDS: i64 = 900; // 15-minute arrival intervals

#[derive(Clone, Debug, Serialize)]
pub struct ConversionSummary {
    pub total_orders: u64,
    pub paid_orders: u64,
    pub pending_orders: u64,
    pub expired_orders: u64,
    pub cancelled_orders: u64,
    pub voided_orders: u64,
    pub comp_orders: u64,
    pub conversion_rate_pct: f64,
    pub check_in_rate_pct: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct TierAnalyticsRow {
    pub tier_id: i64,
    pub tier_name: String,
    pub capacity: i32,
    pub sold: i32,
    pub checked_in: u64,
    pub revenue_sen: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ProviderRevenueRow {
    pub provider: String,
    pub orders_count: u64,
    pub revenue_sen: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ArrivalBucket {
    pub bucket_start_utc: String,
    pub label: String,
    pub count: u64,
    pub cumulative: u64,
    pub cumulative_pct: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct EventAnalytics {
    pub conversion: ConversionSummary,
    pub gross_ticket_sen: i64,
    pub discount_sen: i64,
    pub addons_sen: i64,
    pub net_revenue_sen: i64,
    pub by_tier: Vec<TierAnalyticsRow>,
    pub by_provider: Vec<ProviderRevenueRow>,
    pub arrival_curve: Vec<ArrivalBucket>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PortfolioEventRow {
    pub event_slug: String,
    pub event_title: String,
    pub city: String,
    pub starts_at: String,
    pub timezone: String,
    pub currency: String,
    pub status: &'static str,
    pub payment_provider: String,
    pub capacity: i64,
    pub tickets_issued: u64,
    pub tickets_checked_in: u64,
    pub check_in_rate_pct: f64,
    pub paid_orders: u64,
    pub expired_orders: u64,
    pub cancelled_orders: u64,
    pub voided_orders: u64,
    pub conversion_rate_pct: f64,
    pub gross_ticket_sen: i64,
    pub discount_sen: i64,
    pub addons_sen: i64,
    pub net_revenue_sen: i64,
    pub net_revenue_formatted: String,
}

pub async fn for_event(event: &Event) -> laravel::Result<EventAnalytics> {
    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .order_by(TicketTier::sort_order.asc())
        .order_by(TicketTier::id.asc())
        .get()
        .await?;

    for_event_with_tiers(event, &tiers).await
}

pub async fn for_event_with_tiers(event: &Event, tiers: &[TicketTier]) -> laravel::Result<EventAnalytics> {
    let orders = Order::query().filter(Order::event_id.eq(event.id)).get().await?;
    let tickets = Ticket::query().filter(Ticket::event_id.eq(event.id)).get().await?;

    Ok(build_event_analytics(event, tiers, &orders, &tickets).0)
}

fn build_event_analytics(
    event: &Event,
    tiers: &[TicketTier],
    orders: &[Order],
    tickets: &[Ticket],
) -> (EventAnalytics, u64, u64) {
    let paid_order_ids: HashSet<i64> = orders
        .iter()
        .filter(|order| order.status == OrderStatus::Paid)
        .map(|order| order.id)
        .collect();

    let mut paid_orders = 0_u64;
    let mut pending_orders = 0_u64;
    let mut expired_orders = 0_u64;
    let mut cancelled_orders = 0_u64;
    let mut voided_orders = 0_u64;
    let mut comp_orders = 0_u64;
    let mut gross_ticket_sen = 0_i64;
    let mut discount_sen = 0_i64;
    let mut addons_sen = 0_i64;
    let mut net_revenue_sen = 0_i64;

    let mut revenue_by_tier: HashMap<i64, i64> = HashMap::new();
    let mut provider_stats: HashMap<String, (u64, i64)> = HashMap::new();

    for order in orders {
        match order.status {
            OrderStatus::Paid => {
                paid_orders += 1;
                if order.is_comp {
                    comp_orders += 1;
                }
                gross_ticket_sen += order.unit_price_sen * i64::from(order.quantity);
                discount_sen += order.discount_sen;
                addons_sen += order.addons_total_sen;
                net_revenue_sen += order.total_sen;
                *revenue_by_tier.entry(order.ticket_tier_id).or_insert(0) += order.total_sen;

                let provider = order
                    .payment_provider
                    .clone()
                    .unwrap_or_else(|| event.payment_provider.clone());
                let entry = provider_stats.entry(provider).or_insert((0, 0));
                entry.0 += 1;
                entry.1 += order.total_sen;
            }
            OrderStatus::Pending => pending_orders += 1,
            OrderStatus::Expired => expired_orders += 1,
            OrderStatus::Cancelled => cancelled_orders += 1,
            OrderStatus::Voided => voided_orders += 1,
        }
    }

    let mut tickets_issued = 0_u64;
    let mut tickets_checked_in = 0_u64;
    let mut checked_in_by_tier: HashMap<i64, u64> = HashMap::new();
    let mut bucket_counts: BTreeMap<i64, u64> = BTreeMap::new();

    for ticket in tickets {
        if !paid_order_ids.contains(&ticket.order_id) {
            continue;
        }
        tickets_issued += 1;
        if let Some(checked_in_at) = ticket.checked_in_at {
            tickets_checked_in += 1;
            *checked_in_by_tier.entry(ticket.ticket_tier_id).or_insert(0) += 1;
            let bucket_sec = checked_in_at.as_second().div_euclid(ARRIVAL_BUCKET_SECONDS) * ARRIVAL_BUCKET_SECONDS;
            *bucket_counts.entry(bucket_sec).or_insert(0) += 1;
        }
    }

    let mut sorted_tiers: Vec<&TicketTier> = tiers.iter().collect();
    sorted_tiers.sort_by_key(|tier| (tier.sort_order, tier.id));

    let by_tier: Vec<TierAnalyticsRow> = sorted_tiers
        .into_iter()
        .map(|tier| TierAnalyticsRow {
            tier_id: tier.id,
            tier_name: tier.name.clone(),
            capacity: tier.capacity,
            sold: (tier.capacity - tier.remaining).max(0),
            checked_in: checked_in_by_tier.get(&tier.id).copied().unwrap_or(0),
            revenue_sen: revenue_by_tier.get(&tier.id).copied().unwrap_or(0),
        })
        .collect();

    let mut by_provider: Vec<ProviderRevenueRow> = provider_stats
        .into_iter()
        .map(|(provider, (orders_count, revenue_sen))| ProviderRevenueRow {
            provider,
            orders_count,
            revenue_sen,
        })
        .collect();
    by_provider.sort_by(|a, b| {
        b.revenue_sen
            .cmp(&a.revenue_sen)
            .then_with(|| a.provider.cmp(&b.provider))
    });

    let arrival_curve = build_arrival_curve(&bucket_counts, &event.timezone, tickets_issued);

    let conversion_rate_pct = percentage(paid_orders, paid_orders + expired_orders + cancelled_orders);
    let check_in_rate_pct = percentage(tickets_checked_in, tickets_issued);

    (
        EventAnalytics {
            conversion: ConversionSummary {
                total_orders: orders.len() as u64,
                paid_orders,
                pending_orders,
                expired_orders,
                cancelled_orders,
                voided_orders,
                comp_orders,
                conversion_rate_pct,
                check_in_rate_pct,
            },
            gross_ticket_sen,
            discount_sen,
            addons_sen,
            net_revenue_sen,
            by_tier,
            by_provider,
            arrival_curve,
        },
        tickets_issued,
        tickets_checked_in,
    )
}

pub async fn for_portfolio(user: &User) -> laravel::Result<Vec<PortfolioEventRow>> {
    let events = if user.is_admin {
        Event::query()
            .with(Event::ticket_tiers)
            .order_by(Event::starts_at.desc())
            .order_by(Event::id.desc())
            .get()
            .await?
    } else {
        Event::query()
            .filter(Event::user_id.eq(Some(user.id)))
            .with(Event::ticket_tiers)
            .order_by(Event::starts_at.desc())
            .order_by(Event::id.desc())
            .get()
            .await?
    };

    let event_ids: Vec<i64> = events.iter().map(|event| event.id).collect();
    let mut orders_by_event: HashMap<i64, Vec<Order>> = HashMap::new();
    let mut tickets_by_event: HashMap<i64, Vec<Ticket>> = HashMap::new();

    if !event_ids.is_empty() {
        let all_orders = Order::query()
            .filter(Order::event_id.is_in(event_ids.clone()))
            .get()
            .await?;
        for order in all_orders {
            orders_by_event.entry(order.event_id).or_default().push(order);
        }

        let all_tickets = Ticket::query().filter(Ticket::event_id.is_in(event_ids)).get().await?;
        for ticket in all_tickets {
            tickets_by_event.entry(ticket.event_id).or_default().push(ticket);
        }
    }

    let mut rows = Vec::with_capacity(events.len());
    for event in events {
        let capacity = event.all_effective_capacity(&event.ticket_tiers);
        let event_orders = orders_by_event.get(&event.id).map(Vec::as_slice).unwrap_or(&[]);
        let event_tickets = tickets_by_event.get(&event.id).map(Vec::as_slice).unwrap_or(&[]);
        let (analytics, tickets_issued, tickets_checked_in) =
            build_event_analytics(&event, &event.ticket_tiers, event_orders, event_tickets);

        rows.push(PortfolioEventRow {
            event_slug: event.slug,
            event_title: event.title,
            city: event.city,
            starts_at: event.starts_at.to_string(),
            timezone: event.timezone,
            currency: event.currency.clone(),
            status: if event.published { "published" } else { "draft" },
            payment_provider: event.payment_provider,
            capacity,
            tickets_issued,
            tickets_checked_in,
            check_in_rate_pct: analytics.conversion.check_in_rate_pct,
            paid_orders: analytics.conversion.paid_orders,
            expired_orders: analytics.conversion.expired_orders,
            cancelled_orders: analytics.conversion.cancelled_orders,
            voided_orders: analytics.conversion.voided_orders,
            conversion_rate_pct: analytics.conversion.conversion_rate_pct,
            gross_ticket_sen: analytics.gross_ticket_sen,
            discount_sen: analytics.discount_sen,
            addons_sen: analytics.addons_sen,
            net_revenue_sen: analytics.net_revenue_sen,
            net_revenue_formatted: format_minor_units(analytics.net_revenue_sen, &event.currency),
        });
    }

    Ok(rows)
}

fn build_arrival_curve(bucket_counts: &BTreeMap<i64, u64>, timezone: &str, tickets_issued: u64) -> Vec<ArrivalBucket> {
    if bucket_counts.is_empty() {
        return Vec::new();
    }

    let zoned_buckets: Vec<(Timestamp, _, u64)> = bucket_counts
        .iter()
        .filter_map(|(&sec, &count)| {
            let ts = Timestamp::from_second(sec).ok()?;
            let zoned = ts.in_tz(timezone).or_else(|_| ts.in_tz("UTC")).ok()?;
            Some((ts, zoned, count))
        })
        .collect();

    let distinct_days: HashSet<String> = zoned_buckets
        .iter()
        .map(|(_, zoned, _)| zoned.strftime("%Y-%m-%d").to_string())
        .collect();
    let multi_day = distinct_days.len() > 1;

    let mut cumulative = 0_u64;
    zoned_buckets
        .into_iter()
        .map(|(ts, zoned, count)| {
            cumulative += count;
            let label = if multi_day {
                zoned.strftime("%b %d %H:%M").to_string()
            } else {
                zoned.strftime("%H:%M").to_string()
            };
            ArrivalBucket {
                bucket_start_utc: ts.to_string(),
                label,
                count,
                cumulative,
                cumulative_pct: percentage(cumulative, tickets_issued),
            }
        })
        .collect()
}

fn percentage(numerator: u64, denominator: u64) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        ((numerator as f64 / denominator as f64) * 1000.0).round() / 10.0
    }
}
