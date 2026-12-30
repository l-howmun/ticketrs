use laravel::auth::Auth;
use laravel::http::{UploadedFile, header};
use laravel::inertia;
use laravel::lang;
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage::{self, NotFound};
use laravel::url;
use laravel::validation::invalid;

use crate::http::handlers::orders;
use crate::models::{Event, EventPolicy, Order, User};
use crate::support::media;

#[laravel::input]
#[validate(anyone)]
pub struct StoreOrderReceipt {
    #[validate(max_length(255))]
    pub receipt_note: Option<String>,
    pub receipt_image: Option<UploadedFile>,
}

pub async fn store(mut order: Order, Valid(form): Valid<StoreOrderReceipt>) -> laravel::Result<Redirect> {
    let event = Event::find_or_fail(order.event_id).await?;
    laravel::abort_unless(order.is_pending() && event.payment_provider == "manual_qr", 404)?;

    let note = form
        .receipt_note
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());

    if note.is_none() && form.receipt_image.is_none() {
        invalid!(receipt_note => lang::get!("Add a transfer reference note or upload a receipt image."));
    }

    let previous_image = order.receipt_image_path.clone();
    let stored_path = if let Some(file) = &form.receipt_image {
        let image = media::validate_uploaded_image(file, media::MAX_RECEIPT_BYTES, "receipt_image").await?;
        Some(image.store_private(media::RECEIPTS_FOLDER).await?)
    } else {
        None
    };

    let next_note = note.or_else(|| order.receipt_note.clone());
    let next_image = stored_path.clone().or_else(|| order.receipt_image_path.clone());

    if let Err(error) = update!(order {
        receipt_note: next_note,
        receipt_image_path: next_image,
    })
    .await
    {
        if let Some(new_path) = stored_path.as_deref() {
            media::delete_private_media(Some(new_path)).await;
        }
        return Err(error);
    }

    if stored_path.is_some() && previous_image != stored_path {
        media::delete_private_media(previous_image.as_deref()).await;
    }

    inertia::flash(
        "toast",
        lang::get!("Payment reference sent to the organizer for verification."),
    )?;

    Ok(Redirect::to(url::signed_route(orders::show, &order)?))
}

pub async fn show(auth: Auth<User>, order: Order, request: Request) -> laravel::Result<impl IntoResponse> {
    let event = Event::find_or_fail(order.event_id).await?;

    if !request.has_valid_signature() {
        match auth.user().await? {
            Some(user) => user.authorize(EventPolicy::manage_finance, &event).await?,
            None => return Err(laravel::abort(403)),
        }
    }

    let Some(raw_path) = order.receipt_image_path.as_deref() else {
        return Err(laravel::abort(404));
    };
    let Some((relative_path, content_type)) = media::validate_receipt_path(raw_path) else {
        return Err(laravel::abort(404));
    };

    let bytes = match storage::get(&relative_path).await {
        Ok(bytes) => bytes,
        Err(error) if error.is::<NotFound>() => return Err(laravel::abort(404)),
        Err(error) => return Err(error),
    };

    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, "private, no-store"),
        ],
        bytes,
    ))
}
