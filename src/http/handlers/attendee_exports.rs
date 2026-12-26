use std::collections::{HashMap, HashSet};

use laravel::auth::Authenticated;
use laravel::http::header;
use laravel::prelude::*;

use crate::models::{
    Event, EventPolicy, EventQuestion, Order, OrderAddon, OrderAnswer, OrderStatus, Ticket, TicketTier, User,
};

#[laravel::query]
pub struct AttendeeExportQuery {
    #[default]
    pub include_voided: bool,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    event: Event,
    Query(query): Query<AttendeeExportQuery>,
) -> laravel::Result<impl IntoResponse> {
    user.authorize(EventPolicy::manage, &event).await?;

    let tiers = TicketTier::query()
        .filter(TicketTier::event_id.eq(event.id))
        .get()
        .await?;
    let tier_names: HashMap<i64, String> = tiers.into_iter().map(|t| (t.id, t.name)).collect();

    let questions = EventQuestion::query()
        .filter(EventQuestion::event_id.eq(event.id))
        .order_by(EventQuestion::sort_order.asc())
        .order_by(EventQuestion::id.asc())
        .get()
        .await?;

    let tickets = Ticket::query()
        .filter(Ticket::event_id.eq(event.id))
        .order_by(Ticket::id.asc())
        .get()
        .await?;

    let orders = Order::query().filter(Order::event_id.eq(event.id)).get().await?;
    let order_statuses: HashMap<i64, OrderStatus> = orders.into_iter().map(|o| (o.id, o.status)).collect();

    let exported_tickets: Vec<Ticket> = tickets
        .into_iter()
        .filter(|ticket| query.include_voided || order_statuses.get(&ticket.order_id) == Some(&OrderStatus::Paid))
        .collect();

    let order_ids: Vec<i64> = exported_tickets
        .iter()
        .map(|ticket| ticket.order_id)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();

    let answers = if order_ids.is_empty() {
        Vec::new()
    } else {
        OrderAnswer::query()
            .filter(OrderAnswer::order_id.is_in(order_ids.clone()))
            .order_by(OrderAnswer::id.asc())
            .get()
            .await?
    };

    let order_addons = if order_ids.is_empty() {
        Vec::new()
    } else {
        OrderAddon::query()
            .filter(OrderAddon::order_id.is_in(order_ids))
            .order_by(OrderAddon::id.asc())
            .get()
            .await?
    };
    let mut addons_by_order: HashMap<i64, Vec<String>> = HashMap::new();
    for item in order_addons {
        addons_by_order
            .entry(item.order_id)
            .or_default()
            .push(format!("{} × {}", item.addon_name, item.quantity));
    }
    let has_addons_col = !addons_by_order.is_empty();

    let (question_headers, answers_by_order) = build_answer_columns(&questions, &answers);

    let mut headers: Vec<String> = vec![
        "code".to_owned(),
        "attendee_name".to_owned(),
        "attendee_email".to_owned(),
        "tier".to_owned(),
        "order_status".to_owned(),
        "checked_in_at".to_owned(),
    ];
    if has_addons_col {
        headers.push("addons".to_owned());
    }
    headers.extend(question_headers);

    let mut csv = headers.iter().map(|h| escape_csv(h)).collect::<Vec<_>>().join(",");
    csv.push('\n');

    let fixed_col_count = if has_addons_col { 7 } else { 6 };
    let question_col_count = headers.len() - fixed_col_count;

    for ticket in exported_tickets {
        let status = order_statuses.get(&ticket.order_id).copied();

        let order_status = match status {
            Some(OrderStatus::Paid) => "paid",
            Some(OrderStatus::Voided) => "voided",
            Some(OrderStatus::Cancelled) => "cancelled",
            Some(OrderStatus::Expired) => "expired",
            Some(OrderStatus::Pending) => "pending",
            None => "unknown",
        };
        let tier = tier_names
            .get(&ticket.ticket_tier_id)
            .map(String::as_str)
            .unwrap_or("General");
        let checked_in = ticket.checked_in_at.map(|ts| ts.to_string()).unwrap_or_default();

        let mut row = vec![
            escape_csv(&ticket.code),
            escape_csv(&ticket.attendee_name),
            escape_csv(&ticket.attendee_email),
            escape_csv(tier),
            escape_csv(order_status),
            escape_csv(&checked_in),
        ];
        if has_addons_col {
            let summary = addons_by_order
                .get(&ticket.order_id)
                .map(|items| items.join("; "))
                .unwrap_or_default();
            row.push(escape_csv(&summary));
        }

        let order_answers = answers_by_order.get(&ticket.order_id);
        for col_index in 0..question_col_count {
            let value = order_answers
                .and_then(|cols| cols.get(&col_index))
                .map(String::as_str)
                .unwrap_or("");
            row.push(escape_csv(value));
        }

        csv.push_str(&row.join(","));
        csv.push('\n');
    }

    let safe_slug: String = event
        .slug
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let filename = if safe_slug.is_empty() { "event" } else { &safe_slug };
    let disposition = format!("attachment; filename=\"{filename}-attendees.csv\"");

    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_owned()),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        csv,
    ))
}

type AnswerColumns = (Vec<String>, HashMap<i64, HashMap<usize, String>>);

fn build_answer_columns(questions: &[EventQuestion], answers: &[OrderAnswer]) -> AnswerColumns {
    let mut headers = Vec::with_capacity(questions.len());
    let mut col_by_question_id = HashMap::new();
    let mut col_by_label = HashMap::new();

    for question in questions {
        let index = headers.len();
        headers.push(question.label.clone());
        col_by_question_id.insert(question.id, index);
        col_by_label.entry(question.label.clone()).or_insert(index);
    }

    // Track explicit question_id matches so deleted-label fallbacks never overwrite renamed live answers.
    let mut direct_matches: HashSet<(i64, usize)> = HashSet::new();
    let mut answers_by_order: HashMap<i64, HashMap<usize, String>> = HashMap::new();

    for answer in answers {
        if let Some(question_id) = answer.event_question_id
            && let Some(&col_index) = col_by_question_id.get(&question_id)
        {
            direct_matches.insert((answer.order_id, col_index));
            answers_by_order
                .entry(answer.order_id)
                .or_default()
                .insert(col_index, answer.answer_value.clone());
            continue;
        }

        let col_index = *col_by_label.entry(answer.question_label.clone()).or_insert_with(|| {
            let index = headers.len();
            headers.push(answer.question_label.clone());
            index
        });

        if !direct_matches.contains(&(answer.order_id, col_index)) {
            answers_by_order
                .entry(answer.order_id)
                .or_default()
                .insert(col_index, answer.answer_value.clone());
        }
    }

    (headers, answers_by_order)
}

fn escape_csv(value: &str) -> String {
    // Neutralize spreadsheet formula injection when opened in Excel or Google Sheets.
    let neutralized = match value.chars().next() {
        Some('=' | '+' | '-' | '@' | '\t' | '\r') => format!("'{value}"),
        _ => value.to_owned(),
    };

    if neutralized.contains(',')
        || neutralized.contains('"')
        || neutralized.contains('\n')
        || neutralized.contains('\r')
    {
        format!("\"{}\"", neutralized.replace('"', "\"\""))
    } else {
        neutralized
    }
}
