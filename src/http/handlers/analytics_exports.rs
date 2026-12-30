use std::collections::{HashMap, HashSet};

use laravel::auth::Authenticated;
use laravel::http::header;
use laravel::prelude::*;

use crate::actions::analytics;
use crate::models::{Event, EventPolicy, Order, OrderAddon, OrderStatus, TicketTier, User};
use crate::support::csv::{escape_csv, format_minor_units, safe_csv_filename_stem};

pub async fn orders(Authenticated(user): Authenticated<User>, event: Event) -> laravel::Result<impl IntoResponse> {
    user.authorize(EventPolicy::manage_finance, &event).await?;

    let tiers: HashMap<i64, String> = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .get()
        .await?
        .into_iter()
        .map(|t| (t.id, t.name))
        .collect();

    let order_rows = Order::query()
        .filter(Order::event_id.eq(event.id))
        .order_by(Order::created_at.asc())
        .order_by(Order::id.asc())
        .get()
        .await?;

    let order_ids: Vec<i64> = order_rows
        .iter()
        .map(|o| o.id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let mut addons_by_order: HashMap<i64, Vec<String>> = HashMap::new();
    if !order_ids.is_empty() {
        let addon_rows = OrderAddon::query()
            .filter(OrderAddon::order_id.is_in(order_ids))
            .order_by(OrderAddon::id.asc())
            .get()
            .await?;
        for item in addon_rows {
            addons_by_order
                .entry(item.order_id)
                .or_default()
                .push(format!("{} × {}", item.addon_name, item.quantity));
        }
    }

    let include_tax = event.tax_rate_bps > 0 || order_rows.iter().any(|o| o.tax_sen > 0);
    let mut csv = String::from(if include_tax {
        "reference,created_at,paid_at,status,buyer_name,buyer_email,tier,quantity,promo_code,gross_ticket_sen,discount_sen,addons_sen,tax_sen,total_sen,total_formatted,currency,payment_provider,payment_ref,addons\n"
    } else {
        "reference,created_at,paid_at,status,buyer_name,buyer_email,tier,quantity,promo_code,gross_ticket_sen,discount_sen,addons_sen,total_sen,total_formatted,currency,payment_provider,payment_ref,addons\n"
    });

    for order in order_rows {
        let status = match order.status {
            OrderStatus::Pending => "pending",
            OrderStatus::Paid => "paid",
            OrderStatus::Expired => "expired",
            OrderStatus::Cancelled => "cancelled",
            OrderStatus::Voided => "voided",
        };
        let tier_name = tiers
            .get(&order.ticket_tier_id)
            .map(String::as_str)
            .unwrap_or("General");
        let gross_ticket_sen = order.unit_price_sen * i64::from(order.quantity);
        let addons_summary = addons_by_order
            .get(&order.id)
            .map(|items| items.join("; "))
            .unwrap_or_default();

        let mut cells = vec![
            escape_csv(&order.reference),
            escape_csv(&order.created_at.to_string()),
            escape_csv(&order.paid_at.map(|ts| ts.to_string()).unwrap_or_default()),
            escape_csv(status),
            escape_csv(&order.buyer_name),
            escape_csv(&order.buyer_email),
            escape_csv(tier_name),
            order.quantity.to_string(),
            escape_csv(order.promo_code.as_deref().unwrap_or("")),
            gross_ticket_sen.to_string(),
            order.discount_sen.to_string(),
            order.addons_total_sen.to_string(),
        ];
        if include_tax {
            cells.push(order.tax_sen.to_string());
        }
        cells.extend([
            order.total_sen.to_string(),
            escape_csv(&format_minor_units(order.total_sen, &event.currency)),
            escape_csv(&event.currency),
            escape_csv(order.payment_provider.as_deref().unwrap_or("")),
            escape_csv(order.payment_ref.as_deref().unwrap_or("")),
            escape_csv(&addons_summary),
        ]);
        csv.push_str(&cells.join(","));
        csv.push('\n');
    }

    let stem = safe_csv_filename_stem(&event.slug, "event");
    csv_response(format!("{stem}-orders.csv"), csv)
}

pub async fn check_ins(Authenticated(user): Authenticated<User>, event: Event) -> laravel::Result<impl IntoResponse> {
    user.authorize(EventPolicy::manage_finance, &event).await?;

    let report = analytics::for_event(&event).await?;
    let mut csv = String::from("bucket_start_utc,local_time,timezone,arrivals,cumulative_arrivals,cumulative_pct\n");

    for bucket in report.arrival_curve {
        let cells = [
            escape_csv(&bucket.bucket_start_utc),
            escape_csv(&bucket.label),
            escape_csv(&event.timezone),
            bucket.count.to_string(),
            bucket.cumulative.to_string(),
            format!("{:.1}", bucket.cumulative_pct),
        ];
        csv.push_str(&cells.join(","));
        csv.push('\n');
    }

    let stem = safe_csv_filename_stem(&event.slug, "event");
    csv_response(format!("{stem}-check-ins.csv"), csv)
}

pub async fn portfolio(Authenticated(user): Authenticated<User>) -> laravel::Result<impl IntoResponse> {
    let rows = analytics::for_portfolio(&user).await?;
    let mut csv = String::from(
        "event_slug,event_title,city,starts_at,timezone,currency,status,payment_provider,capacity,tickets_issued,tickets_checked_in,check_in_rate_pct,paid_orders,expired_orders,cancelled_orders,voided_orders,conversion_rate_pct,gross_ticket_sen,discount_sen,addons_sen,net_revenue_sen,net_revenue_formatted\n",
    );

    for row in rows {
        let cells = [
            escape_csv(&row.event_slug),
            escape_csv(&row.event_title),
            escape_csv(&row.city),
            escape_csv(&row.starts_at),
            escape_csv(&row.timezone),
            escape_csv(&row.currency),
            escape_csv(row.status),
            escape_csv(&row.payment_provider),
            row.capacity.to_string(),
            row.tickets_issued.to_string(),
            row.tickets_checked_in.to_string(),
            format!("{:.1}", row.check_in_rate_pct),
            row.paid_orders.to_string(),
            row.expired_orders.to_string(),
            row.cancelled_orders.to_string(),
            row.voided_orders.to_string(),
            format!("{:.1}", row.conversion_rate_pct),
            row.gross_ticket_sen.to_string(),
            row.discount_sen.to_string(),
            row.addons_sen.to_string(),
            row.net_revenue_sen.to_string(),
            escape_csv(&row.net_revenue_formatted),
        ];
        csv.push_str(&cells.join(","));
        csv.push('\n');
    }

    csv_response("ticketrs-events-report.csv".to_owned(), csv)
}

fn csv_response(filename: String, csv: String) -> laravel::Result<([(header::HeaderName, String); 2], String)> {
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_owned()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}\""),
            ),
        ],
        csv,
    ))
}
