use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::url;
use serde::Serialize;
use serde_json::json;

use crate::actions::{analytics, check_ins as check_in_actions, orders};
use crate::config::services::{Billplz, HitPay, Stripe, ToyyibPay};
use crate::config::ticketing::Ticketing;
use crate::http::handlers::{bulk_batch_invoices, check_ins};
use crate::models::{
    BulkBatch, BulkBatchView, CheckInAudit, CheckInAuditAction, CheckInAuditView, Event, EventAddon, EventAddonView,
    EventBroadcast, EventBroadcastView, EventMember, EventMemberRole, EventMemberView, EventPolicy, EventQuestion,
    EventQuestionView, EventSeries, EventSeriesOccurrenceView, EventSeriesView, Order, OrderAddon, OrderAddonView,
    OrderAnswer, OrderAnswerView, OrderStatus, PromoCode, PromoCodeView, Ticket, TicketTier, TicketTransfer,
    TicketTransferView, TierSalesStatus, User, WaitlistEntry, WaitlistEntryView, WebhookDelivery, WebhookDeliveryView,
    WebhookEndpoint, WebhookEndpointView,
};
use crate::support::media;

const ORDERS_PER_PAGE: u64 = 25;
const ATTENDEES_PER_PAGE: u64 = 50;

#[laravel::query]
pub struct EventDashboardQuery {
    #[validate(max_length(100))]
    pub orders_q: Option<String>,
    #[validate(max_length(100))]
    pub attendees_q: Option<String>,
}

#[derive(Serialize)]
struct OrganizerTierRow {
    id: i64,
    event_id: i64,
    name: String,
    description: Option<String>,
    price_sen: i64,
    capacity: i32,
    remaining: i32,
    effective_remaining: i32,
    max_per_order: i32,
    sort_order: i32,
    sales_start_at: Option<String>,
    sales_end_at: Option<String>,
    is_hidden: bool,
    access_code: Option<String>,
    sales_status: TierSalesStatus,
}

#[derive(Serialize)]
struct CurrencyRevenue {
    currency: String,
    amount_sen: i64,
}

#[derive(Serialize)]
struct PaginationMeta {
    current_page: u64,
    last_page: u64,
    per_page: u64,
    total: u64,
    previous_page_url: Option<String>,
    next_page_url: Option<String>,
}

#[derive(Serialize)]
struct OrganizerEventRow {
    id: i64,
    title: String,
    slug: String,
    city: String,
    venue: String,
    starts_at: String,
    ends_at: Option<String>,
    timezone: String,
    currency: String,
    is_free: bool,
    payment_provider: String,
    published: bool,
    total_capacity: i64,
    total_remaining: i64,
    tickets_issued: u64,
    tickets_checked_in: u64,
    pending_orders: u64,
    needs_refund_orders: u64,
    revenue_sen: i64,
    member_role: String,
}

#[derive(Serialize)]
struct OrderRow {
    id: i64,
    reference: String,
    buyer_name: String,
    buyer_email: String,
    tier_name: String,
    quantity: i32,
    promo_code: Option<String>,
    discount_sen: i64,
    addons_total_sen: i64,
    tax_sen: i64,
    total_sen: i64,
    status: OrderStatus,
    is_comp: bool,
    voided_at: Option<String>,
    void_reason: Option<String>,
    needs_refund_at: Option<String>,
    needs_refund_ref: Option<String>,
    receipt_note: Option<String>,
    receipt_image_url: Option<String>,
    invoice_url: Option<String>,
    payment_provider: Option<String>,
    created_at: String,
    answers: Vec<OrderAnswerView>,
    addons: Vec<OrderAddonView>,
}

#[derive(Serialize)]
struct AttendeeRow {
    id: i64,
    order_id: i64,
    code: String,
    attendee_name: String,
    attendee_email: String,
    tier_name: String,
    checked_in_at: Option<String>,
    session_check_ins: HashMap<i64, String>,
    transfer_count: i32,
    transferred_at: Option<String>,
    is_voided: bool,
    answers: Vec<OrderAnswerView>,
}

#[laravel::auth::page(home)]
pub async fn index(
    Authenticated(user): Authenticated<User>,
    stripe: Section<Stripe>,
    toyyibpay_config: Section<ToyyibPay>,
    billplz_config: Section<Billplz>,
    hitpay_config: Section<HitPay>,
    ticketing: Section<Ticketing>,
) -> laravel::Result<Page> {
    let _ = orders::release_all_expired().await;

    let mut member_roles: HashMap<i64, EventMemberRole> = HashMap::new();
    let events = if user.is_admin {
        Event::query()
            .with(Event::ticket_tiers)
            .order_by(Event::created_at.desc())
            .get()
            .await?
    } else {
        let memberships = EventMember::query()
            .filter(EventMember::user_id.eq(user.id))
            .get()
            .await?;
        let mut shared_ids = Vec::with_capacity(memberships.len());
        for membership in memberships {
            member_roles.insert(membership.event_id, membership.role);
            shared_ids.push(membership.event_id);
        }
        let filter = if shared_ids.is_empty() {
            Event::user_id.eq(Some(user.id))
        } else {
            Event::user_id.eq(Some(user.id)) | Event::id.is_in(shared_ids)
        };
        Event::query()
            .filter(filter)
            .with(Event::ticket_tiers)
            .order_by(Event::created_at.desc())
            .get()
            .await?
    };

    let event_ids: Vec<i64> = events.iter().map(|event| event.id).collect();
    let mut pending_by_event: HashMap<i64, u64> = HashMap::new();
    let mut refunds_by_event: HashMap<i64, u64> = HashMap::new();
    let mut revenue_by_event: HashMap<i64, i64> = HashMap::new();
    let mut issued_by_event: HashMap<i64, u64> = HashMap::new();
    let mut checked_in_by_event: HashMap<i64, u64> = HashMap::new();

    if !event_ids.is_empty() {
        for (event_id, count) in db::table("orders")
            .select(("event_id", col("*").count()))
            .filter(
                col("event_id").is_in(event_ids.clone())
                    & col("status").eq("pending")
                    & col("is_bulk_invoice").eq(false),
            )
            .group_by(["event_id"])
            .get::<(i64, i64)>()
            .await?
        {
            pending_by_event.insert(event_id, count.max(0) as u64);
        }

        for (event_id, count) in db::table("orders")
            .select(("event_id", col("*").count()))
            .filter(col("event_id").is_in(event_ids.clone()) & col("needs_refund_at").is_not_null())
            .group_by(["event_id"])
            .get::<(i64, i64)>()
            .await?
        {
            refunds_by_event.insert(event_id, count.max(0) as u64);
        }

        for (event_id, sum) in db::table("orders")
            .select(("event_id", col("total_sen").sum()))
            .filter(col("event_id").is_in(event_ids.clone()) & col("status").eq("paid"))
            .group_by(["event_id"])
            .get::<(i64, Option<i64>)>()
            .await?
        {
            revenue_by_event.insert(event_id, sum.unwrap_or(0));
        }

        for (event_id, count) in db::table("tickets")
            .join("orders", col("orders.id").eq(col("tickets.order_id")))
            .select(("tickets.event_id", col("*").count()))
            .filter(col("tickets.event_id").is_in(event_ids.clone()) & col("orders.status").eq("paid"))
            .group_by(["tickets.event_id"])
            .get::<(i64, i64)>()
            .await?
        {
            issued_by_event.insert(event_id, count.max(0) as u64);
        }

        for (event_id, count) in db::table("tickets")
            .join("orders", col("orders.id").eq(col("tickets.order_id")))
            .select(("tickets.event_id", col("*").count()))
            .filter(
                col("tickets.event_id").is_in(event_ids)
                    & col("orders.status").eq("paid")
                    & col("tickets.checked_in_at").is_not_null(),
            )
            .group_by(["tickets.event_id"])
            .get::<(i64, i64)>()
            .await?
        {
            checked_in_by_event.insert(event_id, count.max(0) as u64);
        }
    }

    let mut rows = Vec::with_capacity(events.len());
    let mut grand_revenue_sen = 0_i64;
    let mut revenue_by_currency_map: BTreeMap<String, i64> = BTreeMap::new();
    let mut grand_tickets = 0_u64;
    let mut grand_checked_in = 0_u64;

    for event in events {
        let total_capacity = event.all_effective_capacity(&event.ticket_tiers);
        let total_remaining = event.all_effective_remaining(&event.ticket_tiers);

        let member_role = if EventPolicy::owns_or_admin(&user, &event) {
            "owner"
        } else {
            member_roles
                .get(&event.id)
                .map(|role| role.as_str())
                .unwrap_or("checkin")
        };
        let can_view_finance = member_role != "checkin";

        let tickets_issued = issued_by_event.get(&event.id).copied().unwrap_or(0);
        let tickets_checked_in = checked_in_by_event.get(&event.id).copied().unwrap_or(0);
        let pending_orders = if can_view_finance {
            pending_by_event.get(&event.id).copied().unwrap_or(0)
        } else {
            0
        };
        let needs_refund_orders = if can_view_finance {
            refunds_by_event.get(&event.id).copied().unwrap_or(0)
        } else {
            0
        };
        let revenue_sen = if can_view_finance {
            revenue_by_event.get(&event.id).copied().unwrap_or(0)
        } else {
            0
        };

        grand_revenue_sen += revenue_sen;
        if revenue_sen > 0 {
            let code = event.currency.trim().to_uppercase();
            *revenue_by_currency_map.entry(code).or_insert(0) += revenue_sen;
        }
        grand_tickets += tickets_issued;
        grand_checked_in += tickets_checked_in;

        rows.push(OrganizerEventRow {
            id: event.id,
            title: event.title,
            slug: event.slug,
            city: event.city,
            venue: event.venue,
            starts_at: event.starts_at.to_string(),
            ends_at: event.ends_at.map(|ts| ts.to_string()),
            timezone: event.timezone,
            currency: event.currency,
            is_free: event.is_free,
            payment_provider: event.payment_provider,
            published: event.published,
            total_capacity,
            total_remaining,
            tickets_issued,
            tickets_checked_in,
            pending_orders,
            needs_refund_orders,
            revenue_sen,
            member_role: member_role.to_owned(),
        });
    }

    let mut revenue_by_currency: Vec<CurrencyRevenue> = revenue_by_currency_map
        .into_iter()
        .map(|(currency, amount_sen)| CurrencyRevenue { currency, amount_sen })
        .collect();
    revenue_by_currency.sort_by(|a, b| {
        b.amount_sen
            .cmp(&a.amount_sen)
            .then_with(|| a.currency.cmp(&b.currency))
    });

    let webhook_base = url::to("/api/webhooks");
    let stripe_webhook_url = url::to("/api/webhooks/stripe/checkout");
    let toyyibpay_webhook_url = url::to("/api/webhooks/toyyibpay/checkout");
    let billplz_webhook_url = url::to("/api/webhooks/billplz/checkout");
    let hitpay_webhook_url = url::to("/api/webhooks/hitpay/checkout");

    let mut organizers_for_moderation = Vec::new();
    if user.is_admin {
        let accounts = User::query()
            .filter(User::is_admin.eq(false))
            .order_by(User::is_approved_organizer.asc())
            .order_by(User::created_at.desc())
            .get()
            .await?;

        let account_ids: Vec<i64> = accounts.iter().map(|account| account.id).collect();
        let mut events_count_by_user: HashMap<i64, u64> = HashMap::new();
        if !account_ids.is_empty() {
            for (owner_id, count) in db::table("events")
                .select(("user_id", col("*").count()))
                .filter(col("user_id").is_in(account_ids))
                .group_by(["user_id"])
                .get::<(i64, i64)>()
                .await?
            {
                events_count_by_user.insert(owner_id, count.max(0) as u64);
            }
        }

        for account in accounts {
            let events_count = events_count_by_user.get(&account.id).copied().unwrap_or(0);
            organizers_for_moderation.push(json!({
                "id": account.id,
                "name": account.name,
                "email": account.email,
                "organizer_handle": account.organizer_handle,
                "is_approved_organizer": account.is_approved_organizer,
                "events_count": events_count,
                "created_at": account.created_at.to_string(),
            }));
        }
    }

    let can_publish_events = user.can_publish_events(&ticketing);

    Ok(inertia::render(
        "Dashboard/Index",
        props! {
            events => rows,
            portfolioCsvUrl => "/dashboard/reports/events.csv",
            summary => json!({
                "revenueSen": grand_revenue_sen,
                "revenueByCurrency": revenue_by_currency,
                "ticketsIssued": grand_tickets,
                "ticketsCheckedIn": grand_checked_in,
            }),
            hubModeration => json!({
                "required": ticketing.require_organizer_approval,
                "canPublishEvents": can_publish_events,
                "isApprovedOrganizer": user.is_approved_organizer,
                "organizerHandle": user.organizer_handle,
                "organizers": organizers_for_moderation,
            }),
            paymentSettings => json!({
                "defaultProvider": user.default_payment_provider,
                "paymentInstructions": user.payment_instructions,
                "paymentQrUrl": media::public_url(user.payment_qr_path.as_deref()),
                "hasGatewaySecret": user.payment_gateway_secret.is_some(),
                "hasStripeSecretKey": user.stripe_secret_key.is_some(),
                "hasStripeWebhookSecret": user.stripe_webhook_secret.is_some(),
                "hasGlobalStripeConfig": stripe.secret_key().is_some(),
                "hasToyyibpaySecretKey": user.toyyibpay_secret_key.is_some(),
                "toyyibpayCategoryCode": user.toyyibpay_category_code,
                "toyyibpaySandbox": user.toyyibpay_sandbox,
                "hasGlobalToyyibpayConfig": toyyibpay_config.secret_key().is_some() && toyyibpay_config.category_code().is_some(),
                "hasBillplzApiKey": user.billplz_api_key.is_some(),
                "billplzCollectionId": user.billplz_collection_id,
                "hasBillplzXSignatureKey": user.billplz_x_signature_key.is_some(),
                "billplzSandbox": user.billplz_sandbox,
                "hasGlobalBillplzConfig": billplz_config.api_key().is_some() && billplz_config.collection_id().is_some() && billplz_config.x_signature_key().is_some(),
                "hasHitpayApiKey": user.hitpay_api_key.is_some(),
                "hasHitpayWebhookSalt": user.hitpay_webhook_salt.is_some(),
                "hitpaySandbox": user.hitpay_sandbox,
                "hasGlobalHitpayConfig": hitpay_config.api_key().is_some() && hitpay_config.webhook_salt().is_some(),
                "webhookBaseUrl": webhook_base,
                "stripeWebhookUrl": stripe_webhook_url,
                "toyyibpayWebhookUrl": toyyibpay_webhook_url,
                "billplzWebhookUrl": billplz_webhook_url,
                "hitpayWebhookUrl": hitpay_webhook_url,
            }),
        },
    ))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    event: Event,
    ticketing: Section<Ticketing>,
    Query(query): Query<EventDashboardQuery>,
) -> laravel::Result<Page> {
    user.authorize(EventPolicy::manage_finance, &event).await?;
    let can_manage_event = user.can(EventPolicy::manage, &event).await?;
    let can_manage_team = user.can(EventPolicy::manage_team, &event).await?;
    let can_delete_event = user.can(EventPolicy::delete, &event).await?;
    let _ = orders::release_all_expired().await;

    let orders_q = trimmed_opt(query.orders_q.as_deref());
    let attendees_q = trimmed_opt(query.attendees_q.as_deref());

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .order_by(TicketTier::sort_order.asc())
        .get()
        .await?;

    let tier_names: HashMap<i64, String> = tiers.iter().map(|t| (t.id, t.name.clone())).collect();
    let sessions = check_in_actions::event_session_views(event.id, &tier_names).await?;

    let questions: Vec<EventQuestionView> = EventQuestion::query()
        .filter(EventQuestion::event_id.eq(event.id))
        .order_by(EventQuestion::sort_order.asc())
        .order_by(EventQuestion::id.asc())
        .get()
        .await?
        .into_iter()
        .map(EventQuestionView::from)
        .collect();

    let now_ts = laravel::now().timestamp();
    let promo_codes: Vec<PromoCodeView> = PromoCode::query()
        .filter(PromoCode::event_id.eq(event.id))
        .order_by(PromoCode::is_active.desc())
        .order_by(PromoCode::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|promo| {
            let tier_name = promo
                .ticket_tier_id
                .and_then(|tier_id| tier_names.get(&tier_id).cloned());
            PromoCodeView::from_model(promo, tier_name, now_ts)
        })
        .collect();

    // Always surface actionable pending & refund-needed orders regardless of pagination/search.
    let pending_order_records = Order::query()
        .filter(
            Order::event_id.eq(event.id) & Order::status.eq(OrderStatus::Pending) & Order::is_bulk_invoice.eq(false),
        )
        .order_by(Order::created_at.desc())
        .limit(100)
        .get()
        .await?;

    let refund_order_records = Order::query()
        .filter(Order::event_id.eq(event.id) & Order::needs_refund_at.is_not_null())
        .order_by(Order::needs_refund_at.desc())
        .limit(100)
        .get()
        .await?;

    let mut orders_query = Order::query().filter(Order::event_id.eq(event.id));
    if let Some(ref q) = orders_q {
        orders_query = orders_query
            .filter(Order::reference.contains(q) | Order::buyer_name.contains(q) | Order::buyer_email.contains(q));
    }
    let orders_paginator = orders_query
        .order_by(Order::created_at.desc())
        .order_by(Order::id.desc())
        .paginate(ORDERS_PER_PAGE)
        .page_name("orders_page")
        .await?
        .with_query_string();

    let orders_pagination = PaginationMeta {
        current_page: orders_paginator.current_page(),
        last_page: orders_paginator.last_page(),
        per_page: orders_paginator.per_page(),
        total: orders_paginator.total(),
        previous_page_url: orders_paginator.previous_page_url(),
        next_page_url: orders_paginator.next_page_url(),
    };
    let order_records = orders_paginator.into_items();

    let mut attendees_query = Ticket::query().filter(Ticket::event_id.eq(event.id));
    if let Some(ref q) = attendees_q {
        attendees_query = attendees_query
            .filter(Ticket::code.contains(q) | Ticket::attendee_name.contains(q) | Ticket::attendee_email.contains(q));
    }
    let attendees_paginator = attendees_query
        .order_by(Ticket::id.desc())
        .paginate(ATTENDEES_PER_PAGE)
        .page_name("attendees_page")
        .await?
        .with_query_string();

    let attendees_pagination = PaginationMeta {
        current_page: attendees_paginator.current_page(),
        last_page: attendees_paginator.last_page(),
        per_page: attendees_paginator.per_page(),
        total: attendees_paginator.total(),
        previous_page_url: attendees_paginator.previous_page_url(),
        next_page_url: attendees_paginator.next_page_url(),
    };
    let ticket_records = attendees_paginator.into_items();

    let ticket_order_ids: Vec<i64> = ticket_records
        .iter()
        .map(|t| t.order_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let order_statuses: HashMap<i64, OrderStatus> = if ticket_order_ids.is_empty() {
        HashMap::new()
    } else {
        Order::query()
            .filter(Order::event_id.eq(event.id) & Order::id.is_in(ticket_order_ids))
            .get()
            .await?
            .into_iter()
            .map(|o| (o.id, o.status))
            .collect()
    };

    let mut relevant_order_ids: HashSet<i64> = order_records.iter().map(|o| o.id).collect();
    for order in &pending_order_records {
        relevant_order_ids.insert(order.id);
    }
    for order in &refund_order_records {
        relevant_order_ids.insert(order.id);
    }
    for ticket in &ticket_records {
        relevant_order_ids.insert(ticket.order_id);
    }

    let mut answers_by_order: HashMap<i64, Vec<OrderAnswerView>> = HashMap::new();
    let mut addons_by_order: HashMap<i64, Vec<OrderAddonView>> = HashMap::new();
    if !relevant_order_ids.is_empty() {
        let ids: Vec<i64> = relevant_order_ids.into_iter().collect();
        let answer_records = OrderAnswer::query()
            .filter(OrderAnswer::order_id.is_in(ids.clone()))
            .order_by(OrderAnswer::id.asc())
            .get()
            .await?;

        for answer in &answer_records {
            answers_by_order
                .entry(answer.order_id)
                .or_default()
                .push(OrderAnswerView::from(answer));
        }

        let addon_records = OrderAddon::query()
            .filter(OrderAddon::order_id.is_in(ids))
            .order_by(OrderAddon::id.asc())
            .get()
            .await?;
        for addon in addon_records {
            addons_by_order
                .entry(addon.order_id)
                .or_default()
                .push(OrderAddonView::from(addon));
        }
    }

    let pending_orders: Vec<OrderRow> = pending_order_records
        .into_iter()
        .map(|o| build_order_row(o, &tier_names, &answers_by_order, &addons_by_order))
        .collect();

    let refund_orders: Vec<OrderRow> = refund_order_records
        .into_iter()
        .map(|o| build_order_row(o, &tier_names, &answers_by_order, &addons_by_order))
        .collect();

    let orders_list: Vec<OrderRow> = order_records
        .into_iter()
        .map(|o| build_order_row(o, &tier_names, &answers_by_order, &addons_by_order))
        .collect();

    let session_check_ins_map = if sessions.is_empty() {
        HashMap::new()
    } else {
        let ticket_ids: Vec<i64> = ticket_records.iter().map(|t| t.id).collect();
        check_in_actions::session_check_ins_by_ticket(event.id, &ticket_ids).await?
    };

    let attendees: Vec<AttendeeRow> = ticket_records
        .into_iter()
        .map(|t| {
            let answers = answers_by_order.get(&t.order_id).cloned().unwrap_or_default();
            let session_check_ins = session_check_ins_map.get(&t.id).cloned().unwrap_or_default();
            AttendeeRow {
                id: t.id,
                order_id: t.order_id,
                code: t.code,
                attendee_name: t.attendee_name,
                attendee_email: t.attendee_email,
                tier_name: tier_names
                    .get(&t.ticket_tier_id)
                    .cloned()
                    .unwrap_or_else(|| "General".to_owned()),
                checked_in_at: t.checked_in_at.map(|ts| ts.to_string()),
                session_check_ins,
                transfer_count: t.transfer_count,
                transferred_at: t.transferred_at.map(|ts| ts.to_string()),
                is_voided: order_statuses.get(&t.order_id).copied() != Some(OrderStatus::Paid),
                answers,
            }
        })
        .collect();

    let revenue_sen: i64 = Order::query()
        .filter(Order::event_id.eq(event.id) & Order::status.eq(OrderStatus::Paid))
        .sum(Order::total_sen)
        .await?
        .unwrap_or(0);

    let (tickets_issued, tickets_checked_in) = check_in_actions::paid_check_in_stats(event.id).await?;

    let undo_audit_records = CheckInAudit::query()
        .filter(CheckInAudit::event_id.eq(event.id) & CheckInAudit::action.eq(CheckInAuditAction::Undone))
        .order_by(CheckInAudit::occurred_at.desc())
        .order_by(CheckInAudit::id.desc())
        .limit(20)
        .get()
        .await?;

    let audit_ticket_ids: Vec<i64> = undo_audit_records
        .iter()
        .map(|audit| audit.ticket_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let audit_tickets: HashMap<i64, (String, String)> = if audit_ticket_ids.is_empty() {
        HashMap::new()
    } else {
        Ticket::query()
            .filter(Ticket::event_id.eq(event.id) & Ticket::id.is_in(audit_ticket_ids))
            .get()
            .await?
            .into_iter()
            .map(|t| (t.id, (t.code, t.attendee_name)))
            .collect()
    };

    let recent_undo_audits: Vec<CheckInAuditView> = undo_audit_records
        .into_iter()
        .map(|audit| {
            let (code, name) = audit_tickets
                .get(&audit.ticket_id)
                .cloned()
                .unwrap_or_else(|| ("UNKNOWN".to_owned(), "Unknown Attendee".to_owned()));
            CheckInAuditView::from_model(audit, code, name)
        })
        .collect();

    let recent_ticket_transfers: Vec<TicketTransferView> = TicketTransfer::query()
        .filter(TicketTransfer::event_id.eq(event.id))
        .order_by(TicketTransfer::transferred_at.desc())
        .order_by(TicketTransfer::id.desc())
        .limit(20)
        .get()
        .await?
        .into_iter()
        .map(TicketTransferView::from)
        .collect();

    let waitlist_count = WaitlistEntry::query()
        .filter(WaitlistEntry::event_id.eq(event.id))
        .count()
        .await?;

    let unnotified_waitlist_count = WaitlistEntry::query()
        .filter(WaitlistEntry::event_id.eq(event.id) & WaitlistEntry::notified_at.is_null())
        .count()
        .await?;

    let waitlist_entries: Vec<WaitlistEntryView> = WaitlistEntry::query()
        .filter(WaitlistEntry::event_id.eq(event.id))
        .order_by(WaitlistEntry::created_at.desc())
        .order_by(WaitlistEntry::id.desc())
        .limit(100)
        .get()
        .await?
        .into_iter()
        .map(|entry| {
            let tier_name = entry
                .ticket_tier_id
                .and_then(|tier_id| tier_names.get(&tier_id).cloned());
            WaitlistEntryView::from_entry(entry, tier_name)
        })
        .collect();

    let paid_recipient_count = EventBroadcast::recipient_emails(event.id).await?.len();

    let broadcasts: Vec<EventBroadcastView> = EventBroadcast::query()
        .filter(EventBroadcast::event_id.eq(event.id))
        .order_by(EventBroadcast::created_at.desc())
        .order_by(EventBroadcast::id.desc())
        .limit(50)
        .get()
        .await?
        .into_iter()
        .map(EventBroadcastView::from)
        .collect();

    let signed_scanner_url = url::temporary_signed_route(check_ins::index, 24.hours(), &event)?;
    let public_event_url = url::to(&format!("/events/{}", event.slug));
    let webhook_url = match event.payment_provider.as_str() {
        "stripe" => Some(url::to("/api/webhooks/stripe/checkout")),
        "toyyibpay" => Some(url::to("/api/webhooks/toyyibpay/checkout")),
        "billplz" => Some(url::to("/api/webhooks/billplz/checkout")),
        "hitpay" => Some(url::to("/api/webhooks/hitpay/checkout")),
        "free" | "manual_qr" | "sandbox" => None,
        other => Some(url::to(&format!("/api/webhooks/{other}"))),
    };

    let now_ts = laravel::now().timestamp();
    let total_allocated = Event::total_allocated(&tiers);
    let shared_remaining = event.shared_remaining(&tiers);
    let event_analytics = analytics::for_event_with_tiers(&event, &tiers).await?;
    let tier_rows: Vec<OrganizerTierRow> = tiers
        .into_iter()
        .map(|tier| {
            let effective_remaining = tier.effective_remaining(shared_remaining);
            let sales_status = tier.sales_status_at(now_ts, shared_remaining);
            OrganizerTierRow {
                id: tier.id,
                event_id: tier.event_id,
                name: tier.name,
                description: tier.description,
                price_sen: tier.price_sen,
                capacity: tier.capacity,
                remaining: tier.remaining,
                effective_remaining,
                max_per_order: tier.max_per_order,
                sort_order: tier.sort_order,
                sales_start_at: tier.sales_start_at.map(|ts| ts.to_string()),
                sales_end_at: tier.sales_end_at.map(|ts| ts.to_string()),
                is_hidden: tier.is_hidden,
                access_code: tier.access_code,
                sales_status,
            }
        })
        .collect();

    let webhook_endpoints_raw = WebhookEndpoint::query()
        .filter(WebhookEndpoint::event_id.eq(event.id))
        .order_by(WebhookEndpoint::created_at.desc())
        .order_by(WebhookEndpoint::id.desc())
        .get()
        .await?;
    let endpoint_urls: HashMap<i64, String> = webhook_endpoints_raw
        .iter()
        .map(|endpoint| (endpoint.id, endpoint.url.clone()))
        .collect();
    let webhook_endpoints: Vec<WebhookEndpointView> = webhook_endpoints_raw
        .into_iter()
        .map(WebhookEndpointView::from)
        .collect();

    let webhook_deliveries: Vec<WebhookDeliveryView> = WebhookDelivery::query()
        .filter(WebhookDelivery::event_id.eq(event.id))
        .order_by(WebhookDelivery::created_at.desc())
        .order_by(WebhookDelivery::id.desc())
        .limit(25)
        .get()
        .await?
        .into_iter()
        .map(|delivery| {
            let url = endpoint_urls
                .get(&delivery.webhook_endpoint_id)
                .cloned()
                .unwrap_or_else(|| "Deleted endpoint".to_owned());
            WebhookDeliveryView::from_delivery(delivery, url)
        })
        .collect();

    let reminders_sent_count = db::query!(
        "SELECT COUNT(*)
         FROM tickets
         INNER JOIN orders ON orders.id = tickets.order_id
         WHERE tickets.event_id = {event.id}
           AND orders.status = 'paid'
           AND tickets.reminder_sent_at IS NOT NULL"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0)
    .max(0) as u64;
    let reminders_pending_count = tickets_issued.saturating_sub(reminders_sent_count);
    let can_publish_events = user.can_publish_events(&ticketing);

    let event_series = match event.series_id {
        Some(series_id) => match EventSeries::find(series_id).await? {
            Some(series) => {
                let occurrences = Event::query()
                    .filter(Event::series_id.eq(Some(series_id)))
                    .order_by(Event::series_position.asc())
                    .order_by(Event::starts_at.asc())
                    .get()
                    .await?
                    .into_iter()
                    .map(|row| EventSeriesOccurrenceView::from_event(row, event.id))
                    .collect();
                Some(EventSeriesView {
                    id: series.id,
                    title: series.title,
                    cadence: series.cadence,
                    occurrences,
                })
            }
            None => None,
        },
        None => None,
    };

    let paid_order_ids: Vec<i64> = Order::query()
        .filter(Order::event_id.eq(event.id) & Order::status.eq(OrderStatus::Paid))
        .pluck(Order::id)
        .await?;
    let mut sold_by_addon: HashMap<i64, u64> = HashMap::new();
    if !paid_order_ids.is_empty() {
        let paid_addons = OrderAddon::query()
            .filter(OrderAddon::order_id.is_in(paid_order_ids))
            .get()
            .await?;
        for row in paid_addons {
            if let Some(addon_id) = row.event_addon_id {
                *sold_by_addon.entry(addon_id).or_insert(0) += row.quantity.max(0) as u64;
            }
        }
    }
    let event_addons: Vec<EventAddonView> = EventAddon::query()
        .filter(EventAddon::event_id.eq(event.id))
        .order_by(EventAddon::sort_order.asc())
        .order_by(EventAddon::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|addon| {
            let sold = sold_by_addon.get(&addon.id).copied().unwrap_or(0);
            EventAddonView::from_model(addon, sold)
        })
        .collect();

    let bulk_batch_records = BulkBatch::query()
        .filter(BulkBatch::event_id.eq(event.id))
        .order_by(BulkBatch::created_at.desc())
        .order_by(BulkBatch::id.desc())
        .get()
        .await?;
    let bulk_order_ids: Vec<i64> = bulk_batch_records.iter().map(|b| b.order_id).collect();
    let bulk_order_refs: HashMap<i64, String> = if bulk_order_ids.is_empty() {
        HashMap::new()
    } else {
        Order::query()
            .filter(Order::id.is_in(bulk_order_ids))
            .get()
            .await?
            .into_iter()
            .map(|o| (o.id, o.reference))
            .collect()
    };
    let mut bulk_batches = Vec::with_capacity(bulk_batch_records.len());
    for batch in bulk_batch_records {
        let tier_name = tier_names
            .get(&batch.ticket_tier_id)
            .cloned()
            .unwrap_or_else(|| "General".to_owned());
        let order_reference = bulk_order_refs.get(&batch.order_id).cloned().unwrap_or_default();
        let claim_url = url::to(&format!("/claim/{}", batch.claim_token));
        let invoice_url = url::signed_route(bulk_batch_invoices::show, &batch)?;
        let invoice_pdf_url = url::signed_route(bulk_batch_invoices::pdf, &batch)?;
        bulk_batches.push(BulkBatchView::from_model(
            batch,
            tier_name,
            order_reference,
            claim_url,
            invoice_url,
            invoice_pdf_url,
        ));
    }

    let members: Vec<EventMemberView> = if can_manage_team {
        let member_records = EventMember::query()
            .filter(EventMember::event_id.eq(event.id))
            .order_by(EventMember::created_at.asc())
            .order_by(EventMember::id.asc())
            .get()
            .await?;
        let user_ids: Vec<i64> = member_records.iter().map(|m| m.user_id).collect();
        let users_by_id: HashMap<i64, User> = if user_ids.is_empty() {
            HashMap::new()
        } else {
            User::query()
                .filter(User::id.is_in(user_ids))
                .get()
                .await?
                .into_iter()
                .map(|u| (u.id, u))
                .collect()
        };
        member_records
            .into_iter()
            .filter_map(|member| {
                let account = users_by_id.get(&member.user_id)?;
                Some(EventMemberView {
                    id: member.id,
                    user_id: member.user_id,
                    name: account.name.clone(),
                    email: account.email.clone(),
                    role: member.role,
                    created_at: member.created_at.to_string(),
                })
            })
            .collect()
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "Dashboard/EventShow",
        props! {
            event,
            tiers => tier_rows,
            sessions,
            addons => event_addons,
            bulkBatches => bulk_batches,
            analytics => event_analytics,
            eventSeries => event_series,
            members,
            permissions => json!({
                "canManageEvent": can_manage_event,
                "canManageFinance": true,
                "canManageTeam": can_manage_team,
                "canDeleteEvent": can_delete_event,
            }),
            canPublishEvents => can_publish_events,
            capacitySummary => json!({
                "maxCapacity": event.max_capacity,
                "totalAllocated": total_allocated,
                "sharedRemaining": shared_remaining,
            }),
            reminderSummary => json!({
                "enabled": event.send_reminders,
                "sentCount": reminders_sent_count,
                "pendingCount": reminders_pending_count,
            }),
            webhookEndpoints => if can_manage_event { webhook_endpoints } else { Vec::new() },
            webhookDeliveries => if can_manage_event { webhook_deliveries } else { Vec::new() },
            questions,
            promoCodes => promo_codes,
            pendingOrders => pending_orders,
            refundOrders => refund_orders,
            orders => orders_list,
            ordersPagination => orders_pagination,
            attendees,
            attendeesPagination => attendees_pagination,
            recentUndoAudits => recent_undo_audits,
            recentTicketTransfers => recent_ticket_transfers,
            filters => json!({
                "ordersQ": orders_q.unwrap_or_default(),
                "attendeesQ": attendees_q.unwrap_or_default(),
            }),
            waitlistEntries => waitlist_entries,
            waitlistCount => waitlist_count,
            unnotifiedWaitlistCount => unnotified_waitlist_count,
            paidRecipientCount => paid_recipient_count,
            broadcasts,
            stats => json!({
                "revenueSen": revenue_sen,
                "ticketsIssued": tickets_issued,
                "ticketsCheckedIn": tickets_checked_in,
            }),
            links => json!({
                "signedScannerUrl": signed_scanner_url,
                "publicEventUrl": public_event_url,
                "embedUrl": url::to(&format!("/embed/events/{}", event.slug)),
                "webhookUrl": if can_manage_event { webhook_url } else { None },
                "csvExportUrl": format!("/dashboard/events/{}/attendees.csv", event.slug),
                "ordersCsvUrl": format!("/dashboard/events/{}/orders.csv", event.slug),
                "checkInsCsvUrl": format!("/dashboard/events/{}/check-ins.csv", event.slug),
            }),
        },
    ))
}

fn build_order_row(
    o: Order,
    tier_names: &HashMap<i64, String>,
    answers_by_order: &HashMap<i64, Vec<OrderAnswerView>>,
    addons_by_order: &HashMap<i64, Vec<OrderAddonView>>,
) -> OrderRow {
    let receipt_image_url = o
        .receipt_image_path
        .as_deref()
        .map(|_| format!("/orders/{}/receipt-image", o.reference));
    let invoice_url = o.is_paid().then(|| format!("/orders/{}/invoice.pdf", o.reference));
    let answers = answers_by_order.get(&o.id).cloned().unwrap_or_default();
    let addons = addons_by_order.get(&o.id).cloned().unwrap_or_default();

    OrderRow {
        id: o.id,
        reference: o.reference,
        buyer_name: o.buyer_name,
        buyer_email: o.buyer_email,
        tier_name: tier_names
            .get(&o.ticket_tier_id)
            .cloned()
            .unwrap_or_else(|| "General".to_owned()),
        quantity: o.quantity,
        promo_code: o.promo_code,
        discount_sen: o.discount_sen,
        addons_total_sen: o.addons_total_sen,
        tax_sen: o.tax_sen,
        total_sen: o.total_sen,
        status: o.status,
        is_comp: o.is_comp,
        voided_at: o.voided_at.map(|ts| ts.to_string()),
        void_reason: o.void_reason,
        needs_refund_at: o.needs_refund_at.map(|ts| ts.to_string()),
        needs_refund_ref: o.needs_refund_ref,
        receipt_note: o.receipt_note,
        receipt_image_url,
        invoice_url,
        payment_provider: o.payment_provider,
        created_at: o.created_at.to_string(),
        answers,
        addons,
    }
}

fn trimmed_opt(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
}
