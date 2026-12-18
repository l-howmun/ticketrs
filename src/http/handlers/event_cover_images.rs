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
pub struct StoreEventCoverImage {
    #[validate(required)]
    pub cover_image: UploadedFile,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut event: Event,
    Valid(form): Valid<StoreEventCoverImage>,
) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let image = media::validate_uploaded_image(&form.cover_image, media::MAX_COVER_BYTES, "cover_image").await?;
    let previous = event.cover_image_path.clone();
    let stored_path = image.store(media::COVERS_FOLDER).await?;

    if let Err(error) = update!(event {
        cover_image_path: Some(stored_path.clone()),
    })
    .await
    {
        media::delete_media(Some(&stored_path)).await;
        return Err(error);
    }

    media::delete_media(previous.as_deref()).await;
    inertia::flash("toast", "Event cover image updated.")?;

    Ok(redirect!(events::edit, &event))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, mut event: Event) -> laravel::Result<Redirect> {
    user.authorize(EventPolicy::manage, &event).await?;

    let previous = event.cover_image_path.clone();

    update!(event {
        cover_image_path: None::<String>,
    })
    .await?;

    media::delete_media(previous.as_deref()).await;
    inertia::flash("toast", "Event cover image removed.")?;

    Ok(redirect!(events::edit, &event))
}
