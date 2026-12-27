use laravel::prelude::Dates;

use crate::models::{Event, Order, OrderAddon, TicketTier, User};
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

pub fn render_order_invoice(
    order: &Order,
    event: &Event,
    tier: &TicketTier,
    addons: &[OrderAddon],
    owner: Option<&User>,
) -> Vec<u8> {
    let mut doc = PdfDocument::new_a4();

    let has_tax_id = owner
        .and_then(|u| u.billing_tax_id.as_deref())
        .map(str::trim)
        .is_some_and(|v| !v.is_empty());
    let doc_title = if has_tax_id {
        "TAX INVOICE / RECEIPT"
    } else {
        "OFFICIAL RECEIPT"
    };

    let inv_num = invoice_number(order, owner);
    let issuer_name = owner
        .and_then(|u| u.billing_entity_name.as_deref())
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or(event.organizer_name.as_str());
    let issuer_tax_id = owner
        .and_then(|u| u.billing_tax_id.as_deref())
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let issuer_address = owner
        .and_then(|u| u.billing_address.as_deref())
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let issuer_email = owner.map(|u| u.email.trim()).filter(|v| !v.is_empty());

    let issued_date = order.paid_at.unwrap_or(order.updated_at).format("%Y-%m-%d %H:%M UTC");

    // Dark top banner matching TicketRS aesthetic
    doc.draw_rect(0.0, 0.0, A4_WIDTH, 86.0, BG_HEADER, None);
    doc.draw_text(
        doc_title,
        MARGIN_X,
        26.0,
        PdfFont::Bold,
        18.0,
        RgbColor::new(1.0, 1.0, 1.0),
    );
    doc.draw_text(
        &event.title,
        MARGIN_X,
        52.0,
        PdfFont::Regular,
        11.0,
        RgbColor::new(0.80, 0.82, 0.85),
    );
    doc.draw_text_right(
        &inv_num,
        CONTENT_RIGHT,
        29.0,
        PdfFont::Mono,
        12.0,
        RgbColor::new(0.45, 0.90, 0.72),
    );
    doc.draw_text_right(
        "PAID",
        CONTENT_RIGHT,
        50.0,
        PdfFont::Bold,
        10.0,
        RgbColor::new(0.45, 0.90, 0.72),
    );

    // Two-column issuer & buyer block
    let mut y_left = 114.0;
    doc.draw_text("ISSUED BY", MARGIN_X, y_left, PdfFont::Bold, 8.0, INK_SUBTLE);
    y_left += 14.0;
    y_left = doc.draw_wrapped_text(
        issuer_name,
        MARGIN_X,
        y_left,
        240.0,
        PdfFont::Bold,
        11.0,
        15.0,
        INK_DARK,
    );
    if let Some(tax_id) = issuer_tax_id {
        y_left = doc.draw_wrapped_text(
            &format!("Tax ID / Reg: {tax_id}"),
            MARGIN_X,
            y_left,
            240.0,
            PdfFont::Mono,
            8.5,
            13.0,
            INK_MUTED,
        );
    }
    if let Some(addr) = issuer_address {
        y_left = doc.draw_wrapped_text(addr, MARGIN_X, y_left, 240.0, PdfFont::Regular, 9.0, 13.0, INK_MUTED);
    }
    if let Some(email) = issuer_email {
        y_left = doc.draw_wrapped_text(email, MARGIN_X, y_left, 240.0, PdfFont::Regular, 9.0, 13.0, INK_MUTED);
    }

    let right_col_x = MARGIN_X + 275.0;
    let mut y_right = 114.0;
    doc.draw_text("BILL TO", right_col_x, y_right, PdfFont::Bold, 8.0, INK_SUBTLE);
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

    doc.draw_text("INVOICE NO.", MARGIN_X + 14.0, meta_y1, PdfFont::Bold, 7.5, INK_SUBTLE);
    doc.draw_text(&inv_num, MARGIN_X + 14.0, meta_y1 + 11.0, PdfFont::Mono, 9.0, INK_DARK);

    doc.draw_text("ORDER REF", MARGIN_X + 190.0, meta_y1, PdfFont::Bold, 7.5, INK_SUBTLE);
    doc.draw_text(
        &order.reference,
        MARGIN_X + 190.0,
        meta_y1 + 11.0,
        PdfFont::Mono,
        9.0,
        INK_DARK,
    );

    doc.draw_text("ISSUED AT", MARGIN_X + 350.0, meta_y1, PdfFont::Bold, 7.5, INK_SUBTLE);
    doc.draw_text(
        &issued_date,
        MARGIN_X + 350.0,
        meta_y1 + 11.0,
        PdfFont::Mono,
        8.5,
        INK_DARK,
    );

    let schedule_and_venue = format!(
        "{} | {}",
        calendar::format_event_schedule(event),
        calendar::format_location(&event.venue, &event.city)
    );
    doc.draw_text(
        "EVENT DETAILS",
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

    // Table header
    doc.draw_text("DESCRIPTION", MARGIN_X, y, PdfFont::Bold, 8.0, INK_SUBTLE);
    doc.draw_text_right("QTY", MARGIN_X + 310.0, y, PdfFont::Bold, 8.0, INK_SUBTLE);
    doc.draw_text_right("UNIT PRICE", MARGIN_X + 410.0, y, PdfFont::Bold, 8.0, INK_SUBTLE);
    doc.draw_text_right("AMOUNT", CONTENT_RIGHT, y, PdfFont::Bold, 8.0, INK_SUBTLE);
    y += 14.0;
    doc.draw_line(MARGIN_X, CONTENT_RIGHT, y, INK_DARK, 1.0);
    y += 14.0;

    // Ticket tier line item
    let ticket_subtotal_sen = order.unit_price_sen * i64::from(order.quantity);
    let tier_desc = format!("{} - {}", event.title, tier.name);
    let row_end = doc.draw_wrapped_text(&tier_desc, MARGIN_X, y, 260.0, PdfFont::Regular, 9.5, 13.0, INK_DARK);
    doc.draw_text_right(
        &order.quantity.to_string(),
        MARGIN_X + 310.0,
        y,
        PdfFont::Mono,
        9.5,
        INK_DARK,
    );
    doc.draw_text_right(
        &format_amount(order.unit_price_sen, &event.currency),
        MARGIN_X + 410.0,
        y,
        PdfFont::Mono,
        9.5,
        INK_DARK,
    );
    doc.draw_text_right(
        &format_amount(ticket_subtotal_sen, &event.currency),
        CONTENT_RIGHT,
        y,
        PdfFont::Mono,
        9.5,
        INK_DARK,
    );
    y = row_end.max(y + 18.0) + 6.0;
    doc.draw_line(MARGIN_X, CONTENT_RIGHT, y, BORDER_LIGHT, 0.5);
    y += 12.0;

    // Add-ons line items
    for addon in addons {
        if y > 720.0 {
            doc.add_page();
            y = 48.0;
        }
        let addon_end = doc.draw_wrapped_text(
            &format!("Add-on: {}", addon.addon_name),
            MARGIN_X,
            y,
            260.0,
            PdfFont::Regular,
            9.5,
            13.0,
            INK_DARK,
        );
        doc.draw_text_right(
            &addon.quantity.to_string(),
            MARGIN_X + 310.0,
            y,
            PdfFont::Mono,
            9.5,
            INK_DARK,
        );
        doc.draw_text_right(
            &format_amount(addon.unit_price_sen, &event.currency),
            MARGIN_X + 410.0,
            y,
            PdfFont::Mono,
            9.5,
            INK_DARK,
        );
        doc.draw_text_right(
            &format_amount(addon.total_sen, &event.currency),
            CONTENT_RIGHT,
            y,
            PdfFont::Mono,
            9.5,
            INK_DARK,
        );
        y = addon_end.max(y + 18.0) + 6.0;
        doc.draw_line(MARGIN_X, CONTENT_RIGHT, y, BORDER_LIGHT, 0.5);
        y += 12.0;
    }

    // Promo discount line item
    if order.discount_sen > 0 {
        let label = match order.promo_code.as_deref() {
            Some(code) if !code.trim().is_empty() => format!("Promo discount ({code})"),
            _ => "Promo discount".to_owned(),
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

    // Totals summary box
    y += 10.0;
    doc.draw_rect(CONTENT_RIGHT - 220.0, y, 220.0, 42.0, BG_PANEL, Some(BORDER_LIGHT));
    doc.draw_text(
        "TOTAL PAID",
        CONTENT_RIGHT - 206.0,
        y + 14.0,
        PdfFont::Bold,
        10.0,
        INK_DARK,
    );
    doc.draw_text_right(
        &format_amount(order.total_sen, &event.currency),
        CONTENT_RIGHT - 14.0,
        y + 13.0,
        PdfFont::Mono,
        12.0,
        ACCENT_GREEN,
    );

    y += 66.0;
    let provider = order.payment_provider.as_deref().unwrap_or("free");
    let payment_ref = order.payment_ref.as_deref().unwrap_or("-");
    doc.draw_text("PAYMENT INFORMATION", MARGIN_X, y, PdfFont::Bold, 8.0, INK_SUBTLE);
    y += 14.0;
    doc.draw_text(
        &format!("Method: {provider}   |   Payment Reference: {payment_ref}"),
        MARGIN_X,
        y,
        PdfFont::Mono,
        8.5,
        INK_MUTED,
    );

    // Footer
    doc.draw_line(MARGIN_X, CONTENT_RIGHT, 782.0, BORDER_LIGHT, 0.5);
    doc.draw_text(
        "This receipt was generated electronically by TicketRS and is valid without a physical signature.",
        MARGIN_X,
        792.0,
        PdfFont::Regular,
        8.0,
        INK_SUBTLE,
    );

    doc.build()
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
