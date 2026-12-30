use laravel::lang;

use crate::models::{BulkBatch, BulkBatchStatus, Event, Order, OrderAddon, TicketTier, User};
use crate::support::calendar;
use crate::support::csv::safe_csv_filename_stem;
use crate::support::pdf::{A4_WIDTH, PdfDocument, PdfFont, RgbColor};

const MARGIN_X: f32 = 44.0;
const CONTENT_RIGHT: f32 = A4_WIDTH - MARGIN_X;
const CONTENT_WIDTH: f32 = CONTENT_RIGHT - MARGIN_X;

const INK_DARK: RgbColor = RgbColor::new(0.08, 0.08, 0.10);
const INK_MUTED: RgbColor = RgbColor::new(0.38, 0.39, 0.43);
const INK_SUBTLE: RgbColor = RgbColor::new(0.52, 0.53, 0.57);
const BORDER_LIGHT: RgbColor = RgbColor::new(0.86, 0.87, 0.90);
const BG_HEADER: RgbColor = RgbColor::new(0.05, 0.06, 0.07);
const BG_PANEL: RgbColor = RgbColor::new(0.96, 0.97, 0.98);
const ACCENT_GREEN: RgbColor = RgbColor::new(0.06, 0.52, 0.36);
const ACCENT_AMBER: RgbColor = RgbColor::new(0.75, 0.48, 0.08);
const ACCENT_RED: RgbColor = RgbColor::new(0.78, 0.22, 0.22);

pub fn invoice_number(order: &Order, owner: Option<&User>) -> String {
    let prefix = owner
        .and_then(|u| u.invoice_prefix.as_deref())
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .unwrap_or("INV");
    format!("{prefix}-{}", order.reference)
}

pub fn invoice_filename(order: &Order, owner: Option<&User>) -> String {
    let number = invoice_number(order, owner);
    format!("{}.pdf", safe_csv_filename_stem(&number, "receipt"))
}

pub fn bulk_invoice_filename(batch: &BulkBatch) -> String {
    format!("{}.pdf", safe_csv_filename_stem(&batch.code, "bulk-invoice"))
}

pub fn render_order_invoice(
    order: &Order,
    event: &Event,
    tier: &TicketTier,
    addons: &[OrderAddon],
    owner: Option<&User>,
    font_path: Option<&str>,
) -> Vec<u8> {
    let mut doc = PdfDocument::new_a4_with_configured_fonts(font_path);

    let has_tax_id = owner
        .and_then(|u| u.billing_tax_id.as_deref())
        .map(str::trim)
        .is_some_and(|v| !v.is_empty());
    let doc_title = if has_tax_id {
        lang::get!("TAX INVOICE / RECEIPT")
    } else {
        lang::get!("OFFICIAL RECEIPT")
    };

    let inv_num = invoice_number(order, owner);
    let issuer = resolve_issuer(event, owner);
    let issued_date =
        calendar::format_timestamp_in_timezone(order.paid_at.unwrap_or(order.updated_at), &event.timezone);

    draw_banner(
        &mut doc,
        &doc_title,
        &event.title,
        &inv_num,
        &lang::get!("PAID"),
        RgbColor::new(0.45, 0.90, 0.72),
    );

    let y_left = draw_issuer_block(&mut doc, &issuer, 114.0);
    let right_col_x = MARGIN_X + 275.0;
    let mut y_right = 114.0;
    doc.draw_text(
        &lang::get!("BILL TO"),
        right_col_x,
        y_right,
        PdfFont::Bold,
        8.0,
        INK_SUBTLE,
    );
    y_right += 14.0;
    y_right = doc.draw_wrapped_text(
        &order.buyer_name,
        right_col_x,
        y_right,
        CONTENT_RIGHT - right_col_x,
        PdfFont::Bold,
        11.0,
        15.0,
        INK_DARK,
    );
    y_right = doc.draw_wrapped_text(
        &order.buyer_email,
        right_col_x,
        y_right,
        CONTENT_RIGHT - right_col_x,
        PdfFont::Regular,
        9.5,
        13.0,
        INK_MUTED,
    );

    let mut y = y_left.max(y_right) + 20.0;

    // Metadata box
    doc.draw_rect(MARGIN_X, y, CONTENT_WIDTH, 66.0, BG_PANEL, Some(BORDER_LIGHT));
    let meta_y1 = y + 12.0;
    let meta_y2 = y + 36.0;

    doc.draw_text(
        &lang::get!("INVOICE NO."),
        MARGIN_X + 14.0,
        meta_y1,
        PdfFont::Bold,
        7.5,
        INK_SUBTLE,
    );
    doc.draw_text(&inv_num, MARGIN_X + 14.0, meta_y1 + 11.0, PdfFont::Mono, 9.0, INK_DARK);

    doc.draw_text(
        &lang::get!("ORDER REF"),
        MARGIN_X + 180.0,
        meta_y1,
        PdfFont::Bold,
        7.5,
        INK_SUBTLE,
    );
    doc.draw_text(
        &order.reference,
        MARGIN_X + 180.0,
        meta_y1 + 11.0,
        PdfFont::Mono,
        9.0,
        INK_DARK,
    );

    doc.draw_text(
        &lang::get!("ISSUED AT"),
        MARGIN_X + 315.0,
        meta_y1,
        PdfFont::Bold,
        7.5,
        INK_SUBTLE,
    );
    doc.draw_text(
        &issued_date,
        MARGIN_X + 315.0,
        meta_y1 + 11.0,
        PdfFont::Mono,
        8.0,
        INK_DARK,
    );

    let schedule_and_venue = format!(
        "{} | {}",
        calendar::format_event_schedule(event),
        calendar::format_location(&event.venue, &event.city)
    );
    doc.draw_text(
        &lang::get!("EVENT DETAILS"),
        MARGIN_X + 14.0,
        meta_y2,
        PdfFont::Bold,
        7.5,
        INK_SUBTLE,
    );
    doc.draw_text(
        &schedule_and_venue,
        MARGIN_X + 14.0,
        meta_y2 + 11.0,
        PdfFont::Regular,
        8.5,
        INK_MUTED,
    );

    y += 90.0;
    y = draw_line_items_header(&mut doc, y);

    // Ticket tier line item
    let ticket_subtotal_sen = order.unit_price_sen * i64::from(order.quantity);
    let tier_desc = format!("{} - {}", event.title, tier.name);
    y = draw_line_item(
        &mut doc,
        y,
        &tier_desc,
        order.quantity,
        order.unit_price_sen,
        ticket_subtotal_sen,
        &event.currency,
    );

    // Add-ons line items
    for addon in addons {
        if y > 720.0 {
            doc.add_page();
            y = 48.0;
        }
        let desc = lang::get!("Add-on: :name", name = addon.addon_name);
        y = draw_line_item(
            &mut doc,
            y,
            &desc,
            addon.quantity,
            addon.unit_price_sen,
            addon.total_sen,
            &event.currency,
        );
    }

    // Promo discount line item
    if order.discount_sen > 0 {
        let label = match order.promo_code.as_deref() {
            Some(code) if !code.trim().is_empty() => lang::get!("Promo discount (:code)", code = code),
            _ => lang::get!("Promo discount"),
        };
        doc.draw_text(&label, MARGIN_X, y, PdfFont::Regular, 9.5, ACCENT_GREEN);
        doc.draw_text_right(
            &format!("-{}", format_amount(order.discount_sen, &event.currency)),
            CONTENT_RIGHT,
            y,
            PdfFont::Mono,
            9.5,
            ACCENT_GREEN,
        );
        y += 18.0;
        doc.draw_line(MARGIN_X, CONTENT_RIGHT, y, BORDER_LIGHT, 0.5);
        y += 12.0;
    }

    // Tax line item
    if order.tax_sen > 0 {
        let rate_pct = Event::format_tax_rate_pct(event.tax_rate_bps);
        let label = if event.tax_inclusive {
            lang::get!(
                ":label (:rate%, included)",
                label = event.effective_tax_label(),
                rate = rate_pct
            )
        } else {
            lang::get!(":label (:rate%)", label = event.effective_tax_label(), rate = rate_pct)
        };
        doc.draw_text(&label, MARGIN_X, y, PdfFont::Regular, 9.5, INK_MUTED);
        doc.draw_text_right(
            &format_amount(order.tax_sen, &event.currency),
            CONTENT_RIGHT,
            y,
            PdfFont::Mono,
            9.5,
            INK_DARK,
        );
        y += 18.0;
        doc.draw_line(MARGIN_X, CONTENT_RIGHT, y, BORDER_LIGHT, 0.5);
        y += 12.0;
    }

    // Totals summary box
    y += 10.0;
    draw_total_box(
        &mut doc,
        y,
        &lang::get!("TOTAL PAID"),
        &format_amount(order.total_sen, &event.currency),
        ACCENT_GREEN,
    );

    y += 66.0;
    let provider = order.payment_provider.as_deref().unwrap_or("free");
    let payment_ref = order.payment_ref.as_deref().unwrap_or("-");
    doc.draw_text(
        &lang::get!("PAYMENT INFORMATION"),
        MARGIN_X,
        y,
        PdfFont::Bold,
        8.0,
        INK_SUBTLE,
    );
    y += 14.0;
    doc.draw_text(
        &lang::get!(
            "Method: :method   |   Payment Reference: :ref",
            method = provider,
            ref = payment_ref
        ),
        MARGIN_X,
        y,
        PdfFont::Mono,
        8.5,
        INK_MUTED,
    );

    let app_name = laravel::config().app.name.clone();
    draw_footer(
        &mut doc,
        &lang::get!(
            "This receipt was generated electronically by :app and is valid without a physical signature.",
            app = app_name
        ),
    );

    doc.build()
}

pub fn render_bulk_batch_invoice(
    batch: &BulkBatch,
    order: &Order,
    event: &Event,
    tier: &TicketTier,
    owner: Option<&User>,
    payment_instructions: Option<&str>,
    font_path: Option<&str>,
) -> Vec<u8> {
    let mut doc = PdfDocument::new_a4_with_configured_fonts(font_path);
    let issuer = resolve_issuer(event, owner);

    let (status_label, status_banner_color, total_color) = match batch.status {
        BulkBatchStatus::Paid => (lang::get!("PAID"), RgbColor::new(0.45, 0.90, 0.72), ACCENT_GREEN),
        BulkBatchStatus::Invoiced => (lang::get!("INVOICED"), RgbColor::new(0.98, 0.80, 0.35), ACCENT_AMBER),
        BulkBatchStatus::Voided => (lang::get!("VOIDED"), RgbColor::new(0.98, 0.50, 0.50), ACCENT_RED),
        BulkBatchStatus::Cancelled => (lang::get!("CANCELLED"), RgbColor::new(0.75, 0.77, 0.82), INK_MUTED),
    };

    draw_banner(
        &mut doc,
        &lang::get!("COMPANY INVOICE"),
        &event.title,
        &batch.code,
        &status_label,
        status_banner_color,
    );

    let y_left = draw_issuer_block(&mut doc, &issuer, 114.0);
    let right_col_x = MARGIN_X + 275.0;
    let right_col_w = CONTENT_RIGHT - right_col_x;
    let mut y_right = 114.0;
    doc.draw_text(
        &lang::get!("BILL TO"),
        right_col_x,
        y_right,
        PdfFont::Bold,
        8.0,
        INK_SUBTLE,
    );
    y_right += 14.0;
    y_right = doc.draw_wrapped_text(
        &batch.company_name,
        right_col_x,
        y_right,
        right_col_w,
        PdfFont::Bold,
        11.0,
        15.0,
        INK_DARK,
    );
    y_right = doc.draw_wrapped_text(
        &lang::get!(
            "Attn: :name",
            name = format!("{} ({})", batch.contact_name, batch.contact_email)
        ),
        right_col_x,
        y_right,
        right_col_w,
        PdfFont::Regular,
        9.0,
        13.0,
        INK_MUTED,
    );
    if let Some(tax_id) = batch.billing_tax_id.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        y_right = doc.draw_wrapped_text(
            &lang::get!("Tax ID / Reg: :id", id = tax_id),
            right_col_x,
            y_right,
            right_col_w,
            PdfFont::Mono,
            8.5,
            13.0,
            INK_MUTED,
        );
    }
    if let Some(addr) = batch
        .billing_address
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        y_right = doc.draw_wrapped_text(
            addr,
            right_col_x,
            y_right,
            right_col_w,
            PdfFont::Regular,
            9.0,
            13.0,
            INK_MUTED,
        );
    }
    if let Some(po_ref) = batch
        .purchase_order_ref
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        y_right = doc.draw_wrapped_text(
            &lang::get!("PO Ref: :ref", ref = po_ref),
            right_col_x,
            y_right,
            right_col_w,
            PdfFont::Mono,
            8.5,
            13.0,
            INK_MUTED,
        );
    }

    let mut y = y_left.max(y_right) + 20.0;

    // Metadata box
    doc.draw_rect(MARGIN_X, y, CONTENT_WIDTH, 66.0, BG_PANEL, Some(BORDER_LIGHT));
    let meta_y1 = y + 12.0;
    let meta_y2 = y + 36.0;

    doc.draw_text(
        &lang::get!("INVOICE NO."),
        MARGIN_X + 14.0,
        meta_y1,
        PdfFont::Bold,
        7.5,
        INK_SUBTLE,
    );
    doc.draw_text(
        &batch.code,
        MARGIN_X + 14.0,
        meta_y1 + 11.0,
        PdfFont::Mono,
        9.0,
        INK_DARK,
    );

    doc.draw_text(
        &lang::get!("ORDER REF"),
        MARGIN_X + 165.0,
        meta_y1,
        PdfFont::Bold,
        7.5,
        INK_SUBTLE,
    );
    doc.draw_text(
        &order.reference,
        MARGIN_X + 165.0,
        meta_y1 + 11.0,
        PdfFont::Mono,
        9.0,
        INK_DARK,
    );

    let secondary_ts_label = if batch.paid_at.is_some() {
        lang::get!("ISSUED AT")
    } else if batch.due_at.is_some() {
        lang::get!("DUE AT")
    } else {
        lang::get!("ISSUED AT")
    };
    let secondary_ts = batch.paid_at.or(batch.due_at).unwrap_or(batch.created_at);
    let ts_text = calendar::format_timestamp_in_timezone(secondary_ts, &event.timezone);
    doc.draw_text(
        &secondary_ts_label,
        MARGIN_X + 305.0,
        meta_y1,
        PdfFont::Bold,
        7.5,
        INK_SUBTLE,
    );
    doc.draw_text(&ts_text, MARGIN_X + 305.0, meta_y1 + 11.0, PdfFont::Mono, 8.0, INK_DARK);

    let schedule_and_venue = format!(
        "{} | {}",
        calendar::format_event_schedule(event),
        calendar::format_location(&event.venue, &event.city)
    );
    doc.draw_text(
        &lang::get!("EVENT DETAILS"),
        MARGIN_X + 14.0,
        meta_y2,
        PdfFont::Bold,
        7.5,
        INK_SUBTLE,
    );
    doc.draw_text(
        &schedule_and_venue,
        MARGIN_X + 14.0,
        meta_y2 + 11.0,
        PdfFont::Regular,
        8.5,
        INK_MUTED,
    );

    y += 90.0;
    y = draw_line_items_header(&mut doc, y);

    let tier_desc = format!("{} - {}", event.title, tier.name);
    let batch_subtotal_sen = batch.unit_price_sen * i64::from(batch.quantity);
    y = draw_line_item(
        &mut doc,
        y,
        &tier_desc,
        batch.quantity,
        batch.unit_price_sen,
        batch_subtotal_sen,
        &event.currency,
    );

    if batch.tax_sen > 0 {
        let rate_pct = Event::format_tax_rate_pct(event.tax_rate_bps);
        let label = if event.tax_inclusive {
            lang::get!(
                ":label (:rate%, included)",
                label = event.effective_tax_label(),
                rate = rate_pct
            )
        } else {
            lang::get!(":label (:rate%)", label = event.effective_tax_label(), rate = rate_pct)
        };
        doc.draw_text(&label, MARGIN_X, y, PdfFont::Regular, 9.5, INK_MUTED);
        doc.draw_text_right(
            &format_amount(batch.tax_sen, &event.currency),
            CONTENT_RIGHT,
            y,
            PdfFont::Mono,
            9.5,
            INK_DARK,
        );
        y += 18.0;
        doc.draw_line(MARGIN_X, CONTENT_RIGHT, y, BORDER_LIGHT, 0.5);
        y += 12.0;
    }

    y += 10.0;
    let total_label = if batch.status == BulkBatchStatus::Paid {
        lang::get!("TOTAL PAID")
    } else {
        lang::get!("TOTAL DUE")
    };
    draw_total_box(
        &mut doc,
        y,
        &total_label,
        &format_amount(batch.total_sen, &event.currency),
        total_color,
    );

    y += 66.0;
    doc.draw_text(
        &lang::get!("PAYMENT INFORMATION"),
        MARGIN_X,
        y,
        PdfFont::Bold,
        8.0,
        INK_SUBTLE,
    );
    y += 14.0;
    if batch.status == BulkBatchStatus::Paid {
        let payment_ref = order.payment_ref.as_deref().unwrap_or(&batch.code);
        doc.draw_text(
            &lang::get!("Payment Ref: :ref", ref = payment_ref),
            MARGIN_X,
            y,
            PdfFont::Mono,
            8.5,
            ACCENT_GREEN,
        );
        y += 14.0;
    } else if let Some(instructions) = payment_instructions.map(str::trim).filter(|v| !v.is_empty()) {
        y = doc.draw_wrapped_text(
            instructions,
            MARGIN_X,
            y,
            CONTENT_WIDTH,
            PdfFont::Regular,
            9.0,
            13.0,
            INK_MUTED,
        ) + 4.0;
    } else {
        y = doc.draw_wrapped_text(
            &lang::get!("Please contact the organizer to arrange bank transfer settlement."),
            MARGIN_X,
            y,
            CONTENT_WIDTH,
            PdfFont::Regular,
            9.0,
            13.0,
            INK_MUTED,
        ) + 4.0;
    }

    if let Some(notes) = batch.notes.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        y = doc.draw_wrapped_text(
            &lang::get!("Notes: :notes", notes = notes),
            MARGIN_X,
            y,
            CONTENT_WIDTH,
            PdfFont::Regular,
            8.5,
            12.5,
            INK_MUTED,
        ) + 4.0;
    }

    doc.draw_text(
        &lang::get!(
            "Seat Allocation: :claimed / :total claimed",
            claimed = batch.claimed_count,
            total = batch.quantity
        ),
        MARGIN_X,
        y + 4.0,
        PdfFont::Mono,
        8.5,
        INK_SUBTLE,
    );

    let app_name = laravel::config().app.name.clone();
    draw_footer(
        &mut doc,
        &lang::get!(
            "This invoice was generated electronically by :app and is valid without a physical signature.",
            app = app_name
        ),
    );

    doc.build()
}

struct IssuerInfo<'a> {
    name: &'a str,
    tax_id: Option<&'a str>,
    address: Option<&'a str>,
    email: Option<&'a str>,
}

fn resolve_issuer<'a>(event: &'a Event, owner: Option<&'a User>) -> IssuerInfo<'a> {
    let name = owner
        .and_then(|u| u.billing_entity_name.as_deref())
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or(event.organizer_name.as_str());
    let tax_id = owner
        .and_then(|u| u.billing_tax_id.as_deref())
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let address = owner
        .and_then(|u| u.billing_address.as_deref())
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let email = owner.map(|u| u.email.trim()).filter(|v| !v.is_empty());

    IssuerInfo {
        name,
        tax_id,
        address,
        email,
    }
}

fn draw_banner(doc: &mut PdfDocument, title: &str, subtitle: &str, code: &str, status: &str, accent: RgbColor) {
    doc.draw_rect(0.0, 0.0, A4_WIDTH, 86.0, BG_HEADER, None);
    doc.draw_text(title, MARGIN_X, 26.0, PdfFont::Bold, 18.0, RgbColor::new(1.0, 1.0, 1.0));
    doc.draw_text(
        subtitle,
        MARGIN_X,
        52.0,
        PdfFont::Regular,
        11.0,
        RgbColor::new(0.80, 0.82, 0.85),
    );
    doc.draw_text_right(code, CONTENT_RIGHT, 29.0, PdfFont::Mono, 12.0, accent);
    doc.draw_text_right(status, CONTENT_RIGHT, 50.0, PdfFont::Bold, 10.0, accent);
}

fn draw_issuer_block(doc: &mut PdfDocument, issuer: &IssuerInfo<'_>, start_y: f32) -> f32 {
    let mut y = start_y;
    doc.draw_text(&lang::get!("ISSUED BY"), MARGIN_X, y, PdfFont::Bold, 8.0, INK_SUBTLE);
    y += 14.0;
    y = doc.draw_wrapped_text(issuer.name, MARGIN_X, y, 240.0, PdfFont::Bold, 11.0, 15.0, INK_DARK);
    if let Some(tax_id) = issuer.tax_id {
        y = doc.draw_wrapped_text(
            &lang::get!("Tax ID / Reg: :id", id = tax_id),
            MARGIN_X,
            y,
            240.0,
            PdfFont::Mono,
            8.5,
            13.0,
            INK_MUTED,
        );
    }
    if let Some(addr) = issuer.address {
        y = doc.draw_wrapped_text(addr, MARGIN_X, y, 240.0, PdfFont::Regular, 9.0, 13.0, INK_MUTED);
    }
    if let Some(email) = issuer.email {
        y = doc.draw_wrapped_text(email, MARGIN_X, y, 240.0, PdfFont::Regular, 9.0, 13.0, INK_MUTED);
    }
    y
}

fn draw_line_items_header(doc: &mut PdfDocument, mut y: f32) -> f32 {
    doc.draw_text(&lang::get!("DESCRIPTION"), MARGIN_X, y, PdfFont::Bold, 8.0, INK_SUBTLE);
    doc.draw_text_right(&lang::get!("QTY"), MARGIN_X + 310.0, y, PdfFont::Bold, 8.0, INK_SUBTLE);
    doc.draw_text_right(
        &lang::get!("UNIT PRICE"),
        MARGIN_X + 410.0,
        y,
        PdfFont::Bold,
        8.0,
        INK_SUBTLE,
    );
    doc.draw_text_right(&lang::get!("AMOUNT"), CONTENT_RIGHT, y, PdfFont::Bold, 8.0, INK_SUBTLE);
    y += 14.0;
    doc.draw_line(MARGIN_X, CONTENT_RIGHT, y, INK_DARK, 1.0);
    y + 14.0
}

fn draw_line_item(
    doc: &mut PdfDocument,
    y: f32,
    description: &str,
    quantity: i32,
    unit_price_sen: i64,
    total_sen: i64,
    currency: &str,
) -> f32 {
    let row_end = doc.draw_wrapped_text(description, MARGIN_X, y, 260.0, PdfFont::Regular, 9.5, 13.0, INK_DARK);
    doc.draw_text_right(&quantity.to_string(), MARGIN_X + 310.0, y, PdfFont::Mono, 9.5, INK_DARK);
    doc.draw_text_right(
        &format_amount(unit_price_sen, currency),
        MARGIN_X + 410.0,
        y,
        PdfFont::Mono,
        9.5,
        INK_DARK,
    );
    doc.draw_text_right(
        &format_amount(total_sen, currency),
        CONTENT_RIGHT,
        y,
        PdfFont::Mono,
        9.5,
        INK_DARK,
    );
    let next = row_end.max(y + 18.0) + 6.0;
    doc.draw_line(MARGIN_X, CONTENT_RIGHT, next, BORDER_LIGHT, 0.5);
    next + 12.0
}

fn draw_total_box(doc: &mut PdfDocument, y: f32, label: &str, amount: &str, accent: RgbColor) {
    doc.draw_rect(CONTENT_RIGHT - 220.0, y, 220.0, 42.0, BG_PANEL, Some(BORDER_LIGHT));
    doc.draw_text(label, CONTENT_RIGHT - 206.0, y + 14.0, PdfFont::Bold, 10.0, INK_DARK);
    doc.draw_text_right(amount, CONTENT_RIGHT - 14.0, y + 13.0, PdfFont::Mono, 12.0, accent);
}

fn draw_footer(doc: &mut PdfDocument, text: &str) {
    doc.draw_line(MARGIN_X, CONTENT_RIGHT, 782.0, BORDER_LIGHT, 0.5);
    doc.draw_text(text, MARGIN_X, 792.0, PdfFont::Regular, 8.0, INK_SUBTLE);
}

fn format_amount(amount_sen: i64, currency: &str) -> String {
    if amount_sen == 0 {
        let code = currency.trim().to_ascii_uppercase();
        let code = if code.is_empty() { "MYR" } else { code.as_str() };
        if calendar::is_zero_decimal_currency(code) {
            format!("{code} 0")
        } else {
            format!("{code} 0.00")
        }
    } else {
        calendar::format_money(amount_sen, currency)
    }
}
