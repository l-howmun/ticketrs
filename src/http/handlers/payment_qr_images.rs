use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::dashboard;
use crate::models::User;
use crate::support::media;

#[laravel::input]
#[validate(authenticated)]
pub struct StorePaymentQr {
    #[validate(required)]
    pub payment_qr: UploadedFile,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StorePaymentQr>,
) -> laravel::Result<Redirect> {
    let mut user = User::find_or_fail(user.id).await?;
    let image = media::validate_uploaded_image(&form.payment_qr, media::MAX_PAYMENT_QR_BYTES, "payment_qr").await?;
    let previous = user.payment_qr_path.clone();
    let stored_path = image.store(media::PAYMENT_QRS_FOLDER).await?;

    if let Err(error) = update!(user {
        payment_qr_path: Some(stored_path.clone()),
    })
    .await
    {
        media::delete_media(Some(&stored_path)).await;
        return Err(error);
    }

    media::delete_media(previous.as_deref()).await;
    inertia::flash("toast", "Default payment QR image updated.")?;

    Ok(redirect!(dashboard::index))
}

pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let mut user = User::find_or_fail(user.id).await?;
    let previous = user.payment_qr_path.clone();

    update!(user {
        payment_qr_path: None::<String>,
    })
    .await?;

    media::delete_media(previous.as_deref()).await;
    inertia::flash("toast", "Default payment QR image removed.")?;

    Ok(redirect!(dashboard::index))
}
