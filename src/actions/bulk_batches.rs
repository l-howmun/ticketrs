use std::collections::HashSet;

use laravel::db;
use laravel::mail;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};

use crate::actions::orders::{self, VoidOutcome};
use crate::mail::BulkTicketClaimedMail;
use crate::models::{BulkBatch, BulkBatchStatus, Event, Order, OrderStatus, Ticket, TicketTier};
use crate::services::ticket_signer;

pub const MAX_BULK_QUANTITY: i32 = 500;
pub const MAX_CSV_BYTES: usize = 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum BulkBatchError {
    #[error("Quantity must be between 1 and {MAX_BULK_QUANTITY} seats.")]
    InvalidQuantity,
    #[error("Unit price cannot be negative.")]
    InvalidPrice,
    #[error("The selected ticket tier does not belong to this event.")]
    TierNotFound,
    #[error("Not enough seats remaining for this bulk allocation.")]
    SoldOut,
    #[error("Bulk batch not found for this event.")]
    NotFound,
    #[error("Only invoiced batches can be marked paid.")]
    InvalidState(&'static str),
    #[error("{0}")]
    Unexpected(laravel::Error),
}

impl From<laravel::Error> for BulkBatchError {
    fn from(err: laravel::Error) -> Self {
        Self::Unexpected(err)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ClaimError {
    #[error("Claim link not found.")]
    NotFound,
    #[error("This sponsor batch has not been paid yet.")]
    NotPaid,
    #[error("Claiming is currently paused for this sponsor batch.")]
    Paused,
    #[error("All seats in this sponsor batch have already been claimed.")]
    Full,
    #[error("This email address has already claimed a seat in this batch.")]
    DuplicateEmail,
    #[error("{0}")]
    Unexpected(laravel::Error),
}

impl From<laravel::Error> for ClaimError {
    fn from(err: laravel::Error) -> Self {
        Self::Unexpected(err)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CsvAttendeeRow {
    pub name: String,
    pub email: String,
}

#[derive(Debug, thiserror::Error)]
pub enum CsvImportError {
    #[error("Batch not found for this event.")]
    NotFound,
    #[error("Only paid batches can import attendees.")]
    NotPaid,
    #[error("{0}")]
    InvalidFormat(String),
    #[error("Importing {requested} attendee(s) exceeds the {remaining} remaining seat(s) in this batch.")]
    ExceedsRemaining { requested: usize, remaining: i32 },
    #[error("Attendee email '{0}' already has a ticket in this batch.")]
    DuplicateEmail(String),
    #[error("{0}")]
    Unexpected(laravel::Error),
}

impl From<laravel::Error> for CsvImportError {
    fn from(err: laravel::Error) -> Self {
        Self::Unexpected(err)
    }
}

pub struct CreateBulkBatchRequest {
    pub event_id: i64,
    pub ticket_tier_id: i64,
    pub company_name: String,
    pub contact_name: String,
    pub contact_email: String,
    pub billing_tax_id: Option<String>,
    pub billing_address: Option<String>,
    pub purchase_order_ref: Option<String>,
    pub notes: Option<String>,
    pub quantity: i32,
    pub unit_price_sen: Option<i64>,
    pub due_at: Option<Timestamp>,
}

pub struct ClaimedSeat {
    pub batch: BulkBatch,
    pub ticket: Ticket,
}

pub async fn create_batch(req: CreateBulkBatchRequest) -> Result<BulkBatch, BulkBatchError> {
    if !(1..=MAX_BULK_QUANTITY).contains(&req.quantity) {
        return Err(BulkBatchError::InvalidQuantity);
    }

    let tier = TicketTier::query()
        .filter(TicketTier::id.eq(req.ticket_tier_id) & TicketTier::event_id.eq(req.event_id))
        .first()
        .await?
        .ok_or(BulkBatchError::TierNotFound)?;

    let unit_price_sen = req.unit_price_sen.unwrap_or(tier.price_sen);
    if unit_price_sen < 0 {
        return Err(BulkBatchError::InvalidPrice);
    }
    let subtotal_sen = unit_price_sen
        .checked_mul(i64::from(req.quantity))
        .ok_or(BulkBatchError::InvalidPrice)?;

    let now = laravel::now();
    let now_ts = now.timestamp();
    let hold_expires_at = req.due_at.unwrap_or_else(|| now.plus(30.days()).timestamp());
    let order_ref = orders::generate_order_reference();
    let batch_code = generate_batch_code();
    let claim_token = generate_claim_token();

    let created: Option<BulkBatch> = db::transaction_with_attempts(5, async |tx| {
        db::query!(tx, "UPDATE events SET updated_at = {now_ts} WHERE id = {req.event_id}")
            .update()
            .await?;

        let current_event = Event::find_or_fail(req.event_id).await?;
        let (tax_sen, total_sen) = if current_event.is_free {
            (0_i64, subtotal_sen)
        } else {
            orders::compute_tax_sen(subtotal_sen, current_event.tax_rate_bps, current_event.tax_inclusive)
        };
        if let Some(max_capacity) = current_event.max_capacity {
            let allocated = db::query!(
                tx,
                "SELECT COALESCE(SUM(capacity - remaining), 0) FROM ticket_tiers WHERE event_id = {req.event_id}"
            )
            .scalar::<i64>()
            .await?
            .unwrap_or(0);

            if allocated + i64::from(req.quantity) > i64::from(max_capacity) {
                return Ok(None);
            }
        }

        let updated = db::query!(
            tx,
            "UPDATE ticket_tiers
             SET remaining = remaining - {req.quantity}, updated_at = {now_ts}
             WHERE id = {tier.id} AND event_id = {req.event_id} AND remaining >= {req.quantity}"
        )
        .update()
        .await?;

        if updated == 0 {
            return Ok(None);
        }

        let order = create!(Order {
            reference: order_ref.clone(),
            event_id: req.event_id,
            ticket_tier_id: tier.id,
            buyer_name: req.contact_name.clone(),
            buyer_email: req.contact_email.clone(),
            quantity: req.quantity,
            unit_price_sen,
            tax_sen,
            total_sen,
            status: OrderStatus::Pending,
            hold_expires_at,
            is_bulk_invoice: true,
            payment_provider: Some("company_invoice".to_owned()),
        })
        .await?;

        let batch = create!(BulkBatch {
            code: batch_code.clone(),
            event_id: req.event_id,
            ticket_tier_id: tier.id,
            order_id: order.id,
            company_name: req.company_name.clone(),
            contact_name: req.contact_name.clone(),
            contact_email: req.contact_email.clone(),
            billing_tax_id: req.billing_tax_id.clone(),
            billing_address: req.billing_address.clone(),
            purchase_order_ref: req.purchase_order_ref.clone(),
            notes: req.notes.clone(),
            quantity: req.quantity,
            claimed_count: 0_i32,
            unit_price_sen,
            tax_sen,
            total_sen,
            status: BulkBatchStatus::Invoiced,
            due_at: req.due_at,
            claim_token: claim_token.clone(),
            claims_enabled: true,
        })
        .await?;

        Ok(Some(batch))
    })
    .await?;

    created.ok_or(BulkBatchError::SoldOut)
}

pub async fn mark_paid(batch_id: i64, event_id: i64, payment_ref: Option<String>) -> Result<BulkBatch, BulkBatchError> {
    let now_ts = laravel::now().timestamp();
    let trimmed_ref = payment_ref.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());

    let result: Result<BulkBatch, BulkBatchError> = db::transaction_with_attempts(5, async |tx| {
        let Some(batch) = BulkBatch::query()
            .filter(BulkBatch::id.eq(batch_id) & BulkBatch::event_id.eq(event_id))
            .first()
            .await?
        else {
            return Ok(Err(BulkBatchError::NotFound));
        };

        let updated = db::query!(
            tx,
            "UPDATE bulk_batches
             SET status = 'paid', paid_at = {now_ts}, updated_at = {now_ts}
             WHERE id = {batch.id} AND event_id = {event_id} AND status = 'invoiced'"
        )
        .update()
        .await?;

        if updated == 0 {
            return Ok(Err(BulkBatchError::InvalidState(
                "Only invoiced batches can be marked paid.",
            )));
        }

        let effective_ref = trimmed_ref.clone().unwrap_or_else(|| format!("INV-{}", batch.code));

        db::query!(
            tx,
            "UPDATE orders
             SET status = 'paid',
                 paid_at = {now_ts},
                 payment_provider = 'company_invoice',
                 payment_ref = {effective_ref},
                 updated_at = {now_ts}
             WHERE id = {batch.order_id} AND event_id = {event_id} AND status = 'pending'"
        )
        .update()
        .await?;

        Ok(Ok(BulkBatch::find_or_fail(batch.id).await?))
    })
    .await?;

    result
}

pub async fn void_or_cancel(batch_id: i64, event_id: i64, reason: Option<String>) -> Result<BulkBatch, BulkBatchError> {
    let Some(batch) = BulkBatch::query()
        .filter(BulkBatch::id.eq(batch_id) & BulkBatch::event_id.eq(event_id))
        .first()
        .await?
    else {
        return Err(BulkBatchError::NotFound);
    };

    match batch.status {
        BulkBatchStatus::Invoiced => {
            let now_ts = laravel::now().timestamp();
            let cancelled = db::transaction_with_attempts(5, async |tx| {
                let updated = db::query!(
                    tx,
                    "UPDATE bulk_batches
                     SET status = 'cancelled', updated_at = {now_ts}
                     WHERE id = {batch.id} AND event_id = {event_id} AND status = 'invoiced'"
                )
                .update()
                .await?;

                if updated == 0 {
                    return Ok(false);
                }

                db::query!(
                    tx,
                    "UPDATE orders
                     SET status = 'cancelled', updated_at = {now_ts}
                     WHERE id = {batch.order_id} AND event_id = {event_id} AND status = 'pending'"
                )
                .update()
                .await?;

                db::query!(
                    tx,
                    "UPDATE ticket_tiers
                     SET remaining = CASE
                         WHEN remaining + {batch.quantity} > capacity THEN capacity
                         ELSE remaining + {batch.quantity}
                     END,
                     updated_at = {now_ts}
                     WHERE id = {batch.ticket_tier_id} AND event_id = {event_id}"
                )
                .update()
                .await?;

                Ok(true)
            })
            .await?;

            if !cancelled {
                return Err(BulkBatchError::InvalidState(
                    "This sponsor batch can no longer be cancelled.",
                ));
            }

            if let Err(error) = crate::http::handlers::waitlists::dispatch_if_reopened(event_id).await {
                tracing::error!(event_id, %error, "Failed to dispatch waitlist notifications after cancelling bulk batch");
            }

            Ok(BulkBatch::find_or_fail(batch.id).await?)
        }
        BulkBatchStatus::Paid => match orders::void_paid_order(batch.order_id, event_id, reason).await? {
            VoidOutcome::Voided(_) => Ok(BulkBatch::find_or_fail(batch.id).await?),
            VoidOutcome::NotPaid(_) => Err(BulkBatchError::InvalidState(
                "The linked sponsor order is not paid and cannot be voided.",
            )),
            VoidOutcome::WrongEvent => Err(BulkBatchError::NotFound),
        },
        BulkBatchStatus::Voided | BulkBatchStatus::Cancelled => Err(BulkBatchError::InvalidState(
            "This sponsor batch is already voided or cancelled.",
        )),
    }
}

pub async fn claim_seat(token: &str, attendee_name: String, attendee_email: String) -> Result<ClaimedSeat, ClaimError> {
    let normalized_email = attendee_email.trim().to_ascii_lowercase();
    let normalized_name = attendee_name.trim().to_owned();
    let now_ts = laravel::now().timestamp();

    let tx_outcome: Result<(BulkBatch, Ticket), ClaimError> = db::transaction_with_attempts(5, async |tx| {
        let Some(batch) = BulkBatch::first_where(BulkBatch::claim_token.eq(token)).await? else {
            return Ok(Err(ClaimError::NotFound));
        };

        // Serialize concurrent claims on the parent bulk_batches row.
        db::query!(
            tx,
            "UPDATE bulk_batches SET updated_at = {now_ts} WHERE id = {batch.id}"
        )
        .update()
        .await?;

        let batch = BulkBatch::find_or_fail(batch.id).await?;
        if batch.status != BulkBatchStatus::Paid {
            return Ok(Err(ClaimError::NotPaid));
        }
        if !batch.claims_enabled {
            return Ok(Err(ClaimError::Paused));
        }
        if batch.claimed_count >= batch.quantity {
            return Ok(Err(ClaimError::Full));
        }

        let already_claimed = Ticket::query()
            .filter(Ticket::bulk_batch_id.eq(Some(batch.id)) & Ticket::attendee_email.eq(&normalized_email))
            .exists()
            .await?;
        if already_claimed {
            return Ok(Err(ClaimError::DuplicateEmail));
        }

        let is_enabled = true;
        let incremented = db::query!(
            tx,
            "UPDATE bulk_batches
             SET claimed_count = claimed_count + 1, updated_at = {now_ts}
             WHERE id = {batch.id}
               AND status = 'paid'
               AND claims_enabled = {is_enabled}
               AND claimed_count < quantity"
        )
        .update()
        .await?;

        if incremented == 0 {
            return Ok(Err(ClaimError::Full));
        }

        let code = orders::generate_ticket_code();
        let qr_payload = ticket_signer::sign(&code, batch.event_id, batch.ticket_tier_id);
        let ticket = create!(Ticket {
            code,
            order_id: batch.order_id,
            event_id: batch.event_id,
            ticket_tier_id: batch.ticket_tier_id,
            bulk_batch_id: Some(batch.id),
            attendee_name: normalized_name.clone(),
            attendee_email: normalized_email.clone(),
            qr_payload,
        })
        .await?;

        let updated_batch = BulkBatch::find_or_fail(batch.id).await?;
        Ok(Ok((updated_batch, ticket)))
    })
    .await?;

    let (batch, ticket) = tx_outcome?;
    send_claimed_ticket_email(&batch, &ticket).await;

    Ok(ClaimedSeat { batch, ticket })
}

pub async fn import_attendees(
    batch_id: i64,
    event_id: i64,
    rows: Vec<CsvAttendeeRow>,
) -> Result<Vec<Ticket>, CsvImportError> {
    if rows.is_empty() {
        return Err(CsvImportError::InvalidFormat(
            "No attendee rows found in CSV.".to_owned(),
        ));
    }

    let now_ts = laravel::now().timestamp();
    let tx_outcome: Result<(BulkBatch, Vec<Ticket>), CsvImportError> = db::transaction_with_attempts(5, async |tx| {
        let Some(batch) = BulkBatch::query()
            .filter(BulkBatch::id.eq(batch_id) & BulkBatch::event_id.eq(event_id))
            .first()
            .await?
        else {
            return Ok(Err(CsvImportError::NotFound));
        };

        db::query!(
            tx,
            "UPDATE bulk_batches SET updated_at = {now_ts} WHERE id = {batch.id}"
        )
        .update()
        .await?;

        let batch = BulkBatch::find_or_fail(batch.id).await?;
        if batch.status != BulkBatchStatus::Paid {
            return Ok(Err(CsvImportError::NotPaid));
        }

        let remaining = batch.remaining_claims();
        if rows.len() > remaining.max(0) as usize {
            return Ok(Err(CsvImportError::ExceedsRemaining {
                requested: rows.len(),
                remaining,
            }));
        }

        let existing_emails: HashSet<String> = Ticket::query()
            .filter(Ticket::bulk_batch_id.eq(Some(batch.id)))
            .pluck(Ticket::attendee_email)
            .await?
            .into_iter()
            .map(|e| e.trim().to_ascii_lowercase())
            .collect();

        for row in &rows {
            if existing_emails.contains(&row.email) {
                return Ok(Err(CsvImportError::DuplicateEmail(row.email.clone())));
            }
        }

        let count_i32 = rows.len() as i32;
        let updated = db::query!(
            tx,
            "UPDATE bulk_batches
                 SET claimed_count = claimed_count + {count_i32}, updated_at = {now_ts}
                 WHERE id = {batch.id}
                   AND status = 'paid'
                   AND claimed_count + {count_i32} <= quantity"
        )
        .update()
        .await?;

        if updated == 0 {
            return Ok(Err(CsvImportError::ExceedsRemaining {
                requested: rows.len(),
                remaining,
            }));
        }

        let mut tickets = Vec::with_capacity(rows.len());
        for row in &rows {
            let code = orders::generate_ticket_code();
            let qr_payload = ticket_signer::sign(&code, batch.event_id, batch.ticket_tier_id);
            let ticket = create!(Ticket {
                code,
                order_id: batch.order_id,
                event_id: batch.event_id,
                ticket_tier_id: batch.ticket_tier_id,
                bulk_batch_id: Some(batch.id),
                attendee_name: row.name.clone(),
                attendee_email: row.email.clone(),
                qr_payload,
            })
            .await?;
            tickets.push(ticket);
        }

        let updated_batch = BulkBatch::find_or_fail(batch.id).await?;
        Ok(Ok((updated_batch, tickets)))
    })
    .await?;

    let (batch, minted) = tx_outcome?;
    for ticket in &minted {
        send_claimed_ticket_email(&batch, ticket).await;
    }

    Ok(minted)
}

async fn send_claimed_ticket_email(batch: &BulkBatch, ticket: &Ticket) {
    let result = async {
        let event = Event::find_or_fail(batch.event_id).await?;
        let tier = TicketTier::find_or_fail(batch.ticket_tier_id).await?;
        let mailable = BulkTicketClaimedMail::for_claim(ticket, batch, &event, &tier)?;
        mail::to(&ticket.attendee_email).send(mailable).await
    }
    .await;

    if let Err(error) = result {
        tracing::error!(
            batch.code = batch.code.as_str(),
            ticket.code = ticket.code.as_str(),
            %error,
            "Failed to send BulkTicketClaimedMail"
        );
    }
}

/// Minimal RFC-4180 CSV parser expecting two columns (`name,email` or `attendee_name,attendee_email`).
pub fn parse_attendee_csv(raw: &str) -> Result<Vec<CsvAttendeeRow>, CsvImportError> {
    let stripped = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    let records = parse_rfc4180_records(stripped)?;
    if records.is_empty() {
        return Err(CsvImportError::InvalidFormat(
            "CSV input is empty. Provide at least one `name,email` row.".to_owned(),
        ));
    }

    let mut start_index = 0;
    if let Some((first_line_no, first_cols)) = records.first()
        && first_cols.len() >= 2
    {
        let c0 = first_cols[0].trim().to_ascii_lowercase();
        let c1 = first_cols[1].trim().to_ascii_lowercase();
        let looks_like_header =
            (c0 == "name" || c0 == "attendee_name" || c0 == "full_name") && (c1 == "email" || c1 == "attendee_email");
        if looks_like_header {
            start_index = 1;
            if records.len() == 1 {
                return Err(CsvImportError::InvalidFormat(format!(
                    "Line {first_line_no}: header found, but no attendee rows followed."
                )));
            }
        }
    }

    let mut rows = Vec::with_capacity(records.len().saturating_sub(start_index));
    let mut seen_emails = HashSet::new();

    for (line_no, cols) in records.into_iter().skip(start_index) {
        if cols.len() < 2 {
            return Err(CsvImportError::InvalidFormat(format!(
                "Line {line_no}: expected `name,email` columns."
            )));
        }
        let name = cols[0].trim();
        let email = cols[1].trim().to_ascii_lowercase();

        if name.is_empty() {
            return Err(CsvImportError::InvalidFormat(format!(
                "Line {line_no}: attendee name cannot be empty."
            )));
        }
        if name.chars().count() > 120 {
            return Err(CsvImportError::InvalidFormat(format!(
                "Line {line_no}: attendee name must be 120 characters or fewer."
            )));
        }
        if email.is_empty() || email.len() > 160 || !is_plausible_email(&email) {
            return Err(CsvImportError::InvalidFormat(format!(
                "Line {line_no}: '{email}' is not a valid email address."
            )));
        }
        if !seen_emails.insert(email.clone()) {
            return Err(CsvImportError::InvalidFormat(format!(
                "Line {line_no}: duplicate email '{email}' found in CSV."
            )));
        }

        rows.push(CsvAttendeeRow {
            name: name.to_owned(),
            email,
        });
    }

    if rows.is_empty() {
        return Err(CsvImportError::InvalidFormat(
            "No attendee rows found in CSV.".to_owned(),
        ));
    }

    Ok(rows)
}

fn parse_rfc4180_records(input: &str) -> Result<Vec<(usize, Vec<String>)>, CsvImportError> {
    let mut records = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;
    let mut line_no = 1_usize;
    let mut row_start_line = 1_usize;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            match ch {
                '"' => {
                    if chars.peek() == Some(&'"') {
                        chars.next();
                        current_field.push('"');
                    } else {
                        in_quotes = false;
                    }
                }
                '\n' => {
                    current_field.push('\n');
                    line_no += 1;
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    current_field.push('\n');
                    line_no += 1;
                }
                other => current_field.push(other),
            }
        } else {
            match ch {
                '"' if current_field.trim().is_empty() => {
                    current_field.clear();
                    in_quotes = true;
                }
                ',' => {
                    current_row.push(std::mem::take(&mut current_field));
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    current_row.push(std::mem::take(&mut current_field));
                    if current_row.iter().any(|c| !c.trim().is_empty()) {
                        records.push((row_start_line, std::mem::take(&mut current_row)));
                    } else {
                        current_row.clear();
                    }
                    line_no += 1;
                    row_start_line = line_no;
                }
                '\n' => {
                    current_row.push(std::mem::take(&mut current_field));
                    if current_row.iter().any(|c| !c.trim().is_empty()) {
                        records.push((row_start_line, std::mem::take(&mut current_row)));
                    } else {
                        current_row.clear();
                    }
                    line_no += 1;
                    row_start_line = line_no;
                }
                other => current_field.push(other),
            }
        }
    }

    if in_quotes {
        return Err(CsvImportError::InvalidFormat(format!(
            "Line {row_start_line}: unterminated quoted CSV field."
        )));
    }

    if !current_field.is_empty() || !current_row.is_empty() {
        current_row.push(current_field);
        if current_row.iter().any(|c| !c.trim().is_empty()) {
            records.push((row_start_line, current_row));
        }
    }

    Ok(records)
}

fn is_plausible_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    if local.is_empty() || domain.is_empty() || domain.contains('@') {
        return false;
    }
    if email.chars().any(char::is_whitespace) {
        return false;
    }
    domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}

fn generate_batch_code() -> String {
    let ulid = laravel::str::ulid().to_string().to_uppercase();
    format!("BLK-{}", &ulid[ulid.len() - 8..])
}

fn generate_claim_token() -> String {
    format!("{}{}", laravel::str::ulid(), laravel::str::ulid()).to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_csv_with_bom_header_crlf_and_quotes() {
        let input = "\u{FEFF}attendee_name,attendee_email\r\n\"Lim, Mei Ling\",MEI@CORP.MY\r\n\"Ali \"\"Boss\"\"\",ali@corp.my\r\n\r\n";
        let rows = parse_attendee_csv(input).expect("valid csv");
        assert_eq!(
            rows,
            vec![
                CsvAttendeeRow {
                    name: "Lim, Mei Ling".to_owned(),
                    email: "mei@corp.my".to_owned(),
                },
                CsvAttendeeRow {
                    name: "Ali \"Boss\"".to_owned(),
                    email: "ali@corp.my".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn rejects_invalid_email_duplicate_and_empty_rows_with_line_numbers() {
        let bad_email = "name,email\nAina,not-an-email";
        assert!(
            parse_attendee_csv(bad_email)
                .unwrap_err()
                .to_string()
                .contains("Line 2")
        );

        let dup = "Aina,aina@corp.my\nAina Two,AINA@corp.my";
        assert!(parse_attendee_csv(dup).unwrap_err().to_string().contains("Line 2"));

        assert!(parse_attendee_csv("name,email\n").is_err());
        assert!(parse_attendee_csv("   \n  ").is_err());
        assert!(parse_attendee_csv("\"unterminated,a@b.co").is_err());
    }
}
