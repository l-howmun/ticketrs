use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::bulk_batches::{self, CsvImportError, MAX_CSV_BYTES};
use crate::http::handlers::dashboard;
use crate::models::{BulkBatch, Event, EventPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct ImportBulkAttendees {
    pub csv_file: Option<UploadedFile>,
    #[validate(max_length(250_000))]
    pub csv_text: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    event: Event,
    batch: BulkBatch,
    Valid(form): Valid<ImportBulkAttendees>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage_finance, &event).await?;
    laravel::abort_unless(batch.event_id == event.id, 404)?;

    let raw_csv = if let Some(file) = &form.csv_file {
        if file.size() == 0 {
            invalid!(csv_file => "Uploaded CSV file is empty.");
        }
        if file.size() > MAX_CSV_BYTES as u64 {
            invalid!(csv_file => "CSV file must be 1 MB or smaller.");
        }
        let bytes = file.bytes().await?;
        if bytes.len() > MAX_CSV_BYTES {
            invalid!(csv_file => "CSV file must be 1 MB or smaller.");
        }
        match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(_) => invalid!(csv_file => "CSV file must be valid UTF-8 text."),
        }
    } else if let Some(text) = form.csv_text.as_deref().filter(|s| !s.trim().is_empty()) {
        text.to_owned()
    } else {
        invalid!(csv_text => "Upload a CSV file or paste `name,email` rows to import.");
    };

    let rows = match bulk_batches::parse_attendee_csv(&raw_csv) {
        Ok(rows) => rows,
        Err(CsvImportError::InvalidFormat(msg)) => invalid!(csv_text => msg),
        Err(err) => invalid!(csv_text => err.to_string()),
    };

    let minted = match bulk_batches::import_attendees(batch.id, event.id, rows).await {
        Ok(tickets) => tickets,
        Err(CsvImportError::NotFound) => return Err(laravel::abort(404)),
        Err(CsvImportError::NotPaid) => {
            invalid!(csv_text => "Mark this sponsor batch paid before importing attendees.")
        }
        Err(CsvImportError::InvalidFormat(msg)) => invalid!(csv_text => msg),
        Err(CsvImportError::ExceedsRemaining { requested, remaining }) => {
            invalid!(csv_text => format!(
                "Cannot import {requested} attendee(s) — only {remaining} seat(s) remain unclaimed in this batch."
            ));
        }
        Err(CsvImportError::DuplicateEmail(email)) => {
            invalid!(csv_text => format!("Email '{email}' already has a ticket in this batch."));
        }
        Err(CsvImportError::Unexpected(err)) => return Err(err),
    };

    inertia::flash(
        "toast",
        format!(
            "Imported {} attendee(s) into batch {} — signed QR passes emailed.",
            minted.len(),
            batch.code
        ),
    )?;

    Ok(redirect!(dashboard::show, &event))
}
