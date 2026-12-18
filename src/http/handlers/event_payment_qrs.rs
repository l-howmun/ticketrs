use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::events;
use crate::models::{Event, EventPolicy, User};
use crate::support::media;

#[laravel::input]
#[validate(authorize(EventPolicy::manage, route))]
pub struct StoreEventPaymentQr {
    #[validate(required)]
    pub payment_qr: UploadedFile,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut event: Event,
    Valid(form): Valid<StoreEventPaymentQr>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let image = media::validate_uploaded_image(&form.payment_qr, media::MAX_PAYMENT_QR_BYTES, "payment_qr").await?;
    let previous = event.payment_qr_path.clone();
    let stored_path = image.store(media::PAYMENT_QRS_FOLDER).await?;

    if let Err(error) = update!(event {
        payment_qr_path: Some(stored_path.clone()),
    })
    .await
    {
        media::delete_media(Some(&stored_path)).await;
        return Err(error);
    }

    media::delete_media(previous.as_deref()).await;
    inertia::flash("toast", "Event payment QR image updated.")?;

    Ok(redirect!(events::edit, &event))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, mut event: Event) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let previous = event.payment_qr_path.clone();

    update!(event {
        payment_qr_path: None::<String>,
    })
    .await?;

    media::delete_media(previous.as_deref()).await;
    inertia::flash("toast", "Event payment QR image removed.")?;

    Ok(redirect!(events::edit, &event))
}
